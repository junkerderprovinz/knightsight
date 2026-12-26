use crate::host::Host;
use crate::session::Event;
use crate::setup::{Size, firefox_args, firefox_candidates};
use crate::wire::{Reply, Request, WireError};
use crate::{pipe, system};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use windows::Win32::Foundation::HWND;

#[derive(Debug)]
pub enum Error {
    Windows(windows::core::Error),
    Io(io::Error),
    Wire(WireError),
    /// Child sessions are switched off. `Desk::enable` switches them on.
    NotEnabled,
    /// No child session is running, so there is nowhere to start a program.
    NoSession,
    AlreadyOpen,
    /// The person said no at the UAC prompt.
    Declined,
    /// The other end of the pipe does not run as this user in the child session.
    Untrusted,
    Helper(String),
    HostFailed,
    NoFirefox,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Windows(err) => write!(f, "{err}"),
            Error::Io(err) => write!(f, "{err}"),
            Error::Wire(err) => write!(f, "{err}"),
            Error::NotEnabled => write!(f, "child sessions are switched off"),
            Error::NoSession => write!(f, "no child session is running"),
            Error::AlreadyOpen => write!(f, "the desk is already open"),
            Error::Declined => write!(f, "the UAC prompt was declined"),
            Error::Untrusted => write!(f, "the pipe is served by another user or from another session"),
            Error::Helper(why) => write!(f, "helper: {why}"),
            Error::HostFailed => write!(f, "the host window could not be created"),
            Error::NoFirefox => write!(f, "Firefox is not installed"),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(err: windows::core::Error) -> Self {
        Error::Windows(err)
    }
}

impl From<WireError> for Error {
    fn from(err: WireError) -> Self {
        Error::Wire(err)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    pub enabled: bool,
    /// The running child session, which outlives the host window.
    pub session: Option<u32>,
    pub hosted: bool,
}

/// How `Desk::open` looks. The prompt texts are the caller's, so they follow its language.
#[derive(Debug, Clone)]
pub struct Options {
    pub size: Size,
    pub caption: String,
    pub message: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            size: Size::default(),
            caption: "KnightSight".into(),
            message: "Your Windows password opens a second session for the agent. It is not stored.".into(),
        }
    }
}

/// The agent's own desk on this machine.
pub struct Desk {
    helper: PathBuf,
    host: Option<Host>,
}

impl Desk {
    /// `helper` is the path of the `knightsight-desk-helper` binary.
    pub fn new(helper: impl Into<PathBuf>) -> Desk {
        Desk { helper: helper.into(), host: None }
    }

    pub fn status(&self) -> Result<Status, Error> {
        Ok(Status {
            enabled: system::child_sessions_enabled()?,
            session: system::child_session(),
            hosted: self.host.as_ref().is_some_and(Host::is_running),
        })
    }

    /// Switches child sessions on and registers the helper's logon task. Asks for elevation
    /// through the UAC prompt and blocks until the elevated helper is done.
    pub fn enable(&self, owner: HWND) -> Result<(), Error> {
        let user = system::current_user()?;
        self.elevated(owner, &format!("enable {user}"))
    }

    pub fn disable(&self, owner: HWND) -> Result<(), Error> {
        self.elevated(owner, "disable")
    }

    fn elevated(&self, owner: HWND, params: &str) -> Result<(), Error> {
        match system::elevate(owner, &self.helper, params)? {
            0 => Ok(()),
            code => Err(Error::Helper(format!("the elevated helper exited with {code}"))),
        }
    }

    /// Prompts for the password, then hosts and connects the child session. The host window
    /// stays shown but parked off screen, and the returned channel reports how it goes.
    pub fn open(&mut self, owner: HWND, options: Options) -> Result<Receiver<Event>, Error> {
        if self.host.as_ref().is_some_and(Host::is_running) {
            return Err(Error::AlreadyOpen);
        }
        if !system::child_sessions_enabled()? {
            return Err(Error::NotEnabled);
        }
        let (events, receiver) = mpsc::channel();
        self.host = Some(Host::start(owner, options, events)?);
        Ok(receiver)
    }

    /// Brings the host window onto the screen so the person can watch, or parks it again.
    pub fn show(&self, visible: bool) {
        if let Some(host) = &self.host {
            host.show(visible);
        }
    }

    /// Disconnects the host. The child session and its programs keep running.
    pub fn close(&mut self) {
        if let Some(host) = &self.host {
            host.close();
        }
    }

    /// Disconnects the host and signs the child session out, which ends every program in it.
    pub fn end(&mut self) -> Result<(), Error> {
        self.close();
        match system::child_session() {
            Some(session) => system::log_off(session),
            None => Ok(()),
        }
    }

    /// Starts a program inside the child session and returns its process id there.
    pub fn run(&self, program: &str, args: &[String]) -> Result<u32, Error> {
        let request = Request::Run { program: program.into(), args: args.to_vec(), dir: None };
        match self.ask(&request)? {
            Reply::Started { pid } => Ok(pid),
            Reply::Failed { error } => Err(Error::Helper(error)),
            other => Err(Error::Helper(format!("unexpected reply {other:?}"))),
        }
    }

    /// Asks the helper whether it is up and returns the session it answers from.
    pub fn ping(&self) -> Result<u32, Error> {
        match self.ask(&Request::Ping)? {
            Reply::Pong { session } => Ok(session),
            other => Err(Error::Helper(format!("unexpected reply {other:?}"))),
        }
    }

    /// Opens `url` in a Firefox of the desk's own, next to any Firefox the person has open.
    pub fn firefox(&self, url: &str) -> Result<u32, Error> {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let programs = std::env::var_os("ProgramFiles").map(PathBuf::from);
        let exe = firefox_candidates(local.as_deref(), programs.as_deref())
            .into_iter()
            .find(|path| path.is_file())
            .ok_or(Error::NoFirefox)?;
        let profile = local.as_deref().unwrap_or(Path::new(".")).join("KnightSight").join("desk").join("firefox");
        std::fs::create_dir_all(&profile).map_err(Error::Io)?;
        self.run(&exe.display().to_string(), &firefox_args(&profile, url))
    }

    fn ask(&self, request: &Request) -> Result<Reply, Error> {
        let session = system::child_session().ok_or(Error::NoSession)?;
        pipe::request(session, request)
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.close();
    }
}
