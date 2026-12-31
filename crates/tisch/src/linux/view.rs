//! The person's way onto the desk: its picture as it changes, and their mouse and keyboard.

use std::io;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, poll};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::errors::ReplyError;
use x11rb::protocol::damage::{self, ConnectionExt as _, Damage, ReportLevel};
use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, ImageFormat, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT, Window};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::{DefaultStream, RustConnection};
use x11rb::{CURRENT_TIME, NONE};

use super::{COOKIE, Key};
use crate::setup::Size;

pub struct View {
    conn: RustConnection,
    root: Window,
    size: Size,
    damage: Damage,
    changed: bool,
    over: bool,
}

/// Connects to the desk's display with its key, which no key file of the person's knows.
pub fn connect(display: &str, key: &Key) -> io::Result<RustConnection> {
    let parsed = x11rb_protocol::parse_display::parse_display(Some(display)).map_err(io::Error::other)?;
    let mut failed = io::ErrorKind::NotFound.into();
    for address in parsed.connect_instruction() {
        match DefaultStream::connect(&address) {
            Ok((stream, _)) => return RustConnection::connect_to_stream_with_auth_info(stream, 0, COOKIE.to_vec(), key.to_vec()).map_err(io::Error::other),
            Err(err) => failed = err,
        }
    }
    Err(failed)
}

/// Gives the desk the layout of the person's keyboard, so the keys do what is printed on them.
pub fn take_over_keyboard(desk: &impl Connection) -> Result<(), ReplyError> {
    let Ok((persons, _)) = x11rb::connect(None) else { return Ok(()) };
    let (first, last) = (persons.setup().min_keycode, persons.setup().max_keycode);
    if (first, last) != (desk.setup().min_keycode, desk.setup().max_keycode) {
        return Ok(());
    }
    let count = last - first + 1;
    let layout = persons.get_keyboard_mapping(first, count)?.reply()?;
    let modifiers = persons.get_modifier_mapping()?.reply()?;
    desk.change_keyboard_mapping(count, first, layout.keysyms_per_keycode, &layout.keysyms)?.check()?;
    desk.set_modifier_mapping(&modifiers.keycodes)?.reply()?;
    Ok(())
}

impl View {
    pub(super) fn new(conn: RustConnection) -> Result<View, ReplyError> {
        let root = conn.setup().roots[0].root;
        let at = conn.get_geometry(root)?.reply()?;
        conn.extension_information(damage::X11_EXTENSION_NAME)?;
        conn.damage_query_version(1, 1)?.reply()?;
        let damage = conn.generate_id().map_err(|_| ReplyError::ConnectionError(x11rb::errors::ConnectionError::UnknownError))?;
        conn.damage_create(damage, root, ReportLevel::NON_EMPTY)?.check()?;
        Ok(View { conn, root, size: Size { width: at.width.into(), height: at.height.into() }, damage, changed: true, over: false })
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// Whether the desk has ended.
    pub fn is_over(&self) -> bool {
        self.over
    }

    /// The desk's picture once it has changed, or `None` where nothing changes within `wait`:
    /// four bytes a pixel, blue first and the fourth unused.
    pub fn frame(&mut self, wait: Duration) -> Option<Vec<u8>> {
        let until = Instant::now() + wait;
        while !self.over {
            match self.next() {
                Ok(Some(frame)) => return Some(frame),
                Ok(None) if Instant::now() < until => self.wait(until - Instant::now()),
                Ok(None) => break,
                Err(_) => self.over = true,
            }
        }
        None
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, ReplyError> {
        while self.conn.poll_for_event()?.is_some() {
            self.changed = true;
        }
        if !self.changed {
            return Ok(None);
        }
        // Cleared before the picture, so a change during it counts for the next one.
        self.conn.damage_subtract(self.damage, NONE, NONE)?;
        let picture = self.conn.get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, self.size.width as u16, self.size.height as u16, !0)?.reply()?;
        self.changed = false;
        Ok(Some(picture.data))
    }

    fn wait(&self, time: Duration) {
        let mut line = [PollFd::from_borrowed_fd(self.conn.stream().as_fd(), PollFlags::IN)];
        let _ = poll(&mut line, Some(&time.try_into().unwrap_or_default()));
    }

    /// Moves the desk's pointer.
    pub fn point(&self, x: i32, y: i32) {
        self.fake(MOTION_NOTIFY_EVENT, 0, x as i16, y as i16);
    }

    /// Presses a mouse button or lets it go, by its number on an X server.
    pub fn button(&self, button: u8, down: bool) {
        self.fake(if down { BUTTON_PRESS_EVENT } else { BUTTON_RELEASE_EVENT }, button, 0, 0);
    }

    /// Presses a key or lets it go, by its keycode on an X server.
    pub fn key(&self, code: u8, down: bool) {
        self.fake(if down { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT }, code, 0, 0);
    }

    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) {
        let _ = self.conn.xtest_fake_input(kind, detail, CURRENT_TIME, self.root, x, y, 0);
        let _ = self.conn.flush();
    }
}
