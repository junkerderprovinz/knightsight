//! The panel's state machine. Every command of the page and every report of the platform
//! changes it here, and [`App::snapshot`] is what the page sees afterwards. The platform's
//! slow work, such as picking a window or the UAC prompt, happens outside: the shell asks
//! whether a step may start, does the work and hands the outcome back.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use knightsight_overlay::{Event, Key};
use serde::{Deserialize, Serialize};

use crate::lang::Lang;
use crate::legacy::Legacy;
use crate::notes::{MOST_MARKS, Mark, Note, Notes, Shot, write};
use crate::page::page;
use crate::rounds::Rounds;
use crate::seal::{Cover, seal};
use crate::snapshot::{self, Action, Click, Desk, DeskFailure, ErrorCode, Missing, Sent, Snapshot, Target, Tool};

pub const PEN_MIN: u32 = 1;
pub const PEN_MAX: u32 = 24;
const PEN_DEFAULT: u32 = 5;

/// A request less than this long ago counts as work in progress, so the panel stays lit through
/// the pauses between the steps of one task.
pub const WORK_SPAN: Duration = Duration::from_secs(5);

/// The note in the editor until it is saved or dropped. Shift adds marks to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// The note it changes, or `None` for a new one.
    pub note: Option<u32>,
    pub marks: Vec<Mark>,
    pub shot: Option<Shot>,
}

/// Why a setup or removal of the own desk did not finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskTrouble {
    Declined,
    Other,
}

/// What the own desk reports once it was asked to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskEvent {
    Connected,
    /// Its window came onto the screen or was put away.
    Shown(bool),
    SignInFailed,
    /// A program it is made of is not installed.
    Missing(&'static str),
    /// The connection could not be made or was lost.
    BrokeOff,
    /// Closed by the person, cancelled at the password prompt or signed out.
    Ended,
}

/// What the share looks like when the notes go out.
pub struct Picture {
    pub shot: Shot,
    /// How many of the shot's pixels make one share unit.
    pub density: f32,
    pub title: String,
}

/// What the person set, each `None` until it is set here or carried over from 1.x.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pen_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bar_colour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    close_to_tray: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    minimise_to_tray: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
}

pub struct App {
    version: String,
    picking: bool,
    target: Option<Target>,
    shared: bool,
    working: Option<(Action, Instant)>,
    clicked: Option<Click>,
    clicks: u32,
    open: bool,
    /// The tool in hand, `None` while every one is put down and only the marks of the notes
    /// take clicks.
    tool: Option<Tool>,
    /// Whether the bar stands in the lower half of the screen.
    bar_low: bool,
    /// Whether the icon made it into the notification area.
    tray: bool,
    settings: Settings,
    list_open: bool,
    /// Whether the marks of the saved notes are off the share for now.
    marks_hidden: bool,
    sent: Option<Sent>,
    notes: Notes,
    draft: Option<Draft>,
    rounds: Arc<Mutex<Rounds>>,
    desk: Desk,
    error: Option<ErrorCode>,
    unreachable: bool,
    preview: Option<String>,
    missing: Option<Missing>,
    settings_file: Option<PathBuf>,
}

impl App {
    /// An app that keeps nothing between runs.
    pub fn new(version: &str, desk: Desk) -> Self {
        App::with(version, desk, Notes::new(), Arc::new(Mutex::new(Rounds::new())), None)
    }

    /// An app whose notes, rounds and settings live in `folder`, which is where 1.x kept them.
    pub fn open(version: &str, desk: Desk, folder: PathBuf) -> Self {
        let rounds = Arc::new(Mutex::new(Rounds::open(&folder)));
        App::with(version, desk, Notes::open(&folder), rounds, Some(folder.join("settings.json")))
    }

    fn with(version: &str, desk: Desk, notes: Notes, rounds: Arc<Mutex<Rounds>>, settings_file: Option<PathBuf>) -> Self {
        let settings = settings_file.as_ref().and_then(|file| fs::read_to_string(file).ok()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        App {
            version: version.into(),
            picking: false,
            target: None,
            shared: false,
            working: None,
            clicked: None,
            clicks: 0,
            open: false,
            tool: Some(Tool::Mark),
            bar_low: true,
            tray: false,
            settings,
            list_open: false,
            marks_hidden: false,
            sent: None,
            notes,
            draft: None,
            rounds,
            desk,
            error: None,
            unreachable: false,
            preview: None,
            missing: None,
            settings_file,
        }
    }

    /// The rounds, which the pipe answers from on its own thread.
    pub fn rounds(&self) -> Arc<Mutex<Rounds>> {
        self.rounds.clone()
    }

    fn lock_rounds(&self) -> MutexGuard<'_, Rounds> {
        self.rounds.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn snapshot(&self) -> Snapshot {
        let editing = self.draft.as_ref().map(|draft| {
            let id = self.draft_id(draft);
            let (text, author) = draft.note.and_then(|n| self.notes.get(n)).map_or(("", ""), |n| (n.text.as_str(), n.author.as_str()));
            Note::view(id, text, author, &draft.marks)
        });
        Snapshot {
            version: self.version.clone(),
            picking: self.picking,
            target: self.target.clone(),
            shared: self.shared,
            working: self.working.as_ref().map(|(action, _)| action.clone()),
            clicked: self.clicked,
            pinboard: snapshot::Pinboard {
                open: self.open,
                tool: self.tool,
                low: self.bar_low,
                colour: self.settings.bar_colour.clone().unwrap_or_else(|| "blue".into()),
                pen_width: self.pen_width(),
                notes: self.notes.views(),
                list_open: self.list_open,
                marks_hidden: self.marks_hidden,
                editing,
                sent: self.sent,
                fetched: self.sent.is_some() && self.lock_rounds().fetched(),
                waiting: if self.notes.restored() { self.notes.len() as u32 } else { 0 },
            },
            desk: self.desk,
            desk_on: snapshot::DeskOn::HERE,
            window: snapshot::Window {
                tray: self.tray,
                close_to_tray: self.settings.close_to_tray.unwrap_or(true),
                minimise_to_tray: self.settings.minimise_to_tray.unwrap_or(false),
            },
            error: if self.unreachable { Some(ErrorCode::Unreachable) } else { self.error },
            preview: self.preview.clone(),
            missing: self.missing.filter(|m| m.screen || m.input),
        }
    }

    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    pub fn is_shared(&self) -> bool {
        self.shared
    }

    pub fn is_picking(&self) -> bool {
        self.picking
    }

    pub fn pinboard_open(&self) -> bool {
        self.open
    }

    pub fn pen_width(&self) -> u32 {
        self.settings.pen_width.unwrap_or(PEN_DEFAULT)
    }

    pub fn notes(&self) -> &[Note] {
        self.notes.all()
    }

    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    pub fn desk(&self) -> Desk {
        self.desk
    }

    /// The number the next new note gets.
    pub fn next_note(&self) -> u32 {
        self.notes.next()
    }

    fn draft_id(&self, draft: &Draft) -> u32 {
        draft.note.unwrap_or_else(|| self.next_note())
    }

    /// Whether picking may start. A window is picked by clicking it, which the panel shows,
    /// while a region and a screen have pickers of their own.
    pub fn pick(&mut self, kind: snapshot::TargetKind) -> bool {
        if self.shared {
            return false;
        }
        self.error = None;
        self.picking = kind == snapshot::TargetKind::Window;
        true
    }

    pub fn cancel_pick(&mut self) {
        self.picking = false;
    }

    /// The outcome of a pick. A new target starts without the notes of the last one, see
    /// [`Notes::forget`].
    pub fn picked(&mut self, target: Option<Target>) {
        self.picking = false;
        let Some(target) = target else { return };
        if self.shared {
            return;
        }
        self.choose(Some(target));
    }

    fn choose(&mut self, target: Option<Target>) {
        self.target = target;
        self.preview = None;
        self.error = None;
        self.notes.forget();
        self.close_pinboard();
        self.sent = None;
    }

    pub fn start_share(&mut self) -> bool {
        if self.target.is_none() || self.shared {
            return false;
        }
        self.shared = true;
        self.sent = None;
        self.error = None;
        true
    }

    pub fn stop_share(&mut self) {
        self.shared = false;
        self.working = None;
        self.clicked = None;
        self.sent = None;
        self.close_pinboard();
    }

    /// The shared window closed: the share ends the way the person sees it end.
    pub fn lose(&mut self) {
        self.stop_share();
        self.choose(None);
        self.error = Some(ErrorCode::WindowClosed);
    }

    pub fn fail(&mut self, error: ErrorCode) {
        self.error = Some(error);
    }

    pub fn dismiss_error(&mut self) {
        self.error = None;
    }

    /// Whether the MCP server can reach the panel. While it cannot, the page says so above
    /// every other error and offers no way to wave it off.
    pub fn set_reachable(&mut self, reachable: bool) {
        self.unreachable = !reachable;
    }

    /// A window's title and size as they are now, since both change while it is chosen.
    pub fn retitle(&mut self, title: String, width: u32, height: u32) {
        if let Some(target) = self.target.as_mut().filter(|target| target.kind == snapshot::TargetKind::Window) {
            (target.title, target.width, target.height) = (title, width, height);
        }
    }

    pub fn set_preview(&mut self, preview: Option<String>) {
        self.preview = preview;
    }

    pub fn set_missing(&mut self, missing: Option<Missing>) {
        self.missing = missing;
    }

    /// The assistant asked for something on the share.
    pub fn request(&mut self, action: Action, now: Instant) {
        if self.shared {
            self.working = Some((action, now));
        }
    }

    /// Where on the share the assistant just clicked, as fractions of its width and height.
    pub fn clicked(&mut self, x: f64, y: f64) {
        if self.shared {
            self.clicks = self.clicks.wrapping_add(1);
            self.clicked = Some(Click { x, y, n: self.clicks });
        }
    }

    /// Lets the work light go out once the assistant has paused long enough.
    pub fn tick(&mut self, now: Instant) {
        if self.working.as_ref().is_some_and(|(_, at)| now.duration_since(*at) >= WORK_SPAN) {
            self.working = None;
        }
    }

    pub fn toggle_pinboard(&mut self) {
        if !self.shared {
            return;
        }
        if self.open {
            self.close_pinboard();
        } else {
            self.open = true;
            self.sent = None;
            self.tool.get_or_insert(Tool::Mark);
        }
    }

    fn close_pinboard(&mut self) {
        self.open = false;
        self.list_open = false;
        self.draft = None;
    }

    /// Takes a tool in hand, or puts it down when it is the one in hand.
    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = (self.tool != Some(tool)).then_some(tool);
    }

    pub fn tool_in_hand(&self) -> Option<Tool> {
        self.tool
    }

    pub fn set_bar_low(&mut self, low: bool) {
        self.bar_low = low;
    }

    pub fn set_bar_colour(&mut self, colour: &str) {
        self.settings.bar_colour = Some(colour.into());
        self.store_settings();
    }

    pub fn set_pen_width(&mut self, width: f64) {
        self.settings.pen_width = Some(width.round().clamp(f64::from(PEN_MIN), f64::from(PEN_MAX)) as u32);
        self.store_settings();
    }

    pub fn set_tray(&mut self, shown: bool) {
        self.tray = shown;
    }

    pub fn set_close_to_tray(&mut self, on: bool) {
        self.settings.close_to_tray = Some(on);
        self.store_settings();
    }

    pub fn set_minimise_to_tray(&mut self, on: bool) {
        self.settings.minimise_to_tray = Some(on);
        self.store_settings();
    }

    pub fn set_language(&mut self, code: &str) {
        self.settings.language = Some(Lang::of(code).code().to_owned());
        self.store_settings();
    }

    /// The language picked in the panel, `None` while it follows the system's.
    pub fn language(&self) -> Option<Lang> {
        self.settings.language.as_deref().map(Lang::of)
    }

    pub fn closes_to_tray(&self) -> bool {
        self.tray && self.settings.close_to_tray.unwrap_or(true)
    }

    pub fn minimises_to_tray(&self) -> bool {
        self.tray && self.settings.minimise_to_tray.unwrap_or(false)
    }

    /// Takes over what 1.x kept wherever nothing is set here yet.
    pub fn carry_over(&mut self, legacy: &Legacy) {
        let before = self.settings.clone();
        if self.settings.bar_colour.is_none() {
            self.settings.bar_colour = legacy.hue().map(str::to_owned);
        }
        if self.settings.pen_width.is_none() {
            self.settings.pen_width = legacy.pen_width();
        }
        if self.settings != before {
            self.store_settings();
        }
    }

    fn store_settings(&self) {
        if let Some(file) = &self.settings_file {
            let _ = write(file, &serde_json::to_string(&self.settings).expect("settings always serialize"));
        }
    }

    pub fn toggle_note_list(&mut self) {
        if self.open {
            self.list_open = !self.list_open;
        }
    }

    pub fn toggle_marks(&mut self) {
        self.marks_hidden = !self.marks_hidden;
    }

    pub fn marks_hidden(&self) -> bool {
        self.marks_hidden
    }

    /// What the person did on the pinboard's surface. `shot` is the share as it looks, taken
    /// only for a note just begun. Returns whether the open note's card takes the keyboard, as
    /// it does once its marks changed, so what is typed next lands in the note.
    pub fn on_pinboard(&mut self, event: Event, shot: impl FnOnce() -> Option<Shot>) -> bool {
        if let Event::Gone = event {
            self.lose();
            return false;
        }
        if !self.shared || !self.open {
            return false;
        }
        let marks = matches!(event, Event::Began(_) | Event::Added(_) | Event::Drew(_) | Event::Removed(_) | Event::Opened(_));
        match event {
            Event::Began(mark) => self.begin(mark.into(), shot),
            Event::Added(mark) => match self.draft.as_mut() {
                Some(draft) if draft.marks.len() < MOST_MARKS => draft.marks.push(mark.into()),
                Some(_) => {}
                None => self.begin(mark.into(), shot),
            },
            Event::Drew(stroke) => {
                let drawing = self.draft.as_mut().and_then(|draft| draft.marks.iter_mut().rev().find_map(|mark| match mark {
                    Mark::Drawing(strokes) => Some(strokes),
                    Mark::Box { .. } => None,
                }));
                match drawing {
                    Some(strokes) => strokes.push(stroke.into()),
                    None => self.begin(Mark::Drawing(vec![stroke.into()]), shot),
                }
            }
            Event::Removed(index) => {
                if let Some(draft) = self.draft.as_mut().filter(|draft| draft.marks.len() > 1 && index < draft.marks.len()) {
                    draft.marks.remove(index);
                }
            }
            Event::Opened(number) => {
                self.go_to_note(number);
            }
            Event::Key(Key::Tool(tool)) => self.set_tool(tool.into()),
            Event::Key(Key::Escape) if self.draft.is_some() => self.draft = None,
            Event::Key(Key::Escape) => self.tool = None,
            Event::Dismissed => self.close_pinboard(),
            Event::Picked(_) | Event::FocusNote | Event::Gone => {}
        }
        marks && self.draft.is_some()
    }

    fn begin(&mut self, mark: Mark, shot: impl FnOnce() -> Option<Shot>) {
        self.draft = Some(Draft { note: None, marks: vec![mark], shot: shot() });
    }

    fn draft_for(&self, id: u32) -> Option<&Draft> {
        self.draft.as_ref().filter(|draft| self.draft_id(draft) == id)
    }

    pub fn save_note(&mut self, id: u32, text: &str, author: &str) {
        let Some(draft) = self.draft_for(id).cloned() else { return };
        // A drawing whose strokes were all taken back marks nothing.
        if draft.marks.iter().any(|m| matches!(m, Mark::Drawing(s) if s.is_empty())) {
            return;
        }
        match draft.note {
            Some(number) => {
                self.notes.update(number, draft.marks, text, author);
            }
            None => {
                self.notes.add(draft.marks, text, author, draft.shot);
            }
        }
        self.draft = None;
        // A tool left in hand would turn the next plain click into another note.
        self.tool = None;
    }

    pub fn delete_note(&mut self, id: u32) {
        if self.draft_for(id).is_some() {
            self.draft = None;
        }
        self.notes.remove(id);
    }

    /// Takes back the last stroke of the open note's drawing, while it keeps one.
    pub fn undo_stroke(&mut self, id: u32) {
        if self.draft_for(id).is_none() {
            return;
        }
        let Some(draft) = self.draft.as_mut() else { return };
        let total: usize = draft.marks.iter().map(|m| m.strokes().len()).sum();
        if total <= 1 {
            return;
        }
        if let Some(Mark::Drawing(strokes)) = draft.marks.iter_mut().rev().find(|m| !m.strokes().is_empty()) {
            strokes.pop();
        }
    }

    pub fn drop_note(&mut self) {
        self.draft = None;
    }

    /// Opens a note from the list in the editor, if it is still there.
    pub fn go_to_note(&mut self, id: u32) -> bool {
        let Some(note) = self.notes.get(id) else { return false };
        self.draft = Some(Draft { note: Some(id), marks: note.marks.clone(), shot: None });
        self.list_open = false;
        true
    }

    /// Whether there is anything to send, and so a picture worth taking.
    pub fn can_send(&self) -> bool {
        self.target.is_some() && !self.notes.is_empty()
    }

    pub fn can_approve(&self) -> bool {
        self.target.is_some()
    }

    /// Hands every note on the pinboard to the assistant as the next round.
    pub fn send(&mut self, picture: &Picture, now: SystemTime) {
        if !self.can_send() {
            return;
        }
        let count = self.notes.len() as u32;
        self.post(picture, now, false, true);
        self.sent = Some(Sent { notes: count, approved: false });
    }

    /// Tells the assistant the person signed the share off, with the notes on the pinboard or
    /// leaving them there.
    pub fn approve(&mut self, with_notes: bool, picture: &Picture, now: SystemTime) {
        if !self.can_approve() {
            return;
        }
        let count = if with_notes { self.notes.len() as u32 } else { 0 };
        self.post(picture, now, true, with_notes);
        self.sent = Some(Sent { notes: count, approved: true });
    }

    fn post(&mut self, picture: &Picture, now: SystemTime, approved: bool, with_notes: bool) {
        let going: &[Note] = if with_notes { self.notes.all() } else { &[] };
        let mut rounds = self.lock_rounds();
        let number = rounds.next();
        let sealed = seal(going, &picture.shot, picture.density, Cover { number, title: &picture.title, sent: now, approved });
        rounds.send(number, sealed.fields);
        drop(rounds);
        if with_notes {
            self.notes.clear();
        }
        self.close_pinboard();
    }

    /// The notes on the pinboard as a page to save, without sending them.
    pub fn notes_page(&self, picture: &Picture, now: SystemTime, lang: Lang) -> Option<String> {
        if !self.can_send() {
            return None;
        }
        let number = self.lock_rounds().next();
        let sealed = seal(self.notes.all(), &picture.shot, picture.density, Cover { number, title: &picture.title, sent: now, approved: false });
        Some(page(&sealed.fields, &sealed.places, lang))
    }

    /// Whether the own desk may be set up now, which asks Windows for admin rights.
    pub fn set_up_desk(&mut self) -> bool {
        if !matches!(self.desk, Desk::Absent | Desk::Failed { reason: DeskFailure::Declined | DeskFailure::Unknown }) {
            return false;
        }
        self.desk = Desk::SettingUp;
        true
    }

    pub fn desk_set_up(&mut self, outcome: Result<(), DeskTrouble>) {
        self.desk = match outcome {
            Ok(()) => Desk::Closed,
            Err(DeskTrouble::Declined) => Desk::Failed { reason: DeskFailure::Declined },
            Err(DeskTrouble::Other) => Desk::Failed { reason: DeskFailure::Unknown },
        };
    }

    pub fn open_desk(&mut self) -> bool {
        if !self.desk.is_at_rest() {
            return false;
        }
        self.desk = Desk::Opening;
        true
    }

    pub fn on_desk(&mut self, event: DeskEvent) {
        self.desk = match (self.desk, event) {
            (Desk::Opening, DeskEvent::Connected) => Desk::Open { shown: false },
            (Desk::Open { .. }, DeskEvent::Shown(shown)) => Desk::Open { shown },
            (Desk::Opening | Desk::Open { .. }, DeskEvent::SignInFailed) => Desk::Failed { reason: DeskFailure::SignIn },
            (Desk::Opening, DeskEvent::Missing(program)) => Desk::Missing { program },
            (Desk::Opening, DeskEvent::BrokeOff) => Desk::Failed { reason: DeskFailure::Opening },
            (Desk::Opening | Desk::Open { .. }, DeskEvent::BrokeOff | DeskEvent::Ended) => Desk::Closed,
            (desk, _) => desk,
        };
    }

    pub fn close_desk(&mut self) -> bool {
        if !matches!(self.desk, Desk::Open { .. }) {
            return false;
        }
        self.desk = Desk::Closed;
        true
    }

    pub fn remove_desk(&self) -> bool {
        self.desk.is_at_rest()
    }

    /// A removal turned down at the Windows prompt leaves the desk as it was.
    pub fn desk_removed(&mut self, outcome: Result<(), DeskTrouble>) {
        if outcome.is_ok() && self.desk.is_at_rest() {
            self.desk = Desk::Absent;
        }
    }
}

#[cfg(test)]
mod tests;
