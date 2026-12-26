//! What the main process and the helper inside the child session say to each other over the
//! pipe: one JSON message per line in each direction.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::{self, Read};

/// No honest message comes near this, so a longer line means the peer is broken or hostile.
pub const MAX_LINE: usize = 64 * 1024;
/// A reply may carry a whole picture of the desk's screen.
pub const MAX_REPLY: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Run {
        program: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dir: Option<String>,
    },
    Ping,
    /// One line of the panel's protocol for the share inside the child session.
    Share { line: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Started { pid: u32 },
    Failed { error: String },
    Pong { session: u32 },
    Answer { answer: Box<knightsight_protocol::Reply> },
}

pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    let mut line = serde_json::to_vec(message).expect("wire types always serialize");
    line.push(b'\n');
    line
}

#[derive(Debug)]
pub enum WireError {
    Io(io::Error),
    TooLong,
    Truncated,
    Malformed(String),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::Io(err) => write!(f, "pipe: {err}"),
            WireError::TooLong => write!(f, "message too long"),
            WireError::Truncated => write!(f, "connection closed in the middle of a message"),
            WireError::Malformed(why) => write!(f, "malformed message: {why}"),
        }
    }
}

impl std::error::Error for WireError {}

pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    limit: usize,
}

impl<R: Read> LineReader<R> {
    /// A reader for requests, which stay short.
    pub fn new(inner: R) -> Self {
        LineReader { inner, buf: Vec::new(), limit: MAX_LINE }
    }

    pub fn replies(inner: R) -> Self {
        LineReader { inner, buf: Vec::new(), limit: MAX_REPLY }
    }

    /// The next message, or `None` once the peer has closed between messages.
    pub fn read<T: DeserializeOwned>(&mut self) -> Result<Option<T>, WireError> {
        let mut scanned = 0;
        loop {
            if let Some(end) = self.buf[scanned..].iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=scanned + end).collect();
                return serde_json::from_slice(&line).map(Some).map_err(|err| WireError::Malformed(err.to_string()));
            }
            scanned = self.buf.len();
            if scanned > self.limit {
                return Err(WireError::TooLong);
            }
            let mut chunk = [0u8; 4096];
            match self.inner.read(&mut chunk) {
                Ok(0) if self.buf.is_empty() => return Ok(None),
                Ok(0) => return Err(WireError::Truncated),
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                Err(err) => return Err(WireError::Io(err)),
            }
        }
    }
}

/// A user's security identifier in its string form, such as `S-1-5-21-...-1001`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sid(String);

impl Sid {
    pub fn parse(text: &str) -> Option<Sid> {
        let rest = text.strip_prefix("S-1-")?;
        let valid = rest.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        valid.then(|| Sid(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Sid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Named pipes share one namespace across sessions, so the name carries both the user and the
/// child session the helper runs in.
pub fn pipe_name(sid: &Sid, session: u32) -> String {
    format!(r"\\.\pipe\knightsight-desk-{sid}-{session}")
}

/// A protected DACL that grants the pipe to its owner and nobody else.
pub fn pipe_sddl(sid: &Sid) -> String {
    format!("D:P(A;;GA;;;{sid})")
}

#[cfg(test)]
mod tests;
