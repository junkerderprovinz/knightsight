//! The one connection to the X server and what it says about windows. x11rb's connection may
//! be used from every thread at once, so the whole process shares it.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, InputFocus, MapState, StackMode, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::{CURRENT_TIME, NONE};

use crate::Refusal;
use crate::geometry::Rect;

const ICONIC_STATE: u32 = 3;
const SKIPPED_TYPES: [&str; 2] = ["_NET_WM_WINDOW_TYPE_DESKTOP", "_NET_WM_WINDOW_TYPE_DOCK"];
const POPUP_TYPES: [&str; 4] = ["_NET_WM_WINDOW_TYPE_DROPDOWN_MENU", "_NET_WM_WINDOW_TYPE_POPUP_MENU", "_NET_WM_WINDOW_TYPE_TOOLTIP", "_NET_WM_WINDOW_TYPE_COMBO"];

pub(crate) const UNTITLED: &str = "(untitled)";

pub(crate) struct X {
    pub conn: RustConnection,
    pub root: Window,
    atoms: Mutex<HashMap<&'static str, Atom>>,
    own_process: OnceLock<Option<u32>>,
}

/// The process's connection, opened on first use.
pub(crate) fn x() -> Result<&'static X, Refusal> {
    static SHARED: OnceLock<Option<X>> = OnceLock::new();
    SHARED
        .get_or_init(|| {
            let (conn, screen) = x11rb::connect(None).ok()?;
            let root = conn.setup().roots[screen].root;
            Some(X { conn, root, atoms: Mutex::default(), own_process: OnceLock::new() })
        })
        .as_ref()
        .ok_or_else(|| Refusal::new("KnightSight finds no X display to work in."))
}

impl X {
    pub fn atom(&self, name: &'static str) -> Atom {
        let mut atoms = self.atoms.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(&atom) = atoms.get(name) {
            return atom;
        }
        let Some(atom) = self.conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map(|r| r.atom) else { return NONE };
        atoms.insert(name, atom);
        atom
    }

    fn property(&self, w: Window, name: &'static str) -> Option<x11rb::protocol::xproto::GetPropertyReply> {
        let reply = self.conn.get_property(false, w, self.atom(name), AtomEnum::ANY, 0, 1 << 16).ok()?.reply().ok()?;
        (reply.type_ != NONE).then_some(reply)
    }

    pub fn numbers(&self, w: Window, name: &'static str) -> Option<Vec<u32>> {
        self.property(w, name)?.value32().map(Iterator::collect)
    }

    pub fn number(&self, w: Window, name: &'static str) -> Option<u32> {
        self.numbers(w, name)?.first().copied()
    }

    fn text(&self, w: Window, name: &'static str) -> Option<String> {
        let reply = self.property(w, name)?;
        let utf8 = reply.type_ == self.atom("UTF8_STRING");
        let value = reply.value;
        Some(if utf8 { String::from_utf8_lossy(&value).into_owned() } else { value.iter().map(|&b| char::from(b)).collect() })
    }

    /// The parent of w and its children, bottom of the stack first.
    pub fn tree(&self, w: Window) -> (Window, Vec<Window>) {
        match self.conn.query_tree(w).ok().and_then(|c| c.reply().ok()) {
            Some(tree) => (tree.parent, tree.children),
            None => (NONE, Vec::new()),
        }
    }

    pub fn exists(&self, w: Window) -> bool {
        self.conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok()).is_some()
    }

    /// The application window inside a window manager's frame, which carries WM_STATE.
    pub fn client(&self, top: Window) -> Window {
        let mut queue = vec![top];
        while !queue.is_empty() {
            let w = queue.remove(0);
            if self.property(w, "WM_STATE").is_some() {
                return w;
            }
            queue.extend(self.tree(w).1);
        }
        top
    }

    /// The child of the root that holds w, which is what the stacking order knows about.
    pub fn top(&self, mut w: Window) -> Window {
        loop {
            let parent = self.tree(w).0;
            if parent == NONE || parent == self.root {
                return w;
            }
            w = parent;
        }
    }

    /// The application window showing at a point of the screen.
    pub fn at(&self, x: i32, y: i32) -> Option<Window> {
        let reply = self.conn.translate_coordinates(self.root, self.root, x as i16, y as i16).ok()?.reply().ok()?;
        (reply.child != NONE).then(|| self.client(reply.child))
    }

    pub fn origin(&self, w: Window, of: Window) -> Option<(i32, i32)> {
        let reply = self.conn.translate_coordinates(w, of, 0, 0).ok()?.reply().ok()?;
        Some((reply.dst_x.into(), reply.dst_y.into()))
    }

    pub fn bounds(&self, w: Window) -> Option<Rect> {
        let size = self.conn.get_geometry(w).ok()?.reply().ok()?;
        let (x, y) = self.origin(w, self.root)?;
        Some(Rect::new(x, y, size.width.into(), size.height.into()))
    }

    pub fn pid(&self, w: Window) -> Option<u32> {
        self.number(w, "_NET_WM_PID")
    }

    /// The process behind w as the server sees it on the socket the client came in on. A
    /// sandbox numbers its processes from 1, so what a client writes into _NET_WM_PID there
    /// names a process only inside that sandbox.
    fn process(&self, w: Window) -> Option<u32> {
        let spec = ClientIdSpec { client: w, mask: ClientIdMask::LOCAL_CLIENT_PID };
        let reply = self.conn.res_query_client_ids(&[spec]).ok().and_then(|c| c.reply().ok());
        let found = reply.and_then(|r| r.ids.into_iter().find(|id| id.spec.mask.contains(ClientIdMask::LOCAL_CLIENT_PID)));
        found.and_then(|id| id.value.first().copied()).or_else(|| self.pid(w))
    }

    /// Whether w belongs to this process. Another program in a sandbox of its own may write
    /// the same small pid, so the server's view of the process has to agree as well.
    pub fn is_own(&self, w: Window) -> bool {
        let own = *self.own_process.get_or_init(|| self.process(self.conn.setup().resource_id_base));
        self.pid(w) == Some(std::process::id()) && self.process(w) == own
    }

    /// The process behind w and when it started. The server hands the id of a closed window
    /// out again, so the id alone could later name a window of another program. Inside a
    /// sandbox /proc lists only the sandbox's own processes, and the process alone has to do.
    pub fn owner(&self, w: Window) -> Option<(u32, Option<u64>)> {
        let process = self.process(w)?;
        Some((process, if sandboxed() { None } else { started(process) }))
    }

    pub fn title(&self, w: Window) -> String {
        self.text(w, "_NET_WM_NAME").or_else(|| self.text(w, "WM_NAME")).filter(|t| !t.is_empty()).unwrap_or_else(|| UNTITLED.to_owned())
    }

    /// The program's class from WM_CLASS, the second of its two strings.
    pub fn class(&self, w: Window) -> String {
        let value = self.text(w, "WM_CLASS").unwrap_or_default();
        value.split('\0').nth(1).unwrap_or_default().to_owned()
    }

    pub fn is_desktop(&self, w: Window) -> bool {
        let kinds = self.numbers(w, "_NET_WM_WINDOW_TYPE").unwrap_or_default();
        SKIPPED_TYPES.iter().any(|name| kinds.contains(&self.atom(name)))
    }

    pub fn is_viewable(&self, w: Window) -> bool {
        self.conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok()).is_some_and(|a| a.map_state == MapState::VIEWABLE && !a.override_redirect)
    }

    /// Whether w is a menu, a tooltip or another window the window manager leaves alone. It
    /// never comes to the front, and takes a click wherever it shows.
    pub fn is_popup(&self, w: Window) -> bool {
        let attributes = self.conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok());
        let kinds = self.numbers(w, "_NET_WM_WINDOW_TYPE").unwrap_or_default();
        attributes.is_some_and(|a| a.override_redirect) || POPUP_TYPES.iter().any(|name| kinds.contains(&self.atom(name)))
    }

    pub fn is_mapped(&self, w: Window) -> bool {
        self.conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok()).is_some_and(|a| a.map_state == MapState::VIEWABLE)
    }

    pub fn is_minimized(&self, w: Window) -> bool {
        let hidden = self.numbers(w, "_NET_WM_STATE").unwrap_or_default().contains(&self.atom("_NET_WM_STATE_HIDDEN"));
        hidden || self.number(w, "WM_STATE") == Some(ICONIC_STATE)
    }

    /// Menus and tooltips of w, bottom first. They are windows of their own on the root.
    pub fn popups(&self, w: Window) -> Vec<Window> {
        let process = self.process(w);
        self.tree(self.root)
            .1
            .into_iter()
            .filter(|&child| {
                let shown = self.conn.get_window_attributes(child).ok().and_then(|c| c.reply().ok());
                shown.is_some_and(|a| a.override_redirect && a.map_state == MapState::VIEWABLE)
                    && (process.is_some() && self.process(child) == process || self.number(child, "WM_TRANSIENT_FOR") == Some(w))
            })
            .collect()
    }

    /// The application windows the window manager lists, topmost first, or the root's children
    /// where no window manager keeps such a list.
    pub fn clients(&self) -> Vec<Window> {
        match self.numbers(self.root, "_NET_CLIENT_LIST_STACKING") {
            Some(mut stacking) => {
                stacking.reverse();
                stacking
            }
            None => self.tree(self.root).1.into_iter().rev().filter(|&w| self.is_viewable(w)).map(|w| self.client(w)).collect(),
        }
    }

    fn manages_focus(&self) -> bool {
        self.numbers(self.root, "_NET_SUPPORTED").unwrap_or_default().contains(&self.atom("_NET_ACTIVE_WINDOW"))
    }

    /// The window in front: the window manager's active one, else the one with the focus.
    pub fn front(&self) -> Window {
        if self.manages_focus() {
            return self.number(self.root, "_NET_ACTIVE_WINDOW").unwrap_or(NONE);
        }
        self.conn.get_input_focus().ok().and_then(|c| c.reply().ok()).map_or(NONE, |f| f.focus)
    }

    /// Asks the window manager to bring w to the front and waits until it has. Without one,
    /// w is raised and given the focus directly.
    pub fn activate(&self, w: Window) -> bool {
        if self.front() == w {
            return true;
        }
        if self.manages_focus() {
            self.send_root(w, "_NET_ACTIVE_WINDOW", [2, CURRENT_TIME, 0, 0, 0]);
        } else {
            let _ = self.conn.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
            let _ = self.conn.set_input_focus(InputFocus::PARENT, w, CURRENT_TIME);
        }
        for _ in 0..50 {
            if self.front() == w {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    pub fn send_root(&self, w: Window, message: &'static str, data: [u32; 5]) {
        let event = ClientMessageEvent::new(32, w, self.atom(message), data);
        let _ = self.conn.send_event(false, self.root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event);
        let _ = self.conn.flush();
    }

    /// How long the person has left mouse and keyboard alone, `None` where the server does not
    /// say.
    pub fn idle(&self) -> Option<Duration> {
        let info = self.conn.screensaver_query_info(self.root).ok()?.reply().ok()?;
        Some(Duration::from_millis(info.ms_since_user_input.into()))
    }

    pub fn pointer(&self) -> (i32, i32) {
        self.conn.query_pointer(self.root).ok().and_then(|c| c.reply().ok()).map_or((0, 0), |p| (p.root_x.into(), p.root_y.into()))
    }

    /// Waits until the server has handled every request sent so far.
    pub fn sync(&self) {
        let _ = self.conn.get_input_focus().map(|c| c.reply());
    }

    pub fn screens(&self) -> Vec<Rect> {
        let monitors = self.conn.randr_get_monitors(self.root, true).ok().and_then(|c| c.reply().ok());
        let found: Vec<Rect> = monitors
            .map(|m| m.monitors.iter().map(|m| Rect::new(m.x.into(), m.y.into(), m.width.into(), m.height.into())).collect())
            .unwrap_or_default();
        if !found.is_empty() {
            return found;
        }
        let screen = &self.conn.setup().roots[0];
        vec![Rect::new(0, 0, screen.width_in_pixels.into(), screen.height_in_pixels.into())]
    }

    /// The screen's DPI as Xft.dpi in the resource database sets it for every program.
    pub fn dpi(&self) -> Option<f32> {
        let resources = self.text(self.root, "RESOURCE_MANAGER")?;
        resources.lines().find_map(|line| line.strip_prefix("Xft.dpi:")).and_then(|value| value.trim().parse().ok())
    }
}

fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// When a process started, in clock ticks after boot.
pub(crate) fn started(pid: u32) -> Option<u64> {
    stat_start(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

// The command name in brackets may itself hold spaces and brackets, so the fields count from
// the last closing one.
fn stat_start(stat: &str) -> Option<u64> {
    stat[stat.rfind(')')? + 2..].split_whitespace().nth(19)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_time_counts_past_a_command_name_with_brackets_and_spaces() {
        let stat = "4242 (my (odd) prog) S 1 4242 4242 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 1 0 987654 1000 200";
        assert_eq!(stat_start(stat), Some(987654));
        assert_eq!(stat_start("4242 (short) S 1"), None);
    }

    #[test]
    fn this_process_has_a_start_time() {
        assert!(started(std::process::id()).is_some());
    }
}
