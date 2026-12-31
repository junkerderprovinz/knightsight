//! The Mac desk itself: what the picker may offer, and a share that looks and acts.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType, CGPreflightPostEventAccess, CGPreflightScreenCaptureAccess, CGRequestPostEventAccess, CGRequestScreenCaptureAccess};

use super::input::{self, Input, Route};
use super::keys;
use super::layout::SystemLayout;
use super::press::Answer;
use super::rules::{self, WindowInfo};
use super::{ax, capture, roles, windows};
use crate::geometry::{self, Rect};
use crate::marking::{Marking, Part};
use crate::{Action, Desk, Look, Overlay, Refusal, Shot};

/// The layer the window server puts open menus on.
const MENU_LAYER: i32 = 101;

const MENU_OPEN: &str = " A menu is open, so the window stays in front until it closes.";
pub const NO_SCREEN: &str = "KnightSight is not allowed to record the screen yet. The person at the Mac can turn it on in System Settings under Privacy & Security, Screen Recording.";
pub const NO_INPUT: &str = "KnightSight is not allowed to send clicks and keys yet. The person at the Mac can turn it on in System Settings under Privacy & Security, Accessibility.";

/// A window the person may pick to share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: isize,
    pub title: String,
    pub pid: i32,
    pub bounds: Rect,
}

/// The windows on screen that can be shared, front to back.
pub fn open_windows() -> Vec<Window> {
    windows::visible()
        .into_iter()
        .filter(|w| w.is_shareable(windows::own_pid()))
        .map(|w| Window { handle: w.id as isize, title: w.title(), pid: w.pid, bounds: w.bounds })
        .collect()
}

/// The window a click at this point picks, if it may be shared.
pub fn window_at(x: i32, y: i32) -> Option<isize> {
    windows::front_at(x, y).filter(|w| w.is_shareable(windows::own_pid())).map(|w| w.id as isize)
}

/// The screens in the system's order, in points. A whole screen is shared as a region of
/// exactly its size.
pub fn screens() -> Vec<Rect> {
    windows::displays().into_iter().map(windows::display_bounds).collect()
}

/// Pixels per point on the screen that shows most of the area.
pub fn density_at(area: Rect) -> f64 {
    windows::density(windows::display_for(area))
}

/// Brings a window and its app to the front.
pub fn raise(handle: isize) {
    let Some(target) = windows::info(handle as u32) else { return };
    if let Some(window) = ax::window(&target) {
        ax::raise(&window);
    }
    ax::activate(target.pid);
}

pub fn allowed_screen() -> bool {
    CGPreflightScreenCaptureAccess()
}

pub fn allowed_input() -> bool {
    CGPreflightPostEventAccess()
}

/// macOS asks the person itself, the first time an app wants a permission.
pub fn ask_for_screen() {
    CGRequestScreenCaptureAccess();
}

pub fn ask_for_input() {
    CGRequestPostEventAccess();
}

enum Shared {
    /// The process comes along, since its window's number could by now name a later window.
    Window { id: u32, pid: i32 },
    /// A region has no window of its own. `focus` is the window last clicked inside it, which
    /// keys go to.
    Region { area: Rect, title: String, focus: Option<u32> },
}

/// The app that was in front when a click left a menu open in the holder, which keeps the front
/// until the menu closes.
#[derive(Clone, Copy)]
struct Lent {
    front: i32,
    holder: i32,
}

pub struct MacDesk {
    shared: Shared,
    /// The last click from the share's top left corner, where the arrow waits while it types.
    clicked: Option<(i32, i32)>,
    /// Locked while input goes to a window, so that nothing changes the front in the middle.
    lent: Arc<Mutex<Option<Lent>>>,
    overlay: Box<dyn Overlay>,
}

impl MacDesk {
    pub fn window(handle: isize, overlay: impl Overlay + 'static) -> Self {
        let id = handle as u32;
        let pid = windows::info(id).map_or(0, |w| w.pid);
        Self::sharing(Shared::Window { id, pid }, overlay)
    }

    /// A region of the screen, or a whole screen from [`screens`].
    pub fn region(area: Rect, title: impl Into<String>, overlay: impl Overlay + 'static) -> Self {
        Self::sharing(Shared::Region { area, title: title.into(), focus: None }, overlay)
    }

    fn sharing(shared: Shared, overlay: impl Overlay + 'static) -> Self {
        MacDesk { shared, clicked: None, lent: Arc::default(), overlay: Box::new(overlay) }
    }

    /// The shared window as it is now, `None` once it has closed.
    fn current(&self) -> Option<WindowInfo> {
        match self.shared {
            Shared::Window { id, pid } => windows::info(id).filter(|w| w.pid == pid),
            Shared::Region { .. } => None,
        }
    }

    fn is_window(&self) -> bool {
        matches!(self.shared, Shared::Window { .. })
    }

    pub fn is_gone(&self) -> bool {
        self.is_window() && self.current().is_none()
    }

    /// Whether the shared window is minimized, hidden or on another desktop.
    pub fn is_hidden(&self) -> bool {
        self.current().is_some_and(|w| !w.on_screen)
    }

    pub fn area(&self) -> Rect {
        match &self.shared {
            Shared::Window { .. } => self.current().map(|w| w.bounds).unwrap_or_default(),
            Shared::Region { area, .. } => *area,
        }
    }

    pub fn title(&self) -> String {
        match &self.shared {
            Shared::Window { .. } => self.current().map(|w| w.title()).unwrap_or_default(),
            Shared::Region { title, .. } => title.clone(),
        }
    }

    /// Pixels per point of the share's screen, which is also how many of a picture's pixels make
    /// one unit of the pinboard.
    pub fn density(&self) -> f32 {
        density_at(self.area()) as f32
    }

    /// The share at the density of its screen, without the app's own windows on it.
    pub fn shot(&self) -> Result<Shot, Refusal> {
        if !allowed_screen() {
            return Err(Refusal::new(NO_SCREEN));
        }
        let density = f64::from(self.density());
        match &self.shared {
            Shared::Window { .. } => {
                let shared = self.current().ok_or_else(gone)?;
                capture::window(&shared, &popups(&shared), density)
            }
            Shared::Region { area, .. } if capture::has_screenshots() || !self.overlay.lies_over(*area) => capture::region(*area, density),
            Shared::Region { area, .. } => {
                self.overlay.step_aside();
                thread::sleep(Duration::from_millis(40));
                let shot = capture::region(*area, density);
                self.overlay.step_back();
                shot
            }
        }
    }

    /// A minimized window draws nothing and takes no input, so it comes back first, behind the
    /// window the person works in.
    fn ready(&self) -> Result<(), Refusal> {
        let Some(shared) = self.current() else {
            return if self.is_window() { Err(gone()) } else { Ok(()) };
        };
        if shared.on_screen || bring_back(&shared) {
            return Ok(());
        }
        Err(Refusal::new("The shared window is minimized, hidden or on another desktop."))
    }

    /// The window whose accessibility tree stands for the share: the shared one, or the one
    /// under the middle of a region.
    fn read_window(&self, area: Rect) -> Option<WindowInfo> {
        match self.shared {
            Shared::Window { .. } => self.current(),
            Shared::Region { .. } => windows::front_at(area.x + area.width / 2, area.y + area.height / 2).filter(|w| w.pid != windows::own_pid()),
        }
    }

    /// Whether every part of the shared window lies under other windows, sampled on a grid, which
    /// is close enough to tell a buried window from a partly visible one.
    fn is_covered(&self) -> bool {
        let Some(shared) = self.current() else { return false };
        let mine: Vec<u32> = popups(&shared).into_iter().chain([shared.id]).collect();
        let b = shared.bounds;
        !(0..8).any(|i| {
            (0..8).any(|j| {
                let (x, y) = (b.x + (2 * i + 1) * b.width / 16, b.y + (2 * j + 1) * b.height / 16);
                windows::front_at(x, y).is_some_and(|w| mine.contains(&w.id))
            })
        })
    }

    /// The window a click at this point lands on. In a region that is whatever shows there.
    fn target(&mut self, x: i32, y: i32) -> Result<WindowInfo, Refusal> {
        rules::clear_of(&self.overlay.own_areas(), self.area(), x, y)?;
        if let Some(shared) = self.current() {
            return Ok(windows::visible().into_iter().find(|w| w.bounds.contains(x, y) && (w.id == shared.id || w.is_popup_of(&shared))).unwrap_or(shared));
        }
        let found = windows::front_at(x, y).ok_or_else(|| Refusal::new("No window that takes input lies at this point."))?;
        if found.pid == windows::own_pid() {
            return Err(Refusal::new("That point lies on KnightSight itself."));
        }
        if let Shared::Region { focus, .. } = &mut self.shared {
            *focus = Some(found.id);
        }
        Ok(found)
    }

    // In a region keys go to the window last clicked there, wherever it has moved since.
    fn key_target(&self) -> Result<WindowInfo, Refusal> {
        match &self.shared {
            Shared::Window { .. } => self.current().ok_or_else(gone),
            Shared::Region { focus, .. } => focus
                .and_then(windows::info)
                .ok_or_else(|| Refusal::new("Keys go to the window last clicked inside the region, and nothing has been clicked there yet.")),
        }
    }

    /// Runs `act` with the target in front, after a pause in the person's own input, and gives
    /// the front and the pointer back afterwards. With a point, the target has to be the window
    /// a click there reaches. A menu that just opened would close as the front moves on, so the
    /// target keeps it until the menu has closed.
    fn foreground(&self, target: &WindowInfo, at: Option<(i32, i32)>, may_open_menu: bool, input: &mut Input, act: impl FnOnce(&mut Input)) -> Result<String, Refusal> {
        wait_for_quiet()?;
        let pointer = input::pointer();
        let mut lent = locked(&self.lent);
        let front = person_front(*lent);
        // A menu lies above every window already, and raising the one below it would close it.
        let in_menu = at.is_some_and(|at| shows_menu(target.pid, at));
        if !in_menu {
            bring_forward(target, at)?;
        }
        act(input);
        thread::sleep(Duration::from_millis(150));
        let mut menu = menu_open(target.pid);
        // A menu takes a moment to open, and one that was clicked in a moment to fade out.
        for _ in 0..if may_open_menu { 10 } else { 0 } {
            if menu != in_menu {
                break;
            }
            thread::sleep(Duration::from_millis(50));
            menu = menu_open(target.pid);
        }
        input::warp(pointer);
        if menu {
            lend(&self.lent, &mut lent, Lent { front, holder: target.pid });
            return Ok(MENU_OPEN.to_owned());
        }
        *lent = None;
        if front != target.pid {
            ax::activate(front);
        }
        Ok(String::new())
    }

    fn click(&mut self, input: &mut Input, x: f64, y: f64, right: bool, double: bool, foreground: bool) -> Result<String, Refusal> {
        let area = self.area();
        let at = rules::to_points(area, self.scale(area), x, y)?;
        let target = self.target(at.0, at.1)?;
        let spot = (at.0 - area.x, at.1 - area.y);
        self.clicked = Some(spot);
        self.overlay.aim(spot, if double { 2 } else { 1 });
        if !(right || double || foreground) {
            let mut lent = locked(&self.lent);
            let front = person_front(*lent);
            match press_control(&target, at) {
                Answer::Pressed => {
                    if !menu_open(target.pid) {
                        return Ok("Clicked.".to_owned());
                    }
                    lend(&self.lent, &mut lent, Lent { front, holder: target.pid });
                    return Ok(format!("Clicked.{MENU_OPEN}"));
                }
                Answer::Unclear => return Err(Refusal { message: "The program stopped answering during the click.".to_owned(), delivered: true }),
                Answer::Untouched => {}
            }
        }
        let menu = self.foreground(&target, Some(at), true, input, |input| input.click(at, right, double, Route::System))?;
        Ok(format!("Clicked, briefly in the foreground.{menu}"))
    }

    fn scroll(&mut self, input: &mut Input, x: f64, y: f64, amount: f64) -> Result<String, Refusal> {
        let area = self.area();
        let at = rules::to_points(area, self.scale(area), x, y)?;
        let target = self.target(at.0, at.1)?;
        self.overlay.aim((at.0 - area.x, at.1 - area.y), 0);
        let notches = amount.round_ties_even() as i32;
        let menu = self.foreground(&target, Some(at), false, input, |input| input.scroll(at, notches, Route::System))?;
        Ok(format!("Scrolled, briefly in the foreground.{menu}"))
    }

    // The arrow shows typing at the last click, or in the middle of the share before any click.
    fn aim_at_keys(&self) {
        let area = self.area();
        self.overlay.aim(self.clicked.unwrap_or((area.width / 2, area.height / 2)), 0);
    }

    fn type_text(&mut self, input: &mut Input, text: &str) -> Result<String, Refusal> {
        let target = self.key_target()?;
        self.aim_at_keys();
        input.type_text(text, Route::Process(target.pid));
        // A dialog that a typed Return confirms closes halfway through, with part of the text in it.
        if windows::info(target.id).is_none() {
            return Err(Refusal { message: "The window closed while the text was being typed.".to_owned(), delivered: true });
        }
        Ok("Typed.".to_owned())
    }

    // An app runs its Cmd shortcuts through the menu bar, which it does only while active.
    fn press(&mut self, input: &mut Input, keys: &str) -> Result<String, Refusal> {
        let target = self.key_target()?;
        let chord = keys::chord(keys, &SystemLayout)?;
        self.overlay.keep();
        if !chord.modifiers.command {
            input.press(chord, Route::Process(target.pid));
            return Ok("Pressed.".to_owned());
        }
        let menu = self.foreground(&target, None, false, input, |input| input.press(chord, Route::System))?;
        Ok(format!("Pressed, briefly in the foreground.{menu}"))
    }

    fn scale(&self, area: Rect) -> f64 {
        rules::picture_scale(area, density_at(area))
    }
}

fn gone() -> Refusal {
    Refusal::new("The shared window has closed, so the share has ended.")
}

/// The menus, popovers and sheets the window has open.
fn popups(shared: &WindowInfo) -> Vec<u32> {
    windows::visible().into_iter().filter(|w| w.is_popup_of(shared)).map(|w| w.id).collect()
}

fn locked(lent: &Mutex<Option<Lent>>) -> MutexGuard<'_, Option<Lent>> {
    lent.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app the person works in, also while a menu keeps the front from it.
fn person_front(lent: Option<Lent>) -> i32 {
    lent.map_or_else(ax::front_pid, |lent| lent.front)
}

/// Notes who gets the front back, and watches the menu, since the person may close it too.
fn lend(slot: &Arc<Mutex<Option<Lent>>>, lent: &mut Option<Lent>, to: Lent) {
    if lent.replace(to).is_none() {
        let slot = Arc::downgrade(slot);
        thread::spawn(move || while still_lent(&slot) {});
    }
}

/// Gives the front back once the menu that kept it is closed. False once that is done, or once
/// the share has ended.
fn still_lent(slot: &Weak<Mutex<Option<Lent>>>) -> bool {
    thread::sleep(Duration::from_millis(100));
    let Some(slot) = slot.upgrade() else { return false };
    let mut slot = locked(&slot);
    let Some(Lent { front, holder }) = *slot else { return false };
    if menu_open(holder) {
        return true;
    }
    *slot = None;
    if rules::may_return_front(ax::front_pid(), front, holder) {
        ax::activate(front);
    }
    false
}

fn menu_open(pid: i32) -> bool {
    windows::visible().iter().any(|w| w.pid == pid && w.layer == MENU_LAYER)
}

fn shows_menu(pid: i32, (x, y): (i32, i32)) -> bool {
    windows::front_at(x, y).is_some_and(|w| w.pid == pid && w.layer == MENU_LAYER)
}

/// Presses the control under the point in the background. While a menu is open the app waits for
/// a real click, in the menu or next to it.
fn press_control(target: &WindowInfo, at: (i32, i32)) -> Answer {
    if menu_open(target.pid) || !rules::is_front_of_its_app(target, &windows::visible(), at) {
        return Answer::Untouched;
    }
    ax::press(target, at)
}

fn idle() -> Duration {
    let any_input = CGEventType(u32::MAX);
    Duration::from_secs_f64(CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, any_input).max(0.0))
}

fn wait_for_quiet() -> Result<(), Refusal> {
    let give_up = Instant::now() + Duration::from_secs(8);
    while idle() < Duration::from_millis(1200) {
        if Instant::now() > give_up {
            return Err(Refusal::new("This window needs the foreground for a moment, but the mouse or keyboard is in use."));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn bring_forward(target: &WindowInfo, at: Option<(i32, i32)>) -> Result<(), Refusal> {
    if let Some(window) = ax::window(target) {
        ax::raise(&window);
    }
    ax::activate(target.pid);
    for _ in 0..50 {
        let reached = at.is_none_or(|(x, y)| windows::front_at(x, y).is_some_and(|w| w.pid == target.pid));
        if ax::front_pid() == target.pid && reached {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(Refusal::new("The shared window cannot be brought to the front."))
}

/// Unminimizes the window and hands the front back to the app that had it, which leaves the
/// window behind what the person is working in.
fn bring_back(target: &WindowInfo) -> bool {
    let Some(window) = ax::minimized(target) else { return false };
    let front = ax::front_pid();
    ax::unminimize(&window);
    for _ in 0..40 {
        if windows::info(target.id).is_some_and(|w| w.on_screen) {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    if front != target.pid {
        ax::activate(front);
    }
    // The window counts as on screen while it still flies out of the Dock, and that takes
    // about half a second.
    thread::sleep(Duration::from_millis(800));
    windows::info(target.id).is_some_and(|w| w.on_screen)
}

impl Marking for MacDesk {
    fn parts(&self) -> Option<Vec<Part>> {
        ax::parts(&self.read_window(self.area())?)
    }
}

impl Desk for MacDesk {
    fn look(&mut self) -> Result<Look, Refusal> {
        self.ready()?;
        let shot = self.shot()?;
        let area = self.area();
        let scale = self.scale(area);
        let (width, height) = rules::picture_size(area, scale);
        let elements = if ax::trusted() {
            let nodes = self.read_window(area).and_then(|w| ax::controls(&w, area)).unwrap_or_default();
            geometry::arrange(&roles::found(&nodes), area, scale)
        } else {
            Vec::new()
        };
        let note = self
            .is_covered()
            .then(|| "The window is fully covered. Some programs, browsers among them, stop drawing then, so the picture may be out of date.".to_owned());
        Ok(Look { png: shot.png(width, height), width, height, title: self.title(), note, elements })
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        if !allowed_input() {
            return Err(Refusal::new(NO_INPUT));
        }
        self.ready()?;
        let mut input = Input::new();
        let done = match action {
            Action::Click { x, y, right, double, foreground } => self.click(&mut input, *x, *y, *right, *double, *foreground),
            Action::Scroll { x, y, amount } => self.scroll(&mut input, *x, *y, *amount),
            Action::Type(text) => self.type_text(&mut input, text),
            Action::Key(keys) => self.press(&mut input, keys),
        };
        done.map_err(|refusal| Refusal { delivered: refusal.delivered || input.sent, ..refusal })
    }
}
