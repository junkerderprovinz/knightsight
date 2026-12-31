//! The desk on Windows: a top-level window or a region of the screen, pictured with PrintWindow, read through UI
//! Automation and driven by posted messages, with real input as the fallback for windows that
//! take nothing else.

mod automation;
mod capture;
mod input;
mod keys;
mod pipe;
mod window;

use std::thread;
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::{HWND, LPARAM, RECT};
use ::windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use ::windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SW_RESTORE, SW_SHOW, SetProcessDPIAware, SetWindowDisplayAffinity, ShowWindow, WDA_EXCLUDEFROMCAPTURE,
};
use ::windows::core::BOOL;

use self::input::Input;
use self::keys::{DOWN, UP};
use crate::geometry::{self, Rect};
use crate::marking::{Marking, Part};
use crate::{Action, Desk, Look, Overlay, Refusal, Shot};

pub use self::pipe::serve_pipe;

/// The windows of the shell itself, which are never shared.
const SHELL: [&str; 4] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW"];

const COVERED: &str = "The window is fully covered. Chromium programs stop drawing then, so the picture may be out of date.";

/// Makes the process count in physical pixels on every screen. Call it once before any window
/// opens, or the coordinates of other programs come scaled.
pub fn become_dpi_aware() {
    if unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_err() {
        let _ = unsafe { SetProcessDPIAware() };
    }
}

/// A window the person may pick to share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: isize,
    pub title: String,
    pub class: String,
    pub pid: u32,
    pub bounds: Rect,
}

/// The windows on the desktop that can be shared, topmost first: visible, titled application
/// windows of other programs.
pub fn open_windows() -> Vec<Window> {
    let mut found = Vec::new();
    window::each(None, |h| {
        let bounds = window::bounds(h);
        if window::offered(h) && !window::is_own(h) && !SHELL.contains(&window::class(h).as_str()) && !bounds.is_empty() {
            found.push(Window { handle: h.0 as isize, title: window::title(h), class: window::class(h), pid: window::pid(h), bounds });
        }
        true
    });
    found
}

/// The first top-level window of another process, hidden ones included, whose title and class
/// pass `wanted`.
pub fn find_window(wanted: impl Fn(&str, &str) -> bool) -> Option<isize> {
    let mut found = None;
    window::each(None, |h| {
        if !window::is_own(h) && wanted(&window::title(h), &window::class(h)) {
            found = Some(h.0 as isize);
        }
        found.is_none()
    });
    found
}

/// Brings a top-level window to the front, restored when minimized and shown when hidden.
pub fn raise(handle: isize) {
    let h = HWND(handle as _);
    let _ = unsafe { ShowWindow(h, if window::is_minimized(h) { SW_RESTORE } else { SW_SHOW }) };
    window::activate(h);
}

/// Leaves one of KnightSight's own windows out of every picture of the screen, the pictures the
/// assistant gets included. False where Windows is too old to do so.
pub fn keep_out_of_pictures(handle: isize) -> bool {
    unsafe { SetWindowDisplayAffinity(HWND(handle as _), WDA_EXCLUDEFROMCAPTURE) }.is_ok()
}

/// The window a click at this screen point picks, if it may be shared.
pub fn window_at(x: i32, y: i32) -> Option<isize> {
    let h = window::root_at(x, y);
    let shareable = !h.is_invalid() && !window::is_own(h) && !SHELL.contains(&window::class(h).as_str());
    shareable.then_some(h.0 as isize)
}

/// The screens, in screen pixels. A whole screen is shared as a region of exactly its size.
pub fn screens() -> Vec<Rect> {
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
        let (found, r) = unsafe { (&mut *(data.0 as *mut Vec<Rect>), &*r) };
        found.push(Rect::from_edges(r.left, r.top, r.right, r.bottom));
        true.into()
    }
    let mut found: Vec<Rect> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut found as *mut Vec<Rect> as isize)) };
    found
}

enum Shared {
    /// Known by its process and that process's start too, since Windows hands the handle of a
    /// closed window on to newcomers.
    Window { handle: isize, pid: u32, started: u64 },
    /// A region has no window of its own. `focus` is the window that took the last click inside
    /// it, and keys only go there.
    Region { area: Rect, title: String, focus: Option<isize> },
}

pub struct WindowsDesk {
    shared: Shared,
    /// The last click from the share's top left corner, where the pointer waits while it types.
    clicked: Option<(i32, i32)>,
    /// The control that took the last click, where keys go when the thread's focus lies elsewhere.
    clicked_control: Option<isize>,
    overlay: Box<dyn Overlay>,
}

impl WindowsDesk {
    pub fn window(handle: isize, overlay: impl Overlay + 'static) -> Self {
        let (pid, started) = window::owner(HWND(handle as _));
        Self::sharing(Shared::Window { handle, pid, started }, overlay)
    }

    /// A region of the screen, or a whole screen from [`screens`].
    pub fn region(area: Rect, title: impl Into<String>, overlay: impl Overlay + 'static) -> Self {
        Self::sharing(Shared::Region { area, title: title.into(), focus: None }, overlay)
    }

    fn sharing(shared: Shared, overlay: impl Overlay + 'static) -> Self {
        WindowsDesk { shared, clicked: None, clicked_control: None, overlay: Box::new(overlay) }
    }

    fn handle(&self) -> Option<HWND> {
        match self.shared {
            Shared::Window { handle, .. } => Some(HWND(handle as _)),
            Shared::Region { .. } => None,
        }
    }

    /// Whether the shared window has closed, even when its handle has gone on to another one.
    pub fn is_gone(&self) -> bool {
        match self.shared {
            Shared::Window { handle, pid, started } => {
                let h = HWND(handle as _);
                !window::exists(h) || window::owner(h) != (pid, started)
            }
            Shared::Region { .. } => false,
        }
    }

    /// Whether the shared window shows nothing right now, so the app can hide its marks.
    pub fn is_hidden(&self) -> bool {
        self.handle().is_some_and(|h| window::is_minimized(h) || window::is_cloaked(h))
    }

    /// The share's place on the screen.
    pub fn area(&self) -> Rect {
        match &self.shared {
            Shared::Window { handle, .. } => window::bounds(HWND(*handle as _)),
            Shared::Region { area, .. } => *area,
        }
    }

    /// The share at its full size, without the app's own windows on it.
    pub fn shot(&self) -> Result<Shot, Refusal> {
        self.ready()?;
        self.picture()
    }

    /// How many of the share's pixels make one unit of the pinboard: a window's DPI over 96,
    /// so its notes grow along on a denser screen, and one for a region.
    pub fn density(&self) -> f32 {
        let dpi = self.handle().map_or(0, |h| unsafe { GetDpiForWindow(h) });
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }

    pub fn title(&self) -> String {
        match &self.shared {
            Shared::Window { handle, .. } => window::title(HWND(*handle as _)),
            Shared::Region { title, .. } => title.clone(),
        }
    }

    /// Keeps menus the assistant opened from floating over the person's work. The app calls
    /// it now and then while sharing a window.
    pub fn sink_popups(&self) {
        if let Some(h) = self.handle() {
            window::sink_popups(h);
        }
    }

    fn ready(&self) -> Result<(), Refusal> {
        let Some(h) = self.handle() else { return Ok(()) };
        if self.is_gone() {
            return Err(Refusal::new("The shared window has closed, so the share has ended."));
        }
        if window::is_minimized(h) && !window::unminimise(h) {
            return Err(Refusal::new("The shared window is minimized and did not come back."));
        }
        Ok(())
    }

    // A shared window gets its input posted, so nothing on top of it matters.
    fn keep_off(&self, x: i32, y: i32) -> Result<(), Refusal> {
        match self.shared {
            Shared::Window { .. } => Ok(()),
            Shared::Region { .. } => geometry::clear_of(&self.overlay.own_areas(), x, y),
        }
    }

    // The window a click at this point belongs to. In a region that is whatever shows there.
    fn root_for(&self, x: i32, y: i32) -> Result<HWND, Refusal> {
        if let Some(h) = self.handle() {
            return Ok(h);
        }
        let root = window::root_at(x, y);
        if root.is_invalid() || window::is_own(root) {
            return Err(Refusal::new("No window that takes input lies at this point."));
        }
        Ok(root)
    }

    // In a region keys go to the window last clicked there, wherever it has moved since.
    fn key_root(&self) -> Result<HWND, Refusal> {
        match self.shared {
            Shared::Window { handle, .. } => Ok(HWND(handle as _)),
            Shared::Region { focus, .. } => focus
                .map(|f| HWND(f as _))
                .filter(|&f| window::exists(f))
                .ok_or_else(|| Refusal::new("Keys go to the window last clicked inside the region, and nothing has been clicked there yet.")),
        }
    }

    // The windows whose controls a look lists, the share's own first. A region stands in for
    // the window under its centre, also while one of the app's windows lies over it. Menus and
    // dialogs are windows of their own and show in the picture, so they count too.
    fn readable(&self) -> Option<Vec<HWND>> {
        let area = self.area();
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        let mut root = self.handle().unwrap_or_else(|| window::root_at(x, y));
        if window::is_own(root) {
            root = window::other_at(x, y)?;
        }
        if root.is_invalid() || window::is_own(root) {
            return None;
        }
        Some(std::iter::once(root).chain(window::popups(root)).collect())
    }

    fn picture(&self) -> Result<Shot, Refusal> {
        let area = match &self.shared {
            Shared::Window { handle, .. } => return capture::window_with_popups(HWND(*handle as _)),
            Shared::Region { area, .. } => *area,
        };
        if !self.overlay.lies_over(area) {
            return capture::screen(area);
        }
        self.overlay.step_aside();
        thread::sleep(Duration::from_millis(40));
        let shot = capture::screen(area);
        self.overlay.step_back();
        shot
    }

    // None when only real input in front reaches the right control.
    fn key_target(&self, root: HWND) -> Option<HWND> {
        window::key_target(root).or_else(|| {
            let control = HWND(self.clicked_control? as _);
            (window::exists(control) && window::root(control) == root).then_some(control)
        })
    }

    /// For windows that only listen to real input: waits for a pause in the person's own
    /// input, takes the front for a moment and gives it back with the pointer where it was.
    fn foreground(&self, root: HWND, act: impl FnOnce()) -> Result<(), Refusal> {
        let give_up = Instant::now() + Duration::from_secs(8);
        while window::idle() < Duration::from_millis(1200) {
            if Instant::now() > give_up {
                return Err(Refusal::new("This window needs the foreground for a moment, but the mouse or keyboard is in use."));
            }
            thread::sleep(Duration::from_millis(100));
        }
        let cursor = window::cursor();
        let front = unsafe { GetForegroundWindow() };
        self.overlay.step_aside();
        let brought = window::activate(root);
        if brought {
            act();
            thread::sleep(Duration::from_millis(150));
        }
        window::put_cursor(cursor);
        window::activate(front);
        self.overlay.step_back();
        if brought { Ok(()) } else { Err(Refusal::new("The shared window cannot be brought to the front.")) }
    }

    fn click(&mut self, input: &mut Input, x: f64, y: f64, right: bool, double: bool, foreground: bool) -> Result<String, Refusal> {
        let area = self.area();
        let (px, py) = geometry::to_screen(area, x, y)?;
        self.keep_off(px, py)?;
        let spot = (px - area.x, py - area.y);
        let root = self.root_for(px, py)?;
        if let Shared::Region { focus, .. } = &mut self.shared {
            *focus = Some(root.0 as isize);
        }
        self.clicked = Some(spot);
        let target = window::deepest(window::popup_at(root, px, py), px, py);
        self.clicked_control = Some(target.0 as isize);
        let clicks = if double { 2 } else { 1 };
        // A page only opens a file picker for a click a person made.
        if window::needs_foreground(root) || foreground {
            self.overlay.aim(spot, clicks);
            self.foreground(root, || input.click(px, py, right, double))?;
            return Ok(match window::modal_dialog(root) {
                None => "Clicked, briefly in the foreground.".to_owned(),
                Some(dialog) => format!("Clicked, briefly in the foreground. The dialog \"{}\" opened, and type and key go to it.", window::title(dialog)),
            });
        }
        if right && window::is_chromium(root) {
            return Err(Refusal::new("Chromium programs take no right-click in the background. Their menus would stop responding."));
        }
        self.overlay.aim(spot, clicks);
        if window::is_dialog_button(target) {
            window::activate_within_thread(window::root(target));
        }
        if !right && window::is_covered_forms_button(target, px, py) {
            input.post_button_click(target, clicks)?;
        } else {
            input.post_click(target, px, py, right, double)?;
        }
        Ok("Clicked.".to_owned())
    }

    fn scroll(&mut self, input: &mut Input, x: f64, y: f64, amount: f64) -> Result<String, Refusal> {
        let area = self.area();
        let (px, py) = geometry::to_screen(area, x, y)?;
        self.keep_off(px, py)?;
        let notches = amount.round_ties_even() as i32;
        let root = self.root_for(px, py)?;
        self.overlay.aim((px - area.x, py - area.y), 0);
        if window::needs_foreground(root) {
            self.foreground(root, || input.scroll(px, py, notches))?;
            return Ok("Scrolled, briefly in the foreground.".to_owned());
        }
        // A browser drops the wheel when another window shows at that spot.
        let showing = window::root_at(px, py);
        if window::is_browser(root) && showing != root && !window::is_owned_by(showing, root) {
            let Some(target) = self.key_target(root) else {
                self.foreground(root, || input.scroll(px, py, notches))?;
                return Ok("Scrolled, briefly in the foreground.".to_owned());
            };
            let arrow = if notches > 0 { DOWN } else { UP };
            for _ in 0..3 * notches.unsigned_abs() {
                input.post_key(target, arrow, false)?;
            }
            return Ok("Scrolled with the arrow keys, since the spot is covered. They act where the last click went.".to_owned());
        }
        input.post_wheel(window::deepest(window::popup_at(root, px, py), px, py), px, py, notches)?;
        Ok("Scrolled.".to_owned())
    }

    fn type_text(&mut self, input: &mut Input, text: &str) -> Result<String, Refusal> {
        let root = self.key_root()?;
        let area = self.area();
        let spot = self.clicked.unwrap_or((area.width / 2, area.height / 2));
        self.keep_off(area.x + spot.0, area.y + spot.1)?;
        self.overlay.aim(spot, 0);
        if let Some(dialog) = window::modal_dialog(root) {
            // A file dialog opens a suggestion list under a half typed path, and that list takes
            // the rest of real input. Posted to the dialog's field the characters stay there.
            if let Some(field) = window::key_target(dialog).filter(|&field| field != dialog) {
                input.post_text(field, text)?;
                return Ok(format!("Typed into the dialog \"{}\".", window::title(dialog)));
            }
            self.foreground(dialog, || input.type_text(text))?;
            return Ok(format!("Typed into the dialog \"{}\", briefly in the foreground.", window::title(dialog)));
        }
        if window::needs_foreground(root) {
            self.foreground(root, || input.type_text(text))?;
            return Ok("Typed, briefly in the foreground.".to_owned());
        }
        let Some(target) = self.key_target(root) else {
            self.foreground(root, || input.type_text(text))?;
            return Ok("Typed, briefly in the foreground.".to_owned());
        };
        input.post_text(target, text)?;
        Ok("Typed.".to_owned())
    }

    fn press(&mut self, input: &mut Input, keys: &str) -> Result<String, Refusal> {
        let root = self.key_root()?;
        let chord = input::chord(keys)?;
        self.overlay.keep();
        if let Some(dialog) = window::modal_dialog(root) {
            self.foreground(dialog, || input.press(&chord))?;
            return Ok(format!("Pressed in the dialog \"{}\", briefly in the foreground.", window::title(dialog)));
        }
        // Chromium only runs key combinations in a window that really is active.
        if window::needs_foreground(root) || (window::is_chromium(root) && keys.contains('+')) {
            self.foreground(root, || input.press(&chord))?;
            return Ok("Pressed, briefly in the foreground.".to_owned());
        }
        let Some(target) = self.key_target(root) else {
            self.foreground(root, || input.press(&chord))?;
            return Ok("Pressed, briefly in the foreground.".to_owned());
        };
        input.post_chord(root, target, &chord)?;
        Ok("Pressed.".to_owned())
    }
}

impl Desk for WindowsDesk {
    fn look(&mut self) -> Result<Look, Refusal> {
        self.ready()?;
        let shot = self.picture()?;
        let (width, height) = geometry::picture_size(shot.width as i32, shot.height as i32);
        let mut note = None;
        if let Some(root) = self.handle() {
            if window::is_chromium(root) && window::is_fully_covered(root) {
                note = Some(COVERED.to_owned());
            }
            if let Some(dialog) = window::modal_dialog(root) {
                note = Some(format!("The window waits on its dialog \"{}\", which this picture does not show. Type and key go to the dialog.", window::title(dialog)));
            }
        }
        let area = self.area();
        let elements = self
            .readable()
            .and_then(automation::read)
            .map(|found| geometry::arrange(&found, area, geometry::scale(area.width, area.height)))
            .unwrap_or_default();
        Ok(Look { png: shot.png(width, height), width, height, title: self.title(), note, elements })
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        self.ready()?;
        let mut input = Input::default();
        let done = match action {
            Action::Click { x, y, right, double, foreground } => self.click(&mut input, *x, *y, *right, *double, *foreground),
            Action::Scroll { x, y, amount } => self.scroll(&mut input, *x, *y, *amount),
            Action::Type(text) => self.type_text(&mut input, text),
            Action::Key(keys) => self.press(&mut input, keys),
        };
        done.map_err(|refusal| Refusal { delivered: input.sent, ..refusal })
    }
}

impl Marking for WindowsDesk {
    fn parts(&self) -> Option<Vec<Part>> {
        let mut windows = self.readable()?;
        // The pinboard wants the menus on top, so the share's own window goes last.
        windows.rotate_left(1);
        automation::parts(windows)
    }
}

#[cfg(test)]
mod region_tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Panel {
        calls: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Overlay for Panel {
        fn keep(&self) {
            self.calls.lock().unwrap().push("keep");
        }

        fn own_areas(&self) -> Vec<Rect> {
            vec![Rect::new(100, 100, 200, 100)]
        }
    }

    fn region() -> WindowsDesk {
        WindowsDesk::region(Rect::new(0, 0, 800, 600), "Region 800 x 600", Panel::default())
    }

    #[test]
    fn keys_in_a_region_wait_for_a_click_there() {
        let refused = Err(Refusal::new("Keys go to the window last clicked inside the region, and nothing has been clicked there yet."));
        assert_eq!(region().act(&Action::Type("hi".into())), refused);
        assert_eq!(region().act(&Action::Key("enter".into())), refused);
    }

    #[test]
    fn a_click_on_the_apps_own_window_in_a_region_is_refused() {
        let click = Action::Click { x: 150.0, y: 150.0, right: false, double: false, foreground: false };
        assert_eq!(region().act(&click), Err(Refusal::new("That point lies on KnightSight itself.")));
        let scroll = Action::Scroll { x: 299.0, y: 199.0, amount: 2.0 };
        assert_eq!(region().act(&scroll), Err(Refusal::new("That point lies on KnightSight itself.")));
    }

    #[test]
    fn a_region_keeps_the_title_and_area_it_was_given() {
        let desk = region();
        assert_eq!((desk.title().as_str(), desk.area()), ("Region 800 x 600", Rect::new(0, 0, 800, 600)));
        assert_eq!(desk.density(), 1.0);
        assert!(!desk.is_gone());
        assert!(!desk.is_hidden());
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_key_press_holds_the_pointer() {
        use ::windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
        use ::windows::core::w;
        let h = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("KnightSight test"), WS_POPUP, 40, 40, 320, 200, None, None, None, None).unwrap() };
        let panel = Panel::default();
        WindowsDesk::window(h.0 as isize, panel.clone()).act(&Action::Key("a".into())).unwrap();
        assert_eq!(*panel.calls.lock().unwrap(), ["keep"]);
        unsafe { DestroyWindow(h).unwrap() };
    }
}

// These open real windows and need an interactive desktop of their own.
#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::io::{BufRead, BufReader, Write};

    use ::windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use ::windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_TOPMOST, SWP_NOACTIVATE, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WS_POPUP, WS_VISIBLE};
    use ::windows::core::w;
    use knightsight_protocol::{Reply, decode};

    use super::*;

    fn plain_window(style: WINDOW_STYLE, owner: Option<HWND>) -> HWND {
        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("KnightSight test"), style, 40, 40, 320, 200, owner, None, None, None).unwrap() }
    }

    fn desk_of(h: HWND) -> WindowsDesk {
        WindowsDesk::window(h.0 as isize, ())
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn an_own_window_can_be_kept_out_of_pictures() {
        use ::windows::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};
        let h = plain_window(WS_POPUP, None);
        assert!(keep_out_of_pictures(h.0 as isize));
        let mut affinity = 0;
        unsafe { GetWindowDisplayAffinity(h, &mut affinity).unwrap() };
        assert_eq!(affinity, WDA_EXCLUDEFROMCAPTURE.0);
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    fn a_window_clicks_pass_through_takes_none() {
        use ::windows::Win32::UI::WindowsAndMessaging::{WS_EX_LAYERED, WS_EX_TRANSPARENT};
        let make = |extra: WINDOW_EX_STYLE| unsafe {
            CreateWindowExW(extra, w!("STATIC"), w!("KnightSight test"), WS_POPUP, 40, 40, 320, 200, None, None, None, None).unwrap()
        };
        let plain = make(WINDOW_EX_STYLE(0));
        let through = make(WS_EX_LAYERED | WS_EX_TRANSPARENT);
        assert!(window::takes_clicks(plain));
        assert!(!window::takes_clicks(through));
        unsafe {
            DestroyWindow(plain).unwrap();
            DestroyWindow(through).unwrap();
        }
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_closed_window_counts_as_gone() {
        let h = plain_window(WS_POPUP, None);
        let desk = desk_of(h);
        assert!(!desk.is_gone());
        unsafe { DestroyWindow(h).unwrap() };
        assert!(desk.is_gone());
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_posted_character_counts_as_sent() {
        let h = plain_window(WS_POPUP, None);
        let mut input = Input::default();
        input.post_text(h, "a").unwrap();
        assert!(input.sent);
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn input_that_never_left_counts_as_unsent() {
        let h = plain_window(WS_POPUP, None);
        unsafe { DestroyWindow(h).unwrap() };
        let mut input = Input::default();
        assert_eq!(input.post_text(h, "a"), Err(Refusal::new("The window takes no input right now.")));
        assert!(!input.sent);
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn keys_go_to_the_dialog_a_window_waits_on() {
        let owner = plain_window(WS_POPUP | WS_VISIBLE, None);
        let dialog = plain_window(WS_POPUP | WS_VISIBLE, Some(owner));
        assert_eq!(window::modal_dialog(owner), None);
        let _ = unsafe { EnableWindow(owner, false) };
        assert_eq!(window::modal_dialog(owner), Some(dialog));
        unsafe {
            DestroyWindow(dialog).unwrap();
            DestroyWindow(owner).unwrap();
        }
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_shot_pictures_the_window_at_its_full_size() {
        let h = plain_window(WS_POPUP | WS_VISIBLE, None);
        let shot = desk_of(h).shot().unwrap();
        assert_eq!((shot.width, shot.height, shot.pixels.len()), (320, 200, 320 * 200 * 3));
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_look_pictures_the_window_at_its_size() {
        let h = plain_window(WS_POPUP | WS_VISIBLE, None);
        let look = desk_of(h).look().unwrap();
        assert_eq!((look.width, look.height), (320, 200));
        assert_eq!(look.title, "KnightSight test");
        assert_eq!(&look.png[1..4], b"PNG");
        unsafe { DestroyWindow(h).unwrap() };
    }

    fn button_of(root: HWND) -> HWND {
        let mut found = None;
        window::each(Some(root), |h| {
            if window::is_visible(h) && window::class(h).to_lowercase().contains("button") {
                found = Some(h);
            }
            found.is_none()
        });
        found.unwrap()
    }

    fn click_on(root: HWND, control: HWND) -> Result<String, Refusal> {
        let mut desk = desk_of(root);
        let (area, spot) = (desk.area(), window::bounds(control));
        let scale = geometry::scale(area.width, area.height);
        let x = f64::from(spot.x + spot.width / 2 - area.x) * scale;
        let y = f64::from(spot.y + spot.height / 2 - area.y) * scale;
        desk.act(&Action::Click { x, y, right: false, double: false, foreground: false })
    }

    fn wait_for<T>(mut look: impl FnMut() -> Option<T>) -> T {
        let give_up = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(found) = look() {
                return found;
            }
            assert!(Instant::now() < give_up, "nothing turned up");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn titled(title: &str) -> HWND {
        wait_for(|| {
            let mut found = None;
            window::each(None, |h| {
                if window::is_visible(h) && window::title(h) == title {
                    found = Some(h);
                }
                found.is_none()
            });
            found
        })
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_click_presses_the_button_of_a_dialog_that_lost_the_activation() {
        use ::windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use ::windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
        use ::windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IDOK, MB_OK, MessageBoxW};
        become_dpi_aware();
        let (done, answered) = std::sync::mpsc::channel();
        thread::spawn(move || done.send(unsafe { MessageBoxW(None, w!("Another copy is running."), w!("KnightSight dialog"), MB_OK) }));
        let dialog = titled("KnightSight dialog");
        let other = plain_window(WS_POPUP, None);
        unsafe {
            let (me, them) = (GetCurrentThreadId(), GetWindowThreadProcessId(dialog, None));
            assert!(AttachThreadInput(me, them, true).as_bool());
            SetActiveWindow(other).unwrap();
            let _ = AttachThreadInput(me, them, false);
        }
        let front = unsafe { GetForegroundWindow() };
        assert_eq!(click_on(dialog, button_of(dialog)).unwrap(), "Clicked.");
        assert_eq!(answered.recv_timeout(Duration::from_secs(2)), Ok(IDOK));
        assert_eq!(unsafe { GetForegroundWindow() }, front);
        unsafe { DestroyWindow(other).unwrap() };
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_click_presses_a_windows_forms_button_under_another_window() {
        use std::os::windows::process::CommandExt;

        use ::windows::Win32::System::SystemServices::SS_NOTIFY;
        use ::windows::Win32::System::Threading::CREATE_NO_WINDOW;
        const FORM: &str = "Add-Type -AssemblyName System.Windows.Forms; \
            $f = New-Object Windows.Forms.Form; $f.Text = 'KnightSight form'; $f.StartPosition = 'Manual'; $f.Left = 60; $f.Top = 60; \
            $b = New-Object Windows.Forms.Button; $b.Add_Click({ $f.Text = 'KnightSight clicked' }); $f.Controls.Add($b); \
            [void]$f.ShowDialog()";
        become_dpi_aware();
        let mut program = std::process::Command::new("powershell").args(["-NoProfile", "-Command", FORM]).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        let form = titled("KnightSight form");
        // Without SS_NOTIFY a static control lets the point through to what lies under it.
        let cover = plain_window(WS_POPUP | WS_VISIBLE | WINDOW_STYLE(SS_NOTIFY.0), None);
        let raised = unsafe { SetWindowPos(cover, Some(HWND_TOPMOST), 40, 40, 600, 600, SWP_NOACTIVATE) };
        let clicked = click_on(form, button_of(form));
        thread::sleep(Duration::from_secs(1));
        let title = window::title(form);
        program.kill().and_then(|()| program.wait()).unwrap();
        raised.unwrap();
        assert_eq!(clicked.unwrap(), "Clicked.");
        assert_eq!(title, "KnightSight clicked");
        unsafe { DestroyWindow(cover).unwrap() };
    }

    #[test]
    #[ignore = "takes the pipe name for the whole machine"]
    fn the_pipe_answers_a_client_line_by_line() {
        thread::spawn(|| serve_pipe(|line| Reply { ok: true, message: Some(line.to_owned()), ..Reply::default() }, |_| {}));
        let pipe = loop {
            match OpenOptions::new().read(true).write(true).open(r"\\.\pipe\knightsight") {
                Ok(pipe) => break pipe,
                Err(_) => thread::sleep(Duration::from_millis(50)),
            }
        };
        let mut reader = BufReader::new(pipe.try_clone().unwrap());
        let mut writer = pipe;
        writer.write_all(b"{\"cmd\":\"look\"}\n").unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let reply: Reply = decode(&line).unwrap();
        assert_eq!(reply.message.as_deref(), Some("{\"cmd\":\"look\"}"));
    }
}
