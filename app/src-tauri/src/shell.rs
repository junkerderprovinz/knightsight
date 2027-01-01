//! Holds the app's state and keeps everything that shows it in step: the page gets a new
//! snapshot as the state event, the overlay its frame and pinboard, and the pinboard's bar its
//! window, each only when something changed.

use std::fs;
use std::io::BufReader;
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use knightsight_app_core::bar::{self, Solid, Spot};
use knightsight_app_core::keys::Hotkey;
use knightsight_app_core::lang::Lang;
use knightsight_app_core::rounds::Rounds;
use knightsight_app_core::snapshot::{Action, Desk, ErrorCode, Snapshot, TargetKind};
use knightsight_app_core::{App, DeskEvent, Picture, overlay as mapping};
use knightsight_desk::geometry::Rect;
use knightsight_overlay::{Event, Frame, Overlay, Pick, Pinboard, Share};
use knightsight_protocol::Reply;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::platform::{Hotkeys, Platform};
use crate::tray;

/// The event the page listens for, see app/src/lib/backend/tauri.ts.
pub const STATE_EVENT: &str = "knightsight://state";

/// Where the MCP server finds the panel through an SSH tunnel, on the loopback only.
const PORT: u16 = 47613;
const PORT_RETRY: Duration = Duration::from_secs(2);

const TICK: Duration = Duration::from_millis(250);
const PREVIEW_EVERY: u32 = 4;
/// The box the preview is shrunk into, about twice the finder's size for dense screens.
const PREVIEW_BOX: (u32, u32) = (640, 400);

pub const BAR: &str = "bar";
/// Wide enough for the bar with every label in German. Its page drops the labels where the window
/// is narrower.
const BAR_SIZE: (f64, f64) = (1280.0, 560.0);
/// Where the bar stands in its window until its page reports it.
const BAR_GUESS: Solid = Solid { x: 40.0, y: 488.0, width: 1200.0, height: 56.0 };
/// How often the bar asks whether the pointer is over something it draws.
const HOVER: Duration = Duration::from_millis(30);

pub const CARD: &str = "card";
const CARD_SIZE: (f64, f64) = (520.0, 480.0);
/// Where the card stands in its window until its page reports it, about where a new note's does.
const CARD_GUESS: Solid = Solid { x: 16.0, y: 16.0, width: 380.0, height: 260.0 };

pub struct Shell {
    app: Mutex<App>,
    rounds: Arc<Mutex<Rounds>>,
    handle: AppHandle,
    overlay: Overlay,
    platform: Platform,
    /// What the target is on the screen, which the frame and the desk need.
    chosen: Mutex<Option<Share>>,
    /// Counts the changes, so a thread that shows its outcome late cannot undo a newer one.
    changes: AtomicU64,
    shown: Mutex<Shown>,
    hotkeys: OnceLock<Hotkeys>,
    spot: Mutex<Spot>,
    /// Whether the bar shows, read apart from `shown`, whose lock is held while it is placed.
    bar_open: AtomicBool,
    /// What the bar's page draws, the only part of its window that takes the mouse.
    solids: Mutex<Vec<Solid>>,
    /// The bar itself within its window.
    bar_box: Mutex<Solid>,
    /// Whether a button is held on the bar, the only time its window moves by being dragged.
    bar_held: AtomicBool,
    /// Whether the note's card shows, read apart from `shown` as `bar_open` is.
    card_open: AtomicBool,
    /// What the card's page draws.
    card_solids: Mutex<Vec<Solid>>,
    /// The card itself within its window.
    card_box: Mutex<Solid>,
    /// Whether a button is held on the card.
    card_held: AtomicBool,
    /// Whether the person dragged the card, which then stays there until another note opens.
    card_dragged: AtomicBool,
}

/// What the page, the overlay and the bar were last given.
#[derive(Default)]
struct Shown {
    change: u64,
    snapshot: Option<Snapshot>,
    frame: Option<Frame>,
    surface: Option<Pinboard>,
    bar: bool,
    /// Whether the pinboard's shortcut is held, which it is only while sharing.
    pinboard_key: bool,
    /// The box on the screen the open note's card stands beside.
    card: Option<Rect>,
}

/// The state after one change, as it is to be shown.
struct Outcome {
    change: u64,
    snapshot: Snapshot,
    surface: Option<Pinboard>,
    frame: Option<Frame>,
    chosen: Option<Share>,
    card: Option<Rect>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Shell {
    pub fn start(handle: AppHandle) -> Arc<Shell> {
        let (overlay, events) = Overlay::start();
        let platform = Platform::new(overlay.clone());
        let version = env!("CARGO_PKG_VERSION");
        let desk = platform.desk_state();
        let folder = Platform::folder().or_else(|| handle.path().app_local_data_dir().ok());
        let mut app = match folder {
            Some(folder) => App::open(version, desk, folder),
            None => App::new(version, desk),
        };
        app.carry_over(&Platform::legacy());
        app.language().unwrap_or_else(Platform::lang).speak();
        let shell = Arc::new(Shell {
            rounds: app.rounds(),
            app: Mutex::new(app),
            handle,
            overlay,
            platform,
            chosen: Mutex::new(None),
            changes: AtomicU64::new(0),
            shown: Mutex::new(Shown::default()),
            hotkeys: OnceLock::new(),
            spot: Mutex::new(Spot::default()),
            bar_open: AtomicBool::new(false),
            solids: Mutex::new(Vec::new()),
            bar_box: Mutex::new(BAR_GUESS),
            bar_held: AtomicBool::new(false),
            card_open: AtomicBool::new(false),
            card_solids: Mutex::new(Vec::new()),
            card_box: Mutex::new(CARD_GUESS),
            card_held: AtomicBool::new(false),
            card_dragged: AtomicBool::new(false),
        });

        let listener = shell.clone();
        thread::spawn(move || {
            for event in events {
                listener.on_overlay(event);
            }
            // The overlay's thread is gone, and with it every pick and the pinboard.
            listener.update(|app| app.set_reachable(false));
        });
        let pressed = shell.clone();
        let _ = shell.hotkeys.set(Hotkeys::start(move |key| pressed.on_hotkey(key)));
        let (pipe, held) = (shell.clone(), shell.clone());
        Platform::serve_pipe(move |line| pipe.answer(line), move |reachable| held.update(|app| app.set_reachable(reachable)));
        let port = shell.clone();
        thread::spawn(move || port.serve_port());
        let ticker = shell.clone();
        thread::spawn(move || ticker.tick());
        let hover = shell.clone();
        thread::spawn(move || hover.follow_pointer());
        // A crash or an update can leave the own desk running with nothing to open it.
        let left = shell.clone();
        thread::spawn(move || left.platform.close_desk());
        shell
    }

    pub fn set_language(&self, code: &str) {
        Lang::of(code).speak();
        self.update(|app| app.set_language(code));
        let _ = tray::translate(&self.handle);
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.app).snapshot()
    }

    pub fn main_window(&self) -> Option<WebviewWindow> {
        self.handle.get_webview_window("main")
    }

    /// Runs a change on the state and shows the outcome wherever it changed something.
    pub fn update<R>(&self, change: impl FnOnce(&mut App) -> R) -> R {
        let chosen = *lock(&self.chosen);
        let (result, outcome) = {
            let mut app = lock(&self.app);
            let result = change(&mut app);
            let outcome = Outcome {
                change: self.changes.fetch_add(1, Ordering::SeqCst) + 1,
                frame: app.target().and(chosen).map(|share| Frame { share, shared: app.is_shared() }),
                snapshot: app.snapshot(),
                surface: app.surface(Lang::spoken()),
                chosen,
                card: chosen.filter(|_| app.draft().is_some()).and_then(|share| app.card_spot(Platform::area(share), Platform::density(share))),
            };
            (result, outcome)
        };
        self.show(outcome);
        result
    }

    fn show(&self, Outcome { change, snapshot, surface, frame, chosen, card }: Outcome) {
        let mut shown = lock(&self.shown);
        if change < shown.change {
            return;
        }
        shown.change = change;
        if shown.frame != frame {
            self.overlay.frame(frame);
            shown.frame = frame;
        }
        if shown.surface != surface {
            self.overlay.pinboard(surface.clone());
            shown.surface = surface;
        }
        let open = snapshot.pinboard.open;
        if shown.bar != open {
            self.bar_open.store(open, Ordering::SeqCst);
            self.bar(open, chosen);
            shown.bar = open;
        }
        let editing = |snapshot: &Snapshot| snapshot.pinboard.editing.as_ref().map(|note| note.id);
        if shown.snapshot.as_ref().and_then(editing) != editing(&snapshot) {
            self.card_dragged.store(false, Ordering::SeqCst);
        }
        if shown.card != card {
            self.card(card);
            shown.card = card;
        }
        if shown.pinboard_key != snapshot.shared
            && let Some(hotkeys) = self.hotkeys.get()
        {
            hotkeys.hold_pinboard(snapshot.shared);
            shown.pinboard_key = snapshot.shared;
        }
        if shown.snapshot.as_ref() != Some(&snapshot) {
            let _ = self.handle.emit(STATE_EVENT, &snapshot);
            shown.snapshot = Some(snapshot);
        }
    }

    /// A see-through window over the share, made the first time it is needed.
    fn over_share(&self, label: &str, view: &str, (width, height): (f64, f64)) -> Option<WebviewWindow> {
        self.handle.get_webview_window(label).or_else(|| {
            let url = WebviewUrl::App(PathBuf::from(format!("index.html?view={view}")));
            let builder = WebviewWindowBuilder::new(&self.handle, label, url)
                .title("KnightSight")
                .inner_size(width, height)
                .decorations(false)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false);
            // macOS allows a see-through window only through its private API.
            #[cfg(not(target_os = "macos"))]
            let builder = builder.transparent(true);
            let window = builder.build().ok()?;
            Platform::keep_out_of_pictures(&window);
            Some(window)
        })
    }

    /// The part of the screen at a point that windows may cover, without the taskbar or dock.
    fn work_at(&self, x: i32, y: i32) -> Option<Rect> {
        let monitor = self.handle.monitor_from_point(f64::from(x), f64::from(y)).ok().flatten()?;
        let work = monitor.work_area();
        Some(Rect::new(work.position.x, work.position.y, work.size.width as i32, work.size.height as i32))
    }

    /// The pinboard's tools and list live in a window of their own over the share.
    fn bar(&self, open: bool, chosen: Option<Share>) {
        let (width, height) = chosen.map_or(BAR_SIZE, |share| self.bar_size(share));
        let Some(window) = self.over_share(BAR, "bar", (width, height)) else { return };
        if !open {
            let _ = window.hide();
            return;
        }
        let _ = window.set_size(LogicalSize::new(width, height));
        if let Some(share) = chosen {
            self.place_bar(&window, share);
        }
        let _ = window.show();
    }

    fn bar_size(&self, share: Share) -> (f64, f64) {
        let area = Platform::area(share);
        let Some(monitor) = self.handle.monitor_from_point(f64::from(area.x), f64::from(area.y)).ok().flatten() else { return BAR_SIZE };
        (BAR_SIZE.0.min(f64::from(monitor.work_area().size.width) / monitor.scale_factor()), BAR_SIZE.1)
    }

    /// Puts the bar's window where the bar in it stands right over the share, and tells whether
    /// that is in the lower half of the screen.
    fn place_bar(&self, window: &WebviewWindow, share: Share) -> Option<bool> {
        let area = Platform::area(share);
        let scale = window.scale_factor().unwrap_or(1.0);
        let px = |v: f64| (v * scale).round() as i32;
        let bar = *lock(&self.bar_box);
        let (width, height) = (px(bar.width), px(bar.height));
        // Asking for the work area waits on the main thread, which takes the spot itself while
        // the bar is dragged, so the spot is locked only after.
        let work = self.work_at(area.x, area.y);
        let (x, y) = lock(&self.spot).place(area, (width, height), work);
        let _ = window.set_position(PhysicalPosition::new(x - px(bar.x), y - px(bar.y)));
        work.map(|work| bar::stands_low(y, height, work))
    }

    /// The open note's card stands in a window of its own beside the note's first mark. The window
    /// keeps its size, as GTK holds a window that cannot be resized to the size it was made with,
    /// and lets the mouse through beside the card as the bar's does.
    fn card(&self, spot: Option<Rect>) {
        let Some(spot) = spot else {
            self.card_open.store(false, Ordering::SeqCst);
            if let Some(window) = self.handle.get_webview_window(CARD) {
                let _ = window.hide();
            }
            return;
        };
        let Some(window) = self.over_share(CARD, "card", CARD_SIZE) else { return };
        if !self.card_dragged.load(Ordering::SeqCst) {
            let card = *lock(&self.card_box);
            let work = self.work_at(spot.x, spot.y).unwrap_or(spot);
            let (x, y) = bar::card_window(spot, card, window.scale_factor().unwrap_or(1.0), work);
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
        if !window.is_visible().unwrap_or(false) {
            self.card_open.store(true, Ordering::SeqCst);
            Platform::show(&window);
        }
    }

    pub fn set_card_shape(&self, solids: Vec<Solid>, held: bool) {
        let card = solids.first().copied();
        *lock(&self.card_solids) = solids;
        self.card_held.store(held, Ordering::SeqCst);
        let (Some(card), false) = (card, held) else { return };
        *lock(&self.card_box) = card;
        let spot = lock(&self.shown).card;
        self.card(spot);
    }

    pub fn card_moved(&self) {
        if self.card_held.load(Ordering::SeqCst) {
            self.card_dragged.store(true, Ordering::SeqCst);
        }
    }

    pub fn reset_bar(&self) {
        lock(&self.spot).reset();
        self.settle_bar();
    }

    pub fn bar_moved(&self, to: PhysicalPosition<i32>, scale: f64) {
        if !self.bar_held.load(Ordering::SeqCst) {
            return;
        }
        let Some(share) = *lock(&self.chosen) else { return };
        let bar = *lock(&self.bar_box);
        let at = (to.x + (bar.x * scale).round() as i32, to.y + (bar.y * scale).round() as i32);
        lock(&self.spot).dragged(at, Platform::area(share));
    }

    /// Once no button is held, the bar goes back on the screen, and its page moves it to the end
    /// of the window that leaves room for what it opens. The page then reports the bar's new
    /// place in the window, and the window follows, so the bar stays put.
    pub fn set_bar_shape(&self, solids: Vec<Solid>, held: bool) {
        let bar = solids.first().copied();
        *lock(&self.solids) = solids;
        self.bar_held.store(held, Ordering::SeqCst);
        let (Some(bar), false) = (bar, held) else { return };
        *lock(&self.bar_box) = bar;
        self.settle_bar();
    }

    fn settle_bar(&self) {
        let (Some(window), Some(share)) = (self.handle.get_webview_window(BAR), *lock(&self.chosen)) else { return };
        if let Some(low) = self.place_bar(&window, share) {
            self.update(|app| app.set_bar_low(low));
        }
    }

    // The bar's and the card's windows are larger than what they draw, so wherever the pointer
    // is not over one of their boxes they let the mouse through to the share beneath.
    fn follow_pointer(self: Arc<Self>) {
        let mut through = [false; 2];
        loop {
            thread::sleep(HOVER);
            let windows = [(BAR, &self.bar_open, &self.solids), (CARD, &self.card_open, &self.card_solids)];
            for ((label, open, solids), through) in windows.into_iter().zip(&mut through) {
                if !open.load(Ordering::SeqCst) {
                    continue;
                }
                let Some(window) = self.handle.get_webview_window(label) else { continue };
                let (Ok(pointer), Ok(at), Ok(scale)) = (window.cursor_position(), window.inner_position(), window.scale_factor()) else { continue };
                let (x, y) = ((pointer.x - f64::from(at.x)) / scale, (pointer.y - f64::from(at.y)) / scale);
                let pass = !bar::holds(&lock(solids), x, y);
                if pass != *through && window.set_ignore_cursor_events(pass).is_ok() {
                    *through = pass;
                }
            }
        }
    }

    fn on_overlay(&self, event: Event) {
        match event {
            Event::Picked(picked) => {
                let target = picked.and_then(|picked| mapping::target(picked, Platform::window, Lang::spoken()));
                if let Some((_, share)) = &target
                    && !lock(&self.app).is_shared()
                {
                    *lock(&self.chosen) = Some(*share);
                }
                self.update(|app| app.picked(target.map(|(target, _)| target)));
                if let Some(main) = self.main_window() {
                    let _ = main.set_focus();
                }
            }
            Event::FocusNote => self.focus_card(),
            Event::Gone => {
                self.platform.stop();
                *lock(&self.chosen) = None;
                self.update(App::lose);
            }
            event => {
                let chosen = *lock(&self.chosen);
                if self.update(|app| app.on_pinboard(event, || chosen.and_then(Platform::note_shot))) {
                    self.focus_card();
                }
            }
        }
    }

    fn focus_card(&self) {
        if self.card_open.load(Ordering::SeqCst)
            && let Some(card) = self.handle.get_webview_window(CARD)
        {
            Platform::show(&card);
        }
    }

    fn on_hotkey(&self, key: Hotkey) {
        match key {
            Hotkey::StopShare => self.stop_share(),
            Hotkey::Pinboard => self.toggle_pinboard(),
        }
    }

    /// Opens or closes the pinboard. An open one brings the shared window forward to be marked.
    pub fn toggle_pinboard(&self) {
        let opened = self.update(|app| {
            app.toggle_pinboard();
            app.pinboard_open()
        });
        if opened && let Some(Share::Window(handle)) = *lock(&self.chosen) {
            Platform::raise(handle);
        }
    }

    pub fn pick(&self, kind: TargetKind) {
        if !self.update(|app| app.pick(kind)) {
            return;
        }
        self.overlay.pick(match kind {
            TargetKind::Window => Pick::Window,
            TargetKind::Region => Pick::Region,
            TargetKind::Screen => Pick::Screen { hint: Lang::spoken().screen_hint().to_owned() },
        });
    }

    pub fn cancel_pick(&self) {
        self.update(App::cancel_pick);
        self.overlay.cancel_pick();
    }

    pub fn start_share(&self) {
        let Some(share) = *lock(&self.chosen) else { return };
        if self.update(App::start_share) {
            self.platform.start(share);
        }
    }

    pub fn stop_share(&self) {
        self.platform.stop();
        self.update(App::stop_share);
    }

    pub fn send_notes(&self) {
        self.post(App::can_send, |app, picture, now| app.send(picture, now));
    }

    pub fn approve(&self, with_notes: bool) {
        self.post(App::can_approve, move |app, picture, now| app.approve(with_notes, picture, now));
    }

    // The notes go out with a picture taken right now, which a share that cannot be pictured
    // refuses.
    fn post(&self, ready: fn(&App) -> bool, post: impl FnOnce(&mut App, &Picture, SystemTime)) {
        if !ready(&lock(&self.app)) {
            return;
        }
        let Some(picture) = self.picture() else {
            self.update(|app| app.fail(ErrorCode::Capture));
            return;
        };
        self.update(|app| post(app, &picture, SystemTime::now()));
    }

    fn picture(&self) -> Option<Picture> {
        let share = (*lock(&self.chosen))?;
        let title = lock(&self.app).target()?.title.clone();
        self.platform.picture(share, &title)
    }

    /// Asks where to save the notes as a page and writes it there.
    pub fn save_notes(&self) {
        if !lock(&self.app).can_send() {
            return;
        }
        let Some(picture) = self.picture() else {
            self.update(|app| app.fail(ErrorCode::Capture));
            return;
        };
        let Some(page) = lock(&self.app).notes_page(&picture, SystemTime::now(), Lang::spoken()) else { return };
        let parent = self.handle.get_webview_window(BAR).or_else(|| self.main_window());
        let (name, kind) = (Lang::spoken().file_name(), Lang::spoken().file_kind());
        // The dialog gets a thread of its own, which nothing else has set up for COM.
        let _ = thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_file_name(name).add_filter(kind, &["html"]);
            if let Some(parent) = &parent {
                dialog = dialog.set_parent(parent);
            }
            if let Some(file) = dialog.save_file() {
                let _ = fs::write(file, page);
            }
        })
        .join();
    }

    pub fn go_to_note(&self, id: u32) {
        if self.update(|app| app.go_to_note(id)) {
            self.overlay.flash(id);
        }
    }

    pub fn closes_to_tray(&self) -> bool {
        lock(&self.app).closes_to_tray()
    }

    pub fn minimises_to_tray(&self) -> bool {
        lock(&self.app).minimises_to_tray()
    }

    pub fn set_up_desk(self: &Arc<Self>) {
        let Some(owner) = self.main_window() else { return };
        if !self.update(App::set_up_desk) {
            return;
        }
        let shell = self.clone();
        thread::spawn(move || {
            let outcome = shell.platform.set_up_desk(&owner);
            shell.update(|app| app.desk_set_up(outcome));
        });
    }

    pub fn open_desk(self: &Arc<Self>) {
        let Some(owner) = self.main_window() else { return };
        if !self.update(App::open_desk) {
            return;
        }
        let Some(events) = self.platform.open_desk(&owner) else {
            self.update(|app| app.on_desk(DeskEvent::BrokeOff));
            return;
        };
        let shell = self.clone();
        thread::spawn(move || {
            for event in events {
                shell.update(|app| app.on_desk(event));
            }
        });
    }

    /// Brings the own desk onto the screen or puts it away. The desk reports back once it did.
    pub fn show_desk(&self, visible: bool) {
        self.platform.show_desk(visible);
    }

    pub fn close_desk(self: &Arc<Self>) {
        if !self.update(App::close_desk) {
            return;
        }
        let shell = self.clone();
        thread::spawn(move || shell.platform.close_desk());
    }

    /// The own desk goes with the app. Its programs would otherwise run on unseen.
    pub fn quit(&self) {
        self.platform.close_desk();
    }

    pub fn remove_desk(self: &Arc<Self>) {
        let Some(owner) = self.main_window() else { return };
        if !lock(&self.app).remove_desk() {
            return;
        }
        let shell = self.clone();
        thread::spawn(move || {
            let outcome = shell.platform.remove_desk(&owner);
            shell.update(|app| app.desk_removed(outcome));
        });
    }

    /// One request line from the MCP server. Whatever it does on the share lights the panel and
    /// the frame, and a fetch of notes may tell the panel they arrived.
    fn answer(&self, line: &str) -> Reply {
        if let Some(action) = Action::of_request(line) {
            let label = Lang::spoken().doing(&action);
            if self.update(|app| {
                app.request(action, Instant::now());
                app.is_shared()
            }) {
                self.overlay.doing(label);
            }
        }
        let desk_open = matches!(lock(&self.app).desk(), Desk::Open { .. });
        let reply = self.platform.answer(line, &self.rounds, desk_open);
        let click = self.platform.take_click();
        self.update(|app| {
            if let Some((x, y)) = click {
                app.clicked(x, y);
            }
        });
        reply
    }

    // Another program may hold the port, such as a KnightSight that is still closing, so it is
    // tried again until it is free.
    fn serve_port(self: Arc<Self>) {
        loop {
            let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)) else {
                thread::sleep(PORT_RETRY);
                continue;
            };
            for stream in listener.incoming().flatten() {
                let shell = self.clone();
                thread::spawn(move || {
                    let Ok(reader) = stream.try_clone() else { return };
                    let _ = knightsight_desk::serve(BufReader::new(reader), stream, |line| shell.answer(line));
                });
            }
        }
    }

    fn tick(self: Arc<Self>) {
        let mut round: u32 = 0;
        let mut missing = None;
        loop {
            thread::sleep(TICK);
            self.update(|app| app.tick(Instant::now()));
            round = round.wrapping_add(1);
            if !round.is_multiple_of(PREVIEW_EVERY) {
                continue;
            }
            // The person grants a permission in System Settings, which tells nobody.
            let now = Platform::missing();
            if now != missing {
                missing = now;
                self.update(|app| app.set_missing(now));
            }
            let Some(share) = *lock(&self.chosen) else { continue };
            // Picturing a big window every second costs real time, and nobody sees the picture
            // while the panel sits in the tray or the taskbar.
            let seen = self.main_window().is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
            if !seen {
                continue;
            }
            let preview = Platform::preview(share, PREVIEW_BOX.0, PREVIEW_BOX.1);
            let window = match share {
                Share::Window(handle) => Platform::window(handle),
                Share::Region(_) => None,
            };
            self.update(|app| {
                if app.target().is_none() || *lock(&self.chosen) != Some(share) {
                    return;
                }
                if preview.is_some() {
                    app.set_preview(preview);
                }
                if let Some((title, area)) = window {
                    app.retitle(title, area.width.max(0) as u32, area.height.max(0) as u32);
                }
            });
        }
    }
}
