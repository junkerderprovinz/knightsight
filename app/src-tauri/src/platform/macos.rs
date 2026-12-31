//! The platform on macOS: the share's desk, its pictures, the permissions the system asks the
//! person for, the own desk, the global shortcuts and the one panel that may run.

pub mod window;

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;

use dispatch2::{DispatchQueue, run_on_main};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use knightsight_app_core::keys::Hotkey;
use knightsight_app_core::lang::Lang;
use knightsight_app_core::legacy::Legacy;
use knightsight_app_core::notes::Shot;
use knightsight_app_core::rounds::Rounds;
use knightsight_app_core::snapshot::{Desk, Missing};
use knightsight_app_core::{DeskEvent, DeskTrouble, Picture, picture};
use knightsight_desk::geometry::Rect;
use knightsight_desk::macos::{self, MacDesk};
use knightsight_desk::{Share as Shared, answer, for_own_desk};
use knightsight_overlay::{Overlay, Share};
use knightsight_protocol::Reply;
use objc2_app_kit::{NSWindow, NSWindowSharingType};
use objc2_foundation::{NSLocale, NSString, NSUserDefaults};
use tauri::WebviewWindow;

use super::own_desk::{HELPER, OwnDesk};

/// The socket the running panel listens on, in the person's own temporary folder.
const INSTANCE: &str = "knightsight-panel.sock";

static HELD: OnceLock<UnixListener> = OnceLock::new();

pub struct Platform {
    overlay: Overlay,
    share: Arc<Mutex<Option<Shared<MacDesk>>>>,
    desk: OwnDesk,
}

fn desk_for(share: Share, overlay: impl knightsight_desk::Overlay + 'static) -> MacDesk {
    match share {
        Share::Window(handle) => MacDesk::window(handle, overlay),
        Share::Region(area) => MacDesk::region(area, String::new(), overlay),
    }
}

/// macOS asks the person itself, the first time an app wants a permission.
fn ask_for_permissions() {
    if !macos::allowed_screen() {
        macos::ask_for_screen();
    }
    if !macos::allowed_input() {
        macos::ask_for_input();
    }
}

impl Platform {
    pub fn new(overlay: Overlay) -> Self {
        Platform { overlay, share: Arc::default(), desk: OwnDesk::default() }
    }

    pub fn webview_ready() -> bool {
        true
    }

    pub fn lang() -> Lang {
        NSLocale::preferredLanguages().firstObject().map_or(Lang::En, |tag| Lang::of(&tag.to_string()))
    }

    /// Where 1.x kept its notes and rounds, so they carry over.
    pub fn folder() -> Option<PathBuf> {
        env::home_dir().map(|home| home.join("Library/Application Support/KnightSight"))
    }

    /// What 1.x kept for the person in its defaults, which the app shares with it through the
    /// same bundle identifier. It had no bar colour to choose.
    pub fn legacy() -> Legacy {
        let defaults = NSUserDefaults::standardUserDefaults();
        let text = |name: &str| defaults.stringForKey(&NSString::from_str(name)).map(|value| value.to_string());
        Legacy { bar_colour: None, pen_width: text("PenWidth"), author: text("author") }
    }

    /// The web view names the accent to the page itself, as `AccentColor`.
    pub fn system_accent() -> Option<String> {
        None
    }

    /// Leaves one of the app's windows out of the pictures of the screen the assistant gets.
    pub fn keep_out_of_pictures(window: &WebviewWindow) {
        let Ok(ns) = window.ns_window() else { return };
        let ns = ns as usize;
        run_on_main(move |_| {
            let window = unsafe { &*(ns as *const NSWindow) };
            window.setSharingType(NSWindowSharingType::None);
        });
    }

    fn slot(&self) -> MutexGuard<'_, Option<Shared<MacDesk>>> {
        self.share.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A window's title and place, `None` once it has closed.
    pub fn window(handle: isize) -> Option<(String, Rect)> {
        let desk = MacDesk::window(handle, ());
        (!desk.is_gone()).then(|| (desk.title(), desk.area()))
    }

    pub fn area(share: Share) -> Rect {
        desk_for(share, ()).area()
    }

    /// Notes count in points, as the share's place does.
    pub fn density(_share: Share) -> f32 {
        1.0
    }

    /// The share as it looks, at the density of its screen.
    pub fn picture(&self, share: Share, title: &str) -> Option<Picture> {
        let desk = desk_for(share, self.overlay.clone());
        let shot = desk.shot().ok()?;
        let shot = picture::from_rgb(shot.width, shot.height, shot.pixels)?;
        Some(Picture { shot: Arc::new(shot), density: desk.density(), title: if let Share::Window(_) = share { desk.title() } else { title.to_owned() } })
    }

    /// A window as it looks when a note is begun on it. A region has none, as the pinboard
    /// lies over it.
    pub fn note_shot(share: Share) -> Option<Shot> {
        let Share::Window(_) = share else { return None };
        let shot = desk_for(share, ()).shot().ok()?;
        picture::from_rgb(shot.width, shot.height, shot.pixels).map(Arc::new)
    }

    /// The share for the panel's preview as a data URL that fits into a box of this size. A
    /// window that is minimized or elsewhere keeps the preview it had.
    pub fn preview(share: Share, width: u32, height: u32) -> Option<String> {
        let desk = desk_for(share, ());
        if desk.is_hidden() {
            return None;
        }
        let shot = desk.shot().ok()?;
        picture::from_rgb(shot.width, shot.height, shot.pixels).map(|shot| picture::preview(&shot, width, height))
    }

    pub fn start(&self, share: Share) {
        ask_for_permissions();
        *self.slot() = Some(Shared::new(desk_for(share, self.overlay.clone())));
    }

    pub fn stop(&self) {
        *self.slot() = None;
    }

    /// The reply to one request line. While the own desk is open and nothing on the screen is
    /// shared, the desk answers it, without either lock held, since that may take a while.
    pub fn answer(&self, line: &str, rounds: &Mutex<Rounds>, desk_open: bool) -> Reply {
        let mut share = self.slot();
        if for_own_desk(line, share.is_some(), desk_open) {
            drop(share);
            if let Some(reply) = self.desk.relay(line) {
                return reply;
            }
            share = self.slot();
        }
        let mut rounds = rounds.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        answer(line, share.as_mut(), &mut *rounds)
    }

    /// Where the assistant's last click went on the share, told once.
    pub fn take_click(&self) -> Option<(f64, f64)> {
        self.slot().as_mut().and_then(Shared::take_click)
    }

    /// The MCP server reaches the panel on its loopback port, which the shell serves.
    pub fn serve_pipe(_answer: impl FnMut(&str) -> Reply + Send + 'static, _held: impl FnMut(bool) + Send + 'static) {}

    /// Screen Recording and Accessibility, which the panel asks for until both are granted.
    pub fn missing() -> Option<Missing> {
        Some(Missing { screen: !macos::allowed_screen(), input: !macos::allowed_input() })
    }

    pub fn desk_state(&self) -> Desk {
        if knightsight_tisch::Desk::is_supported() { Desk::Closed } else { Desk::Unsupported }
    }

    pub fn set_up_desk(&self, _owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        Err(DeskTrouble::Other)
    }

    pub fn remove_desk(&self, _owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        Err(DeskTrouble::Other)
    }

    pub fn open_desk(&self, owner: &WebviewWindow) -> Option<Receiver<DeskEvent>> {
        ask_for_permissions();
        Some(self.desk.open(owner))
    }

    pub fn show_desk(&self, visible: bool) {
        self.desk.show(visible);
    }

    pub fn close_desk(&self) {
        self.desk.close();
    }

    /// Runs the own desk's helper where this start of the program is meant to be that.
    pub fn desk_helper() -> Option<ExitCode> {
        env::args_os().nth(1).is_some_and(|arg| arg == HELPER).then(knightsight_tisch::inside)
    }

    /// Listens on the socket for as long as the process runs. When another panel answers on
    /// it, this start knocks there and ends, and that panel comes forward. A socket nobody
    /// answers on is left from a panel that crashed.
    pub fn first_instance() -> bool {
        let path = env::temp_dir().join(INSTANCE);
        let listener = match UnixListener::bind(&path) {
            Err(e) if e.kind() == ErrorKind::AddrInUse => {
                if UnixStream::connect(&path).is_ok() {
                    return false;
                }
                let _ = fs::remove_file(&path);
                UnixListener::bind(&path)
            }
            bound => bound,
        };
        if let Ok(listener) = listener {
            let _ = HELD.set(listener);
        }
        true
    }

    /// Calls `knocked` whenever another start finds this panel running.
    pub fn on_second_start(knocked: impl Fn() + Send + 'static) {
        let Some(listener) = HELD.get() else { return };
        thread::spawn(move || {
            for _ in listener.incoming().flatten() {
                knocked();
            }
        });
    }

    /// Shows a window of the panel and gives it the keyboard.
    pub fn show(window: &WebviewWindow) {
        let _ = window.show();
        let _ = window.set_focus();
    }

    pub fn raise(handle: isize) {
        macos::raise(handle);
    }

    pub fn open_url(url: &str) {
        let _ = Command::new("open").arg(url).spawn();
    }
}

/// The keys 1.x used on the Mac: Ctrl+Option+Shift+X ends the share, Cmd+Shift+A opens the
/// pinboard.
fn hotkey(key: Hotkey) -> HotKey {
    match key {
        Hotkey::StopShare => HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT), Code::KeyX),
        Hotkey::Pinboard => HotKey::new(Some(Modifiers::META | Modifiers::SHIFT), Code::KeyA),
    }
}

/// The global shortcuts. Carbon hears them on the main thread, which hands them to a thread of
/// their own so a slow answer never holds up the windows.
pub struct Hotkeys {
    manager: Option<Arc<GlobalHotKeyManager>>,
}

impl Hotkeys {
    pub fn start(pressed: impl Fn(Hotkey) + Send + Sync + 'static) -> Hotkeys {
        let manager = run_on_main(|_| {
            let manager = GlobalHotKeyManager::new().ok()?;
            // Keys another program holds already stay with it, and the shortcut is missing, as in 1.x.
            let _ = manager.register(hotkey(Hotkey::StopShare));
            Some(Arc::new(manager))
        });
        let (tell, told) = mpsc::channel();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            let key = [Hotkey::StopShare, Hotkey::Pinboard].into_iter().find(|&key| hotkey(key).id() == event.id());
            if let Some(key) = key.filter(|_| event.state() == HotKeyState::Pressed) {
                let _ = tell.send(key);
            }
        }));
        thread::spawn(move || {
            for key in told {
                pressed(key);
            }
        });
        Hotkeys { manager }
    }

    pub fn hold_pinboard(&self, hold: bool) {
        let Some(manager) = self.manager.clone() else { return };
        DispatchQueue::main().exec_async(move || {
            let key = hotkey(Hotkey::Pinboard);
            let _ = if hold { manager.register(key) } else { manager.unregister(key) };
        });
    }
}
