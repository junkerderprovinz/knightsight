//! The life of one hosted connection, from the credential prompt to the disconnect, kept apart
//! from the control so every path can be tested without a child session.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Prompting,
    Connecting,
    Connected,
    Closing,
}

/// What the host window, the credential prompt and the control report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    Open,
    Credentials,
    PromptCancelled,
    LoginComplete,
    Disconnected { code: i32, extended: i32, detail: Option<String> },
    FatalError(i32),
    Close,
    HostGone,
}

/// What the caller of `Desk::open` hears about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Connecting,
    Connected,
    /// The window came onto the screen, or went back out of sight.
    Shown(bool),
    Disconnected { reason: DisconnectReason, detail: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectReason {
    /// The person dismissed the credential prompt.
    Cancelled,
    /// KnightSight closed the desk.
    Closed,
    /// The session was signed out from inside, so its programs are gone.
    SignedOut,
    /// The session ended the connection but kept running, so its programs are still there.
    EndedRemotely,
    LoginFailed,
    Fatal(i32),
    /// The host window went away without being asked to.
    HostGone,
    Other { code: i32, extended: i32 },
}

// Codes from the control's OnDisconnected event and its ExtendedDisconnectReason property.
const LOCAL_DISCONNECT: i32 = 1;
const REMOTE_BY_USER: i32 = 2;
const REMOTE_BY_SERVER: i32 = 3;
const LOGIN_FAILED: i32 = 2055;
const EXT_API_LOGOFF: i32 = 2;
const EXT_RPC_DISCONNECT_BY_USER: i32 = 11;
const EXT_LOGOFF_BY_USER: i32 = 12;

impl DisconnectReason {
    pub fn from_codes(code: i32, extended: i32) -> DisconnectReason {
        match (code, extended) {
            (_, EXT_API_LOGOFF | EXT_LOGOFF_BY_USER) => DisconnectReason::SignedOut,
            (LOGIN_FAILED, _) => DisconnectReason::LoginFailed,
            (LOCAL_DISCONNECT, _) => DisconnectReason::Closed,
            (REMOTE_BY_USER | REMOTE_BY_SERVER, _) | (_, EXT_RPC_DISCONNECT_BY_USER) => DisconnectReason::EndedRemotely,
            _ => DisconnectReason::Other { code, extended },
        }
    }
}

#[derive(Debug)]
pub struct Machine {
    phase: Phase,
}

impl Default for Machine {
    fn default() -> Self {
        Machine { phase: Phase::Idle }
    }
}

impl Machine {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Moves on with one signal and returns what the caller should be told, if anything.
    /// Signals that do not fit the current phase are dropped, because the control repeats some
    /// of them and the window can still report after the connection is over.
    pub fn handle(&mut self, signal: Signal) -> Option<Event> {
        use Phase::*;
        let (next, event) = match (self.phase, signal) {
            (Idle, Signal::Open) => (Prompting, None),
            (Prompting, Signal::Credentials) => (Connecting, Some(Event::Connecting)),
            (Prompting, Signal::PromptCancelled) => (Idle, Some(gone(DisconnectReason::Cancelled))),
            (Prompting, Signal::Close) => (Idle, Some(gone(DisconnectReason::Closed))),
            (Connecting, Signal::LoginComplete) => (Connected, Some(Event::Connected)),
            (Connecting | Connected, Signal::Close) => (Closing, None),
            (Closing, Signal::Disconnected { detail, .. }) => {
                (Idle, Some(Event::Disconnected { reason: DisconnectReason::Closed, detail }))
            }
            (Connecting | Connected, Signal::Disconnected { code, extended, detail }) => {
                (Idle, Some(Event::Disconnected { reason: DisconnectReason::from_codes(code, extended), detail }))
            }
            (Prompting | Connecting | Connected, Signal::FatalError(code)) => {
                (Idle, Some(gone(DisconnectReason::Fatal(code))))
            }
            (Closing, Signal::FatalError(_) | Signal::HostGone) => (Idle, Some(gone(DisconnectReason::Closed))),
            (Prompting | Connecting | Connected, Signal::HostGone) => (Idle, Some(gone(DisconnectReason::HostGone))),
            (phase, _) => (phase, None),
        };
        self.phase = next;
        event
    }
}

fn gone(reason: DisconnectReason) -> Event {
    Event::Disconnected { reason, detail: None }
}

#[cfg(test)]
mod tests;
