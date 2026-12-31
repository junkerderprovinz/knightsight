//! The desk's window manager. A program's window fills the whole desk without a frame, a dialog
//! keeps its size in the middle, and nothing is ever minimized, since no taskbar would bring it
//! back.

use x11rb::connection::Connection;
use x11rb::errors::{ConnectError, ReplyOrIdError};
use x11rb::properties::{WmHints, WmSizeHints};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Allow, Atom, AtomEnum, ButtonIndex, ChangeWindowAttributesAux, ClientMessageEvent, ConfigWindow, ConfigureNotifyEvent, ConfigureRequestEvent, ConfigureWindowAux,
    ConnectionExt as _, CreateWindowAux, EventMask, GrabMode, InputFocus, KeyPressEvent, Keycode, ModMask, PropMode, StackMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE};

const TAB: u32 = 0xFF09;
const F4: u32 = 0xFFC1;
const WITHDRAWN: u32 = 0;
const NORMAL: u32 = 1;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        UTF8_STRING,
        WM_DELETE_WINDOW,
        WM_PROTOCOLS,
        WM_STATE,
        WM_TAKE_FOCUS,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CLOSE_WINDOW,
        _NET_FRAME_EXTENTS,
        _NET_SUPPORTED,
        _NET_SUPPORTING_WM_CHECK,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_MODAL,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DIALOG,
        _NET_WM_WINDOW_TYPE_SPLASH,
        _NET_WM_WINDOW_TYPE_UTILITY,
    }
}

type Done = Result<(), ReplyOrIdError>;

struct Client {
    id: Window,
    /// The managed window a dialog belongs to.
    owner: Option<Window>,
    modal: bool,
    fullscreen: bool,
    /// The size a dialog asks for, `None` for a window that fills the desk.
    size: Option<(u16, u16)>,
}

pub struct Manager {
    conn: RustConnection,
    root: Window,
    width: u16,
    height: u16,
    atoms: Atoms,
    /// In the order they came.
    clients: Vec<Client>,
    /// The same windows, topmost last.
    stack: Vec<Window>,
    active: Window,
    tab: Keycode,
}

impl Manager {
    pub fn start() -> Result<Manager, Box<dyn std::error::Error>> {
        let (conn, screen) = x11rb::connect(None).map_err(|err: ConnectError| err.to_string())?;
        let screen = &conn.setup().roots[screen];
        let (root, width, height) = (screen.root, screen.width_in_pixels, screen.height_in_pixels);
        let events = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        conn.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(events))?.check()?;
        let atoms = Atoms::new(&conn)?.reply()?;
        let tab = keycode(&conn, TAB)?;
        let f4 = keycode(&conn, F4)?;
        // Caps Lock and Num Lock count as modifiers too.
        for lock in [ModMask::default(), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            for key in [tab, f4] {
                conn.grab_key(true, root, ModMask::M1 | lock, key, GrabMode::ASYNC, GrabMode::ASYNC)?;
            }
        }
        let manager = Manager { conn, root, width, height, atoms, clients: Vec::new(), stack: Vec::new(), active: NONE, tab };
        manager.introduce()?;
        Ok(manager)
    }

    // Toolkits use what a window manager can do only once it says so on the root window.
    fn introduce(&self) -> Done {
        let a = &self.atoms;
        let check = self.conn.generate_id()?;
        self.conn.create_window(COPY_DEPTH_FROM_PARENT, check, self.root, -1, -1, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::new())?;
        self.conn.change_property8(PropMode::REPLACE, check, a._NET_WM_NAME, a.UTF8_STRING, b"KnightSight")?;
        for window in [check, self.root] {
            self.conn.change_property32(PropMode::REPLACE, window, a._NET_SUPPORTING_WM_CHECK, AtomEnum::WINDOW, &[check])?;
        }
        let supported = [
            a._NET_ACTIVE_WINDOW,
            a._NET_CLIENT_LIST,
            a._NET_CLIENT_LIST_STACKING,
            a._NET_CLOSE_WINDOW,
            a._NET_FRAME_EXTENTS,
            a._NET_SUPPORTING_WM_CHECK,
            a._NET_WM_STATE,
            a._NET_WM_STATE_FULLSCREEN,
            a._NET_WM_STATE_MAXIMIZED_HORZ,
            a._NET_WM_STATE_MAXIMIZED_VERT,
            a._NET_WM_STATE_MODAL,
            a._NET_WM_WINDOW_TYPE,
        ];
        self.conn.change_property32(PropMode::REPLACE, self.root, a._NET_SUPPORTED, AtomEnum::ATOM, &supported)?;
        self.publish()?;
        self.conn.sync()?;
        Ok(())
    }

    /// Manages the windows until the server ends.
    pub fn run(mut self) {
        while self.conn.flush().is_ok()
            && let Ok(event) = self.conn.wait_for_event()
        {
            // A window may close while it is being handled, which is no reason to stop.
            let _ = self.handle(event);
        }
    }

    fn handle(&mut self, event: Event) -> Done {
        match event {
            Event::MapRequest(asked) => self.manage(asked.window),
            Event::ConfigureRequest(asked) => self.configure(&asked),
            Event::UnmapNotify(gone) => self.unmanage(gone.window),
            Event::DestroyNotify(gone) => self.unmanage(gone.window),
            Event::ButtonPress(press) => {
                self.activate(press.event)?;
                self.conn.allow_events(Allow::REPLAY_POINTER, press.time)?;
                Ok(())
            }
            Event::KeyPress(key) => self.shortcut(&key),
            Event::ClientMessage(message) => self.asked(&message),
            _ => Ok(()),
        }
    }

    fn client(&mut self, id: Window) -> Option<&mut Client> {
        self.clients.iter_mut().find(|client| client.id == id)
    }

    fn manage(&mut self, id: Window) -> Done {
        if self.client(id).is_none() {
            let client = self.meet(id)?;
            self.conn.grab_button(false, id, EventMask::BUTTON_PRESS, GrabMode::SYNC, GrabMode::ASYNC, NONE, NONE, ButtonIndex::ANY, ModMask::ANY)?;
            self.conn.change_property32(PropMode::REPLACE, id, self.atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL, &[0; 4])?;
            self.say_state(&client)?;
            self.place(&client)?;
            self.clients.push(client);
        }
        self.conn.map_window(id)?;
        self.conn.change_property32(PropMode::REPLACE, id, self.atoms.WM_STATE, self.atoms.WM_STATE, &[NORMAL, NONE])?;
        self.activate(id)
    }

    fn meet(&mut self, id: Window) -> Result<Client, ReplyOrIdError> {
        let a = self.atoms;
        let kinds = self.numbers(id, a._NET_WM_WINDOW_TYPE)?;
        let states = self.numbers(id, a._NET_WM_STATE)?;
        let owner = self.numbers(id, AtomEnum::WM_TRANSIENT_FOR.into())?.first().copied();
        let hints = WmSizeHints::get_normal_hints(&self.conn, id)?.reply()?;
        let fixed = hints.is_some_and(|hints| hints.max_size.is_some() && hints.max_size == hints.min_size);
        let dialog = [a._NET_WM_WINDOW_TYPE_DIALOG, a._NET_WM_WINDOW_TYPE_SPLASH, a._NET_WM_WINDOW_TYPE_UTILITY].iter().any(|kind| kinds.contains(kind));
        let size = if fixed || dialog || owner.is_some() {
            let now = self.conn.get_geometry(id)?.reply()?;
            Some((now.width, now.height))
        } else {
            None
        };
        Ok(Client {
            id,
            owner: owner.filter(|&owner| self.client(owner).is_some()),
            modal: states.contains(&a._NET_WM_STATE_MODAL),
            fullscreen: states.contains(&a._NET_WM_STATE_FULLSCREEN),
            size,
        })
    }

    fn unmanage(&mut self, id: Window) -> Done {
        if self.client(id).is_none() {
            return Ok(());
        }
        self.clients.retain(|client| client.id != id);
        self.stack.retain(|&other| other != id);
        for client in &mut self.clients {
            client.owner = client.owner.filter(|&owner| owner != id);
        }
        self.conn.change_property32(PropMode::REPLACE, id, self.atoms.WM_STATE, self.atoms.WM_STATE, &[WITHDRAWN, NONE])?;
        if self.active != id {
            return self.publish();
        }
        match self.stack.last() {
            Some(&next) => self.activate(next),
            None => {
                self.active = NONE;
                self.conn.set_input_focus(InputFocus::POINTER_ROOT, InputFocus::POINTER_ROOT, CURRENT_TIME)?;
                self.publish()
            }
        }
    }

    /// Puts a window where it belongs and tells it so, as it waits for an answer even when
    /// nothing changes.
    fn place(&self, client: &Client) -> Done {
        let (width, height) = match client.size {
            Some((width, height)) if !client.fullscreen => (width.min(self.width), height.min(self.height)),
            _ => (self.width, self.height),
        };
        let (x, y) = ((self.width - width) / 2, (self.height - height) / 2);
        let to = ConfigureWindowAux::new().x(i32::from(x)).y(i32::from(y)).width(u32::from(width)).height(u32::from(height)).border_width(0);
        self.conn.configure_window(client.id, &to)?;
        let told = ConfigureNotifyEvent {
            response_type: x11rb::protocol::xproto::CONFIGURE_NOTIFY_EVENT,
            sequence: 0,
            event: client.id,
            window: client.id,
            above_sibling: NONE,
            x: x as i16,
            y: y as i16,
            width,
            height,
            border_width: 0,
            override_redirect: false,
        };
        self.conn.send_event(false, client.id, EventMask::STRUCTURE_NOTIFY, told)?;
        Ok(())
    }

    fn configure(&mut self, asked: &ConfigureRequestEvent) -> Done {
        let Some(client) = self.client(asked.window) else {
            self.conn.configure_window(asked.window, &ConfigureWindowAux::from_configure_request(asked))?;
            return Ok(());
        };
        if let Some((width, height)) = &mut client.size {
            if asked.value_mask.contains(ConfigWindow::WIDTH) {
                *width = asked.width;
            }
            if asked.value_mask.contains(ConfigWindow::HEIGHT) {
                *height = asked.height;
            }
        }
        self.place_again(asked.window)
    }

    fn place_again(&self, id: Window) -> Done {
        self.clients.iter().find(|client| client.id == id).map_or(Ok(()), |client| self.place(client))
    }

    fn say_state(&self, client: &Client) -> Done {
        let a = &self.atoms;
        let mut states = Vec::new();
        // A maximized window leaves out the shadow and round corners it would draw itself.
        if client.size.is_none() {
            states.extend([a._NET_WM_STATE_MAXIMIZED_HORZ, a._NET_WM_STATE_MAXIMIZED_VERT]);
        }
        if client.fullscreen {
            states.push(a._NET_WM_STATE_FULLSCREEN);
        }
        if client.modal {
            states.push(a._NET_WM_STATE_MODAL);
        }
        self.conn.change_property32(PropMode::REPLACE, client.id, a._NET_WM_STATE, AtomEnum::ATOM, &states)?;
        Ok(())
    }

    /// Brings a window to the front with its dialogs above it. A modal dialog takes the keys, as
    /// its owner would not react to them.
    fn activate(&mut self, id: Window) -> Done {
        if self.client(id).is_none() {
            return Ok(());
        }
        self.raise(id)?;
        let modal = self.stack.iter().rev().copied().find(|&top| self.clients.iter().any(|client| client.id == top && client.modal && client.owner == Some(id)));
        self.active = modal.unwrap_or(id);
        self.focus(self.active)?;
        self.publish()
    }

    fn raise(&mut self, id: Window) -> Done {
        self.stack.retain(|&other| other != id);
        self.stack.push(id);
        self.conn.configure_window(id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        let dialogs: Vec<Window> = self.stack.iter().copied().filter(|&other| self.clients.iter().any(|client| client.id == other && client.owner == Some(id))).collect();
        dialogs.into_iter().try_for_each(|dialog| self.raise(dialog))
    }

    fn focus(&self, id: Window) -> Done {
        let takes = WmHints::get(&self.conn, id)?.reply()?.and_then(|hints| hints.input).unwrap_or(true);
        if takes {
            self.conn.set_input_focus(InputFocus::POINTER_ROOT, id, CURRENT_TIME)?;
        }
        if self.numbers(id, self.atoms.WM_PROTOCOLS)?.contains(&self.atoms.WM_TAKE_FOCUS) {
            self.tell(id, self.atoms.WM_TAKE_FOCUS)?;
        }
        Ok(())
    }

    fn tell(&self, id: Window, what: Atom) -> Done {
        let message = ClientMessageEvent::new(32, id, self.atoms.WM_PROTOCOLS, [what, CURRENT_TIME, 0, 0, 0]);
        self.conn.send_event(false, id, EventMask::NO_EVENT, message)?;
        Ok(())
    }

    fn close(&self, id: Window) -> Done {
        if self.numbers(id, self.atoms.WM_PROTOCOLS)?.contains(&self.atoms.WM_DELETE_WINDOW) {
            return self.tell(id, self.atoms.WM_DELETE_WINDOW);
        }
        self.conn.kill_client(id)?;
        Ok(())
    }

    fn shortcut(&mut self, key: &KeyPressEvent) -> Done {
        if key.detail != self.tab {
            return if self.active == NONE { Ok(()) } else { self.close(self.active) };
        }
        self.stack.first().copied().map_or(Ok(()), |last| self.activate(last))
    }

    fn asked(&mut self, message: &ClientMessageEvent) -> Done {
        let a = self.atoms;
        let id = message.window;
        if message.type_ == a._NET_ACTIVE_WINDOW {
            return self.activate(id);
        }
        if message.type_ == a._NET_CLOSE_WINDOW {
            return self.close(id);
        }
        let [action, first, second, ..] = message.data.as_data32();
        if message.type_ != a._NET_WM_STATE || ![first, second].contains(&a._NET_WM_STATE_FULLSCREEN) {
            return Ok(());
        }
        let Some(client) = self.client(id) else { return Ok(()) };
        client.fullscreen = match action {
            0 => false,
            1 => true,
            _ => !client.fullscreen,
        };
        if let Some(client) = self.clients.iter().find(|client| client.id == id) {
            self.say_state(client)?;
        }
        self.place_again(id)
    }

    fn publish(&self) -> Done {
        let a = &self.atoms;
        let clients: Vec<Window> = self.clients.iter().map(|client| client.id).collect();
        for (list, windows) in [(a._NET_CLIENT_LIST, &clients), (a._NET_CLIENT_LIST_STACKING, &self.stack), (a._NET_ACTIVE_WINDOW, &vec![self.active])] {
            self.conn.change_property32(PropMode::REPLACE, self.root, list, AtomEnum::WINDOW, windows)?;
        }
        Ok(())
    }

    fn numbers(&self, id: Window, property: Atom) -> Result<Vec<u32>, ReplyOrIdError> {
        let reply = self.conn.get_property(false, id, property, AtomEnum::ANY, 0, 1024)?.reply()?;
        Ok(reply.value32().map(Iterator::collect).unwrap_or_default())
    }
}

fn keycode(conn: &RustConnection, keysym: u32) -> Result<Keycode, Box<dyn std::error::Error>> {
    let setup = conn.setup();
    let first = setup.min_keycode;
    let map = conn.get_keyboard_mapping(first, setup.max_keycode - first + 1)?.reply()?;
    let at = map.keysyms.chunks(usize::from(map.keysyms_per_keycode.max(1))).position(|levels| levels.contains(&keysym));
    Ok(first + at.ok_or("the keyboard lacks a key")? as u8)
}
