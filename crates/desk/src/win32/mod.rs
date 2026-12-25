//! The desk on Windows: a top-level window, pictured with PrintWindow, read through UI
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

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use ::windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetForegroundWindow, GetWindow, SetProcessDPIAware};

use self::input::Input;
use self::keys::{DOWN, UP};
use crate::geometry::{self, Rect};
use crate::{Action, Desk, Look, Refusal};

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
        let owned = unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        let title = window::title(h);
        let shareable = window::is_visible(h)
            && !window::is_cloaked(h)
            && !window::is_own(h)
            && !window::is_tool_window(h)
            && !owned
            && title != window::UNTITLED
            && !SHELL.contains(&window::class(h).as_str());
        let bounds = window::bounds(h);
        if shareable && !bounds.is_empty() {
            found.push(Window { handle: h.0 as isize, title, class: window::class(h), pid: window::pid(h), bounds });
        }
        true
    });
    found
}

/// The window a click at this screen point picks, if it may be shared.
pub fn window_at(x: i32, y: i32) -> Option<isize> {
    let h = window::root_at(x, y);
    let shareable = !h.is_invalid() && !window::is_own(h) && !SHELL.contains(&window::class(h).as_str());
    shareable.then_some(h.0 as isize)
}

/// What the app shows over the share while the desk works in it.
pub trait Overlay: Send {
    /// Lets the assistant's pointer reach a spot, in pixels from the share's top left corner,
    /// and returns once it is there. `clicks` is zero for scrolling and typing.
    fn aim(&self, _spot: (i32, i32), _clicks: u32) {}

    /// Takes the app's own windows out of the way of real input until [`Overlay::step_back`].
    fn step_aside(&self) {}

    fn step_back(&self) {}
}

impl Overlay for () {}

pub struct WindowDesk {
    window: isize,
    pid: u32,
    started: u64,
    /// The last click from the share's top left corner, where the pointer waits while it types.
    clicked: Option<(i32, i32)>,
    /// The control that took the last click, where keys go when the thread's focus lies elsewhere.
    clicked_control: Option<isize>,
    overlay: Box<dyn Overlay>,
}

impl WindowDesk {
    pub fn new(handle: isize, overlay: impl Overlay + 'static) -> Self {
        let (pid, started) = window::owner(HWND(handle as _));
        WindowDesk { window: handle, pid, started, clicked: None, clicked_control: None, overlay: Box::new(overlay) }
    }

    fn hwnd(&self) -> HWND {
        HWND(self.window as _)
    }

    /// Whether the window has closed, even when its handle has gone on to another one.
    pub fn is_gone(&self) -> bool {
        !window::exists(self.hwnd()) || window::owner(self.hwnd()) != (self.pid, self.started)
    }

    /// Whether the window shows nothing right now, so the app can hide its marks.
    pub fn is_hidden(&self) -> bool {
        window::is_minimized(self.hwnd()) || window::is_cloaked(self.hwnd())
    }

    pub fn bounds(&self) -> Rect {
        window::bounds(self.hwnd())
    }

    pub fn title(&self) -> String {
        window::title(self.hwnd())
    }

    /// Keeps menus the assistant opened from floating over the person's work. The app calls
    /// it now and then while sharing.
    pub fn sink_popups(&self) {
        window::sink_popups(self.hwnd());
    }

    // None when only real input in front reaches the right control.
    fn key_target(&self, root: HWND) -> Option<HWND> {
        window::key_target(root).or_else(|| {
            let control = HWND(self.clicked_control? as _);
            (window::exists(control) && window::root(control) == root).then_some(control)
        })
    }

    fn ready(&self) -> Result<(), Refusal> {
        if self.is_gone() {
            return Err(Refusal::new("The shared window has closed, so the share has ended."));
        }
        if window::is_minimized(self.hwnd()) && !window::unminimise(self.hwnd()) {
            return Err(Refusal::new("The shared window is minimized and did not come back."));
        }
        Ok(())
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
        let root = self.hwnd();
        let area = window::bounds(root);
        let (px, py) = geometry::to_screen(area, x, y)?;
        let spot = (px - area.x, py - area.y);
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
        input.post_click(target, px, py, right, double)?;
        Ok("Clicked.".to_owned())
    }

    fn scroll(&mut self, input: &mut Input, x: f64, y: f64, amount: f64) -> Result<String, Refusal> {
        let root = self.hwnd();
        let area = window::bounds(root);
        let (px, py) = geometry::to_screen(area, x, y)?;
        let notches = amount.round_ties_even() as i32;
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
        let root = self.hwnd();
        let area = window::bounds(root);
        self.overlay.aim(self.clicked.unwrap_or((area.width / 2, area.height / 2)), 0);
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
        let root = self.hwnd();
        let chord = input::chord(keys)?;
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

impl Desk for WindowDesk {
    fn look(&mut self) -> Result<Look, Refusal> {
        self.ready()?;
        let root = self.hwnd();
        let shot = capture::window_with_popups(root)?;
        let (width, height) = geometry::picture_size(shot.width as i32, shot.height as i32);
        let mut note = (window::is_chromium(root) && window::is_fully_covered(root)).then(|| COVERED.to_owned());
        if let Some(dialog) = window::modal_dialog(root) {
            note = Some(format!("The window waits on its dialog \"{}\", which this picture does not show. Type and key go to the dialog.", window::title(dialog)));
        }
        // Menus and dialogs are windows of their own and show in the picture, so they count too.
        let area = window::bounds(root);
        let windows = std::iter::once(root).chain(window::popups(root)).collect();
        let elements = automation::read(windows).map(|found| geometry::arrange(&found, area, geometry::scale(area.width, area.height))).unwrap_or_default();
        Ok(Look { png: shot.png(width, height), width, height, title: window::title(root), note, elements })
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

// These open real windows and need an interactive desktop of their own.
#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::io::{BufRead, BufReader, Write};

    use ::windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use ::windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WS_POPUP, WS_VISIBLE};
    use ::windows::core::w;
    use knightsight_protocol::{Reply, decode};

    use super::*;

    fn plain_window(style: WINDOW_STYLE, owner: Option<HWND>) -> HWND {
        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("KnightSight test"), style, 40, 40, 320, 200, owner, None, None, None).unwrap() }
    }

    fn desk_of(h: HWND) -> WindowDesk {
        WindowDesk::new(h.0 as isize, ())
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
    fn a_look_pictures_the_window_at_its_size() {
        let h = plain_window(WS_POPUP | WS_VISIBLE, None);
        let look = desk_of(h).look().unwrap();
        assert_eq!((look.width, look.height), (320, 200));
        assert_eq!(look.title, "KnightSight test");
        assert_eq!(&look.png[1..4], b"PNG");
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    #[ignore = "takes the pipe name for the whole machine"]
    fn the_pipe_answers_a_client_line_by_line() {
        thread::spawn(|| serve_pipe(|line| Reply { ok: true, message: Some(line.to_owned()), ..Reply::default() }));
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
