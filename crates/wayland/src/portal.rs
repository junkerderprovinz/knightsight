//! The ScreenCast, RemoteDesktop and GlobalShortcuts portals over D-Bus. A portal answers a
//! request later, through a Response signal on a path of its own, which is watched before the
//! call goes out.

use std::collections::{HashMap, HashSet};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;

use zbus::blocking::{Connection, MessageIterator};
use zbus::export::serde::Serialize;
use zbus::export::serde::de::DeserializeOwned;
use zbus::message::Type as Kind;
use zbus::zvariant::{self, DeserializeDict, DynamicType, ObjectPath, OwnedObjectPath, Type, Value};
use zbus::{MatchRule, Message};

const BUS: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SCREEN_CAST: &str = "org.freedesktop.portal.ScreenCast";
const REMOTE_DESKTOP: &str = "org.freedesktop.portal.RemoteDesktop";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const APP_ID: &str = "io.github.junkerderprovinz.knightsight";

pub const MONITOR: u32 = 1;
pub const WINDOW: u32 = 2;
const KEYBOARD: u32 = 1;
const POINTER: u32 = 2;
const CURSOR_HIDDEN: u32 = 1;
const CANCELLED: u32 = 1;

/// Why no session came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The person closed the desktop's dialog.
    Cancelled,
    /// The desktop has no such portal, or it failed.
    Refused,
}

impl From<zbus::Error> for Failure {
    fn from(_: zbus::Error) -> Self {
        Failure::Refused
    }
}

impl From<zvariant::Error> for Failure {
    fn from(_: zvariant::Error) -> Self {
        Failure::Refused
    }
}

#[derive(DeserializeDict, Type, Default)]
#[zvariant(signature = "dict")]
struct Created {
    session_handle: Option<String>,
}

#[derive(DeserializeDict, Type, Default)]
#[zvariant(signature = "dict")]
struct Started {
    streams: Option<Vec<(u32, Stream)>>,
    devices: Option<u32>,
}

/// What the desktop tells about the stream it casts, in its own logical units.
#[derive(DeserializeDict, Type, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[zvariant(signature = "dict")]
pub struct Stream {
    pub position: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
}

/// The results of a request that tells nothing worth keeping.
type Ignored = HashMap<String, zvariant::OwnedValue>;

/// Hears the id of each shortcut of one session pressed.
type Pressed = Box<dyn Fn(&str) + Send>;

/// One screen cast, with clicks and keys where the desktop allows them. It ends when dropped.
pub struct Session {
    bus: &'static Bus,
    handle: OwnedObjectPath,
    pub node: u32,
    pub stream: Stream,
    devices: u32,
}

impl Session {
    /// Has the desktop ask the person what to share, `kind` being [`MONITOR`] or [`WINDOW`],
    /// and in the same dialog whether KnightSight may click and type there.
    pub fn open(kind: u32) -> Result<Session, Failure> {
        let bus = bus()?;
        if bus.property::<u32>(SCREEN_CAST, "version").is_none() {
            return Err(Failure::Refused);
        }
        let remote = bus.property::<u32>(REMOTE_DESKTOP, "AvailableDeviceTypes").unwrap_or(0) != 0;
        let cursors = bus.property::<u32>(SCREEN_CAST, "AvailableCursorModes").unwrap_or(0);
        let host = if remote { REMOTE_DESKTOP } else { SCREEN_CAST };

        let session_token = bus.token();
        let created: Created = bus.ask(host, "CreateSession", |token| (options(vec![("handle_token", token.into()), ("session_handle_token", session_token.into())]),))?;
        let handle = OwnedObjectPath::try_from(created.session_handle.ok_or(Failure::Refused)?)?;
        let mut session = Session { bus, handle, node: 0, stream: Stream::default(), devices: 0 };

        let path = session.handle.clone();
        bus.ask::<_, Ignored>(SCREEN_CAST, "SelectSources", |token| {
            let mut sources = vec![("handle_token", token.into()), ("types", Value::from(kind)), ("multiple", false.into())];
            if cursors & CURSOR_HIDDEN != 0 {
                sources.push(("cursor_mode", CURSOR_HIDDEN.into()));
            }
            (&path, options(sources))
        })?;
        if remote {
            bus.ask::<_, Ignored>(REMOTE_DESKTOP, "SelectDevices", |token| (&path, options(vec![("handle_token", token.into()), ("types", (KEYBOARD | POINTER).into())])))?;
        }
        let started: Started = bus.ask(host, "Start", |token| (&path, "", options(vec![("handle_token", token.into())])))?;
        let (node, stream) = started.streams.unwrap_or_default().into_iter().next().ok_or(Failure::Refused)?;
        session.node = node;
        session.stream = stream;
        session.devices = if remote { started.devices.unwrap_or(0) } else { 0 };
        Ok(session)
    }

    /// The PipeWire connection the frames arrive on.
    pub fn pipewire(&self) -> Result<OwnedFd, Failure> {
        let fd: zvariant::OwnedFd = self.bus.call(SCREEN_CAST, "OpenPipeWireRemote", &(&self.handle, options(Vec::new())))?.body().deserialize()?;
        Ok(fd.into())
    }

    /// Whether the desktop ended the cast, as it does when the person stops it there.
    pub fn is_closed(&self) -> bool {
        self.bus.closed.lock().unwrap_or_else(PoisonError::into_inner).contains(&self.handle)
    }

    pub fn can_point(&self) -> bool {
        self.devices & POINTER != 0
    }

    pub fn can_type(&self) -> bool {
        self.devices & KEYBOARD != 0
    }

    /// Moves the pointer to a point of the stream, in its logical units.
    pub fn move_to(&self, x: f64, y: f64) -> zbus::Result<()> {
        self.notify("NotifyPointerMotionAbsolute", &(&self.handle, options(Vec::new()), self.node, x, y))
    }

    /// A Linux input event code, such as BTN_LEFT.
    pub fn button(&self, code: i32, down: bool) -> zbus::Result<()> {
        self.notify("NotifyPointerButton", &(&self.handle, options(Vec::new()), code, u32::from(down)))
    }

    /// Wheel notches down, or up when negative.
    pub fn scroll(&self, notches: i32) -> zbus::Result<()> {
        self.notify("NotifyPointerAxisDiscrete", &(&self.handle, options(Vec::new()), 0u32, notches))
    }

    pub fn key(&self, keysym: u32, down: bool) -> zbus::Result<()> {
        self.notify("NotifyKeyboardKeysym", &(&self.handle, options(Vec::new()), keysym as i32, u32::from(down)))
    }

    fn notify<B: Serialize + DynamicType>(&self, method: &str, body: &B) -> zbus::Result<()> {
        self.bus.call(REMOTE_DESKTOP, method, body).map(drop)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.bus.close(&self.handle);
    }
}

/// Global shortcuts the desktop holds for KnightSight. It frees them only with the session,
/// which ends when this is dropped.
pub struct Shortcuts {
    bus: &'static Bus,
    handle: OwnedObjectPath,
}

impl Shortcuts {
    /// Asks the desktop for each shortcut as its id, a description and the keys it would like.
    /// The desktop may ask the person first, and lets them choose other keys.
    pub fn bind(wanted: &[(&str, &str, String)], pressed: impl Fn(&str) + Send + 'static) -> Result<Shortcuts, Failure> {
        let bus = bus()?;
        if bus.property::<u32>(SHORTCUTS, "version").is_none() {
            return Err(Failure::Refused);
        }
        let session_token = bus.token();
        let created: Created = bus.ask(SHORTCUTS, "CreateSession", |token| (options(vec![("handle_token", token.into()), ("session_handle_token", session_token.into())]),))?;
        let shortcuts = Shortcuts { bus, handle: OwnedObjectPath::try_from(created.session_handle.ok_or(Failure::Refused)?)? };
        bus.pressed.lock().unwrap_or_else(PoisonError::into_inner).insert(shortcuts.handle.clone(), Box::new(pressed));
        let list: Vec<(String, HashMap<&str, Value>)> = wanted
            .iter()
            .map(|(id, description, trigger)| ((*id).to_owned(), options(vec![("description", Value::from((*description).to_owned())), ("preferred_trigger", Value::from(trigger.clone()))])))
            .collect();
        bus.ask::<_, Ignored>(SHORTCUTS, "BindShortcuts", |token| (&shortcuts.handle, list, "", options(vec![("handle_token", token.into())])))?;
        Ok(shortcuts)
    }
}

impl Drop for Shortcuts {
    fn drop(&mut self) {
        self.bus.pressed.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.handle);
        self.bus.close(&self.handle);
    }
}

fn options(entries: Vec<(&'static str, Value<'static>)>) -> HashMap<&'static str, Value<'static>> {
    entries.into_iter().collect()
}

/// The session bus as the portals know KnightSight, with the sessions the desktop has closed
/// and those whose shortcuts it reports.
struct Bus {
    conn: Connection,
    /// The caller's part of every request's path.
    sender: String,
    tokens: AtomicU32,
    closed: Mutex<HashSet<OwnedObjectPath>>,
    pressed: Mutex<HashMap<OwnedObjectPath, Pressed>>,
}

fn bus() -> Result<&'static Bus, Failure> {
    static SHARED: OnceLock<Bus> = OnceLock::new();
    static OPENING: Mutex<()> = Mutex::new(());
    if let Some(bus) = SHARED.get() {
        return Ok(bus);
    }
    let _opening = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(bus) = SHARED.get() {
        return Ok(bus);
    }
    let conn = Connection::session()?;
    // A program outside a Flatpak tells the portals who it is before anything else, so the
    // desktop's dialog can name it.
    if !Path::new("/.flatpak-info").exists() {
        let _ = conn.call_method(Some(BUS), PATH, Some("org.freedesktop.host.portal.Registry"), "Register", &(APP_ID, options(Vec::new())));
    }
    let sender = conn.unique_name().ok_or(Failure::Refused)?.trim_start_matches(':').replace('.', "_");
    let closings = MessageIterator::for_match_rule(
        MatchRule::builder().msg_type(Kind::Signal).sender(BUS)?.interface("org.freedesktop.portal.Session")?.member("Closed")?.build(),
        &conn,
        None,
    )?;
    let activations = MessageIterator::for_match_rule(MatchRule::builder().msg_type(Kind::Signal).sender(BUS)?.interface(SHORTCUTS)?.member("Activated")?.build(), &conn, None)?;
    let bus = SHARED.get_or_init(|| Bus { conn, sender, tokens: AtomicU32::new(0), closed: Mutex::default(), pressed: Mutex::default() });
    thread::spawn(move || {
        for closing in closings.flatten() {
            if let Some(path) = closing.header().path() {
                bus.closed.lock().unwrap_or_else(PoisonError::into_inner).insert(OwnedObjectPath::from(path.to_owned()));
            }
        }
    });
    thread::spawn(move || {
        for activation in activations.flatten() {
            let Ok((session, id, _, _)) = activation.body().deserialize::<(OwnedObjectPath, String, u64, Ignored)>() else { continue };
            if let Some(pressed) = bus.pressed.lock().unwrap_or_else(PoisonError::into_inner).get(&session) {
                pressed(&id);
            }
        }
    });
    Ok(bus)
}

impl Bus {
    fn close(&self, session: &OwnedObjectPath) {
        let _ = self.conn.call_method(Some(BUS), session.as_str(), Some("org.freedesktop.portal.Session"), "Close", &());
    }

    fn token(&self) -> String {
        format!("knightsight{}_{}", std::process::id(), self.tokens.fetch_add(1, Ordering::Relaxed))
    }

    fn call<B: Serialize + DynamicType>(&self, interface: &str, method: &str, body: &B) -> zbus::Result<Message> {
        self.conn.call_method(Some(BUS), PATH, Some(interface), method, body)
    }

    fn property<T: TryFrom<zvariant::OwnedValue>>(&self, interface: &str, name: &str) -> Option<T> {
        let reply = self.conn.call_method(Some(BUS), PATH, Some("org.freedesktop.DBus.Properties"), "Get", &(interface, name)).ok()?;
        let value: zvariant::OwnedValue = reply.body().deserialize().ok()?;
        T::try_from(value).ok()
    }

    /// Calls a method that answers through a request, `body` being given the request's token.
    fn ask<B, R>(&self, interface: &str, method: &str, body: impl FnOnce(String) -> B) -> Result<R, Failure>
    where
        B: Serialize + DynamicType,
        R: DeserializeOwned + Type,
    {
        let token = self.token();
        let path = format!("{PATH}/request/{}/{token}", self.sender);
        let path = ObjectPath::try_from(path.as_str())?;
        let rule = MatchRule::builder().msg_type(Kind::Signal).sender(BUS)?.interface("org.freedesktop.portal.Request")?.member("Response")?.path(path)?.build();
        let mut responses = MessageIterator::for_match_rule(rule, &self.conn, Some(1))?;
        self.call(interface, method, &body(token.clone()))?;
        let response = responses.next().ok_or(Failure::Refused)??;
        let (code, results): (u32, R) = response.body().deserialize()?;
        match code {
            0 => Ok(results),
            CANCELLED => Err(Failure::Cancelled),
            _ => Err(Failure::Refused),
        }
    }
}
