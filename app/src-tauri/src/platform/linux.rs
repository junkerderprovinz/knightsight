//! The platform on Linux: the share's desk on the X server or, in a Wayland session, through
//! the desktop portals, its pictures, the global shortcuts as key grabs on the root window or
//! through the portal and the one panel that may run.

pub mod window;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::Duration;

use gdk_wayland_sys::gdk_wayland_display_prefers_ssd;
use gdkx11::X11Window;
use gtk::gdk;
use gtk::prelude::*;
use knightsight_app_core::instance;
use knightsight_app_core::keys::{Hotkey, MOD_ALT, MOD_CONTROL, MOD_SHIFT};
use knightsight_app_core::lang::Lang;
use knightsight_app_core::legacy::Legacy;
use knightsight_app_core::notes::Shot;
use knightsight_app_core::rounds::Rounds;
use knightsight_app_core::snapshot::{Desk, Missing};
use knightsight_app_core::{DeskEvent, DeskTrouble, Picture, picture};
use knightsight_desk::geometry::Rect;
use knightsight_desk::x11::{self, X11Desk};
use knightsight_desk::{Action, Look, Refusal, Share as Shared, answer, for_own_desk};
use knightsight_overlay::{Overlay, Share};
use knightsight_protocol::Reply;
use knightsight_wayland::{PortalDesk, Shortcuts};
use serde_json::Value;
use tauri::WebviewWindow;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, Keycode, ModMask};
use x11rb::rust_connection::RustConnection;

use super::own_desk::{HELPER, OwnDesk};

/// The name of the abstract socket the running panel holds, gone with its process.
const INSTANCE: &[u8] = b"knightsight-panel";

static HELD: OnceLock<UnixListener> = OnceLock::new();

pub struct Platform {
    overlay: Overlay,
    share: Arc<Mutex<Option<Shared<LinuxDesk>>>>,
    desk: OwnDesk,
}

/// The desk a share is worked in.
enum LinuxDesk {
    X11(X11Desk),
    Portal(PortalDesk),
}

impl LinuxDesk {
    /// `None` for a share the portals no longer cast.
    fn of(share: Share, overlay: impl knightsight_desk::Overlay + 'static) -> Option<LinuxDesk> {
        if knightsight_wayland::is_session() {
            let desk = match share {
                Share::Window(id) => PortalDesk::window(id),
                Share::Region(area) => PortalDesk::region(area, overlay),
            };
            return desk.map(LinuxDesk::Portal);
        }
        Some(LinuxDesk::X11(match share {
            Share::Window(handle) => X11Desk::window(handle, overlay),
            Share::Region(area) => X11Desk::region(area, String::new(), overlay),
        }))
    }

    fn shot(&self) -> Result<knightsight_desk::Shot, Refusal> {
        match self {
            LinuxDesk::X11(desk) => desk.shot(),
            LinuxDesk::Portal(desk) => desk.shot(),
        }
    }

    fn density(&self) -> f32 {
        match self {
            LinuxDesk::X11(desk) => desk.density(),
            LinuxDesk::Portal(desk) => desk.density(),
        }
    }

    fn title(&self) -> String {
        match self {
            LinuxDesk::X11(desk) => desk.title(),
            LinuxDesk::Portal(desk) => desk.title(),
        }
    }

    /// A minimized window keeps the preview it had, since a shot would bring it back. A cast
    /// keeps sending frames whatever the window does.
    fn is_hidden(&self) -> bool {
        matches!(self, LinuxDesk::X11(desk) if desk.is_hidden())
    }
}

impl knightsight_desk::Desk for LinuxDesk {
    fn look(&mut self) -> Result<Look, Refusal> {
        match self {
            LinuxDesk::X11(desk) => desk.look(),
            LinuxDesk::Portal(desk) => desk.look(),
        }
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        match self {
            LinuxDesk::X11(desk) => desk.act(action),
            LinuxDesk::Portal(desk) => desk.act(action),
        }
    }
}

impl Platform {
    pub fn new(overlay: Overlay) -> Self {
        Platform { overlay, share: Arc::default(), desk: OwnDesk::default() }
    }

    pub fn webview_ready() -> bool {
        true
    }

    /// Whether the desktop puts a title bar on windows itself, as KWin does on Wayland. GNOME
    /// leaves the bar to the window.
    pub fn draws_title_bar() -> bool {
        let Some(display) = gdk::Display::default().filter(|display| display.backend().is_wayland()) else { return false };
        // SAFETY: a display on the Wayland backend is a GdkWaylandDisplay.
        unsafe { gdk_wayland_display_prefers_ssd(display.as_ptr().cast()) != 0 }
    }

    pub fn lang() -> Lang {
        ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(|name| env::var(name).ok().filter(|tag| !tag.is_empty())).map_or(Lang::En, |tag| Lang::of(&tag))
    }

    /// Where 1.x kept its notes, rounds and settings, so they carry over.
    pub fn folder() -> Option<PathBuf> {
        let config = env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()).map(PathBuf::from).or_else(|| env::home_dir().map(|home| home.join(".config")))?;
        Some(config.join("knightsight"))
    }

    /// What 1.x kept for the person in its pinboard.json. It had no bar colour to choose.
    pub fn legacy() -> Legacy {
        let saved: HashMap<String, Value> = Self::folder().and_then(|folder| fs::read_to_string(folder.join("pinboard.json")).ok()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let text = |name: &str| match saved.get(name)? {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        };
        Legacy { bar_colour: None, pen_width: text("PenWidth"), author: text("author") }
    }

    /// The web view names the accent to the page itself, as `AccentColor`.
    pub fn system_accent() -> Option<String> {
        None
    }

    /// X11 has no way to keep a window out of pictures of the screen. A region's pictures are
    /// taken with the overlay stepped aside instead.
    pub fn keep_out_of_pictures(_window: &WebviewWindow) {}

    fn slot(&self) -> MutexGuard<'_, Option<Shared<LinuxDesk>>> {
        self.share.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A window's title and place, `None` once it has closed.
    pub fn window(handle: isize) -> Option<(String, Rect)> {
        if knightsight_wayland::is_session() {
            return knightsight_wayland::window(handle);
        }
        let desk = X11Desk::window(handle, ());
        (!desk.is_gone()).then(|| (desk.title(), desk.area()))
    }

    pub fn area(share: Share) -> Rect {
        match share {
            Share::Window(handle) => Self::window(handle).map(|(_, area)| area).unwrap_or_default(),
            Share::Region(area) => area,
        }
    }

    /// How many of the share's pixels make one unit of its notes, which is one for a region.
    pub fn density(share: Share) -> f32 {
        match share {
            Share::Window(_) => LinuxDesk::of(share, ()).map_or(1.0, |desk| desk.density()),
            Share::Region(_) => 1.0,
        }
    }

    /// The share as it looks, with the overlay stepping aside for a region so the notes go out
    /// without the pinboard on them.
    pub fn picture(&self, share: Share, title: &str) -> Option<Picture> {
        let desk = LinuxDesk::of(share, self.overlay.clone())?;
        let shot = desk.shot().ok()?;
        let shot = picture::from_rgb(shot.width, shot.height, shot.pixels)?;
        Some(Picture { shot: Arc::new(shot), density: desk.density(), title: if let Share::Window(_) = share { desk.title() } else { title.to_owned() } })
    }

    /// A window as it looks when a note is begun on it. A region has none, as the pinboard
    /// lies over it.
    pub fn note_shot(share: Share) -> Option<Shot> {
        let Share::Window(_) = share else { return None };
        let shot = LinuxDesk::of(share, ())?.shot().ok()?;
        picture::from_rgb(shot.width, shot.height, shot.pixels).map(Arc::new)
    }

    /// The share for the panel's preview as a data URL that fits into a box of this size.
    pub fn preview(share: Share, width: u32, height: u32) -> Option<String> {
        let desk = LinuxDesk::of(share, ())?;
        if desk.is_hidden() {
            return None;
        }
        let shot = desk.shot().ok()?;
        picture::from_rgb(shot.width, shot.height, shot.pixels).map(|shot| picture::preview(&shot, width, height))
    }

    pub fn start(&self, share: Share) {
        let Some(mut desk) = LinuxDesk::of(share, self.overlay.clone()) else { return };
        if let LinuxDesk::X11(desk) = &mut desk {
            desk.keep_drawing();
        }
        *self.slot() = Some(Shared::new(desk));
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

    /// Nothing here waits for a permission the person grants.
    pub fn missing() -> Option<Missing> {
        None
    }

    /// The own desk before it is first opened. A Flatpak cannot reach the X server it needs.
    pub fn desk_state(&self) -> Desk {
        if env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists() {
            return Desk::Unsupported;
        }
        knightsight_tisch::Desk::missing().map_or(Desk::Closed, |program| Desk::Missing { program })
    }

    pub fn set_up_desk(&self, _owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        Err(DeskTrouble::Other)
    }

    pub fn remove_desk(&self, _owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        Err(DeskTrouble::Other)
    }

    pub fn open_desk(&self, owner: &WebviewWindow) -> Option<Receiver<DeskEvent>> {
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

    /// Holds the abstract socket for as long as the process runs. When another panel holds
    /// it, this start knocks there and ends, and that panel comes forward. On X11 it is also
    /// raised from here, as a window manager may not let a program raise itself. GTK gives the
    /// panel a window class of its own, so the title alone finds it.
    pub fn first_instance() -> bool {
        let name = SocketAddr::from_abstract_name(INSTANCE).expect("the name fits an abstract socket");
        if let Ok(listener) = UnixListener::bind_addr(&name) {
            let _ = HELD.set(listener);
            return true;
        }
        let _ = UnixStream::connect_addr(&name);
        if !knightsight_wayland::is_session()
            && let Some(panel) = x11::find_window(|title, _| instance::is_panel(title, instance::PANEL_CLASS))
        {
            x11::raise(panel);
        }
        false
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

    /// Shows a window of the panel and gives it the keyboard. GTK would ask for the focus with the
    /// time of the last click in the panel, and the X server turns that down once the pinboard
    /// has taken the focus later.
    pub fn show(window: &WebviewWindow) {
        let shown = window.clone();
        let _ = window.run_on_main_thread(move || {
            let Ok(gtk) = shown.gtk_window() else { return };
            gtk.show_all();
            match gtk.window().and_then(|w| w.downcast::<X11Window>().ok()) {
                Some(x) => gtk.present_with_time(gdkx11::x11_get_server_time(&x)),
                None => gtk.present(),
            }
        });
    }

    pub fn raise(handle: isize) {
        x11::raise(handle);
    }

    pub fn open_url(url: &str) {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

/// The thread that holds the global shortcuts and hears them pressed: as key grabs on the root
/// window, or in a Wayland session through the desktop.
pub struct Hotkeys {
    hold: Sender<bool>,
}

impl Hotkeys {
    pub fn start(pressed: impl Fn(Hotkey) + Send + Sync + 'static) -> Hotkeys {
        let (hold, held) = mpsc::channel();
        thread::spawn(move || {
            if knightsight_wayland::is_session() {
                ask_desktop(&held, Arc::new(pressed));
            } else if let Ok((conn, screen)) = x11rb::connect(None) {
                let root = conn.setup().roots[screen].root;
                Grabs { conn, root, released: HashMap::new() }.listen(&held, pressed);
            }
        });
        Hotkeys { hold }
    }

    pub fn hold_pinboard(&self, hold: bool) {
        let _ = self.hold.send(hold);
    }
}

// Both shortcuts are asked for only while sharing. Other programs use Ctrl+Shift+A too, and the
// portal frees a shortcut only with its session.
fn ask_desktop(held: &Receiver<bool>, pressed: Arc<dyn Fn(Hotkey) + Send + Sync>) {
    let lang = Platform::lang();
    let wanted: Vec<_> = [Hotkey::StopShare, Hotkey::Pinboard].into_iter().map(|key| (key.portal_id(), lang.shortcut(key), key.trigger())).collect();
    let mut bound = None;
    for hold in held {
        // The session before ends first, so the desktop frees its keys.
        drop(bound.take());
        if hold {
            let pressed = Arc::clone(&pressed);
            bound = Shortcuts::bind(&wanted, move |id| {
                if let Some(key) = Hotkey::of_portal(id) {
                    pressed(key);
                }
            })
            .ok();
        }
    }
}

// Caps Lock and Num Lock count as modifiers too, so each of their states needs a grab of its own.
fn locks() -> [ModMask; 4] {
    [ModMask::default(), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2]
}

struct Grabs {
    conn: RustConnection,
    root: u32,
    /// When each key was last let go, as a held key repeats with a release and a press at once.
    released: HashMap<Keycode, u32>,
}

impl Grabs {
    fn listen(mut self, held: &Receiver<bool>, pressed: impl Fn(Hotkey)) {
        let mut grabbed = HashMap::new();
        if let Some(code) = self.grab(Hotkey::StopShare) {
            grabbed.insert(code, Hotkey::StopShare);
        }
        loop {
            match held.try_recv() {
                Ok(true) => {
                    if let Some(code) = self.grab(Hotkey::Pinboard) {
                        grabbed.insert(code, Hotkey::Pinboard);
                    }
                }
                Ok(false) => {
                    grabbed.retain(|&code, key| {
                        let keep = *key != Hotkey::Pinboard;
                        if !keep {
                            self.ungrab(code, Hotkey::Pinboard);
                        }
                        keep
                    });
                }
                Err(mpsc::TryRecvError::Disconnected) => return,
                Err(mpsc::TryRecvError::Empty) => {}
            }
            while let Ok(Some(event)) = self.conn.poll_for_event() {
                match event {
                    Event::KeyRelease(key) => {
                        self.released.insert(key.detail, key.time);
                    }
                    Event::KeyPress(key) if key.time.wrapping_sub(self.released.get(&key.detail).copied().unwrap_or(0)) > 1 => {
                        if let Some(&hotkey) = grabbed.get(&key.detail) {
                            pressed(hotkey);
                        }
                    }
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(30));
        }
    }

    // Another program that holds the keys already keeps them, and the shortcut is missing, as
    // on Windows.
    fn grab(&self, hotkey: Hotkey) -> Option<Keycode> {
        let code = self.keycode(hotkey)?;
        for lock in locks() {
            let modifiers = modifiers(hotkey) | lock;
            let grabbed = self.conn.grab_key(true, self.root, modifiers, code, GrabMode::ASYNC, GrabMode::ASYNC).ok()?;
            grabbed.check().ok()?;
        }
        Some(code)
    }

    fn ungrab(&self, code: Keycode, hotkey: Hotkey) {
        for lock in locks() {
            let _ = self.conn.ungrab_key(code, self.root, modifiers(hotkey) | lock);
        }
        let _ = self.conn.flush();
    }

    // The letter's keysym is its lower case.
    fn keycode(&self, hotkey: Hotkey) -> Option<Keycode> {
        let setup = self.conn.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let map = self.conn.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
        let wanted = hotkey.key() | 0x20;
        let per = usize::from(map.keysyms_per_keycode.max(1));
        map.keysyms.chunks(per).position(|levels| levels.first() == Some(&wanted)).map(|i| first + i as u8)
    }
}

fn modifiers(hotkey: Hotkey) -> ModMask {
    let wanted = hotkey.modifiers();
    [(MOD_CONTROL, ModMask::CONTROL), (MOD_ALT, ModMask::M1), (MOD_SHIFT, ModMask::SHIFT)]
        .into_iter()
        .filter(|(flag, _)| wanted & flag != 0)
        .fold(ModMask::default(), |mask, (_, modifier)| mask | modifier)
}
