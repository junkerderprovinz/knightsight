//! The panel's end of the line to the desk's helper, which answers every request on its
//! standard output with one reply.

use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{ChildStdin, ChildStdout};
use std::sync::{Mutex, PoisonError};

use knightsight_protocol::{Delivered, Reply};

/// What kept the desk from opening.
#[derive(Debug)]
pub enum Error {
    /// A program the desk is made of on Linux is not installed.
    Missing(&'static str),
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Missing(program) => write!(f, "{program} is not installed"),
            Error::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Error::Io(err)
    }
}

pub struct Talk {
    output: Mutex<BufReader<ChildStdout>>,
    input: Mutex<Option<ChildStdin>>,
}

impl Talk {
    pub fn new(input: ChildStdin, output: BufReader<ChildStdout>) -> Talk {
        Talk { output: Mutex::new(output), input: Mutex::new(Some(input)) }
    }

    /// Hands one line of the panel's protocol to the helper and returns its reply. Whatever goes
    /// wrong on the way comes back as a refusal.
    pub fn relay(&self, line: &str) -> Reply {
        let mut output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = self.input.lock().unwrap_or_else(PoisonError::into_inner).as_mut().is_some_and(|input| input.write_all(format!("{}\n", line.trim_end()).as_bytes()).is_ok());
        if !sent {
            return refusal("The own desk is not running any more. Ask the person to open it again in KnightSight.", None);
        }
        let mut reply = String::new();
        let _ = output.read_line(&mut reply);
        serde_json::from_str(&reply).unwrap_or_else(|_| refusal("The own desk ended before it answered. Ask the person to open it again in KnightSight.", Some(Delivered::Maybe)))
    }

    /// Hangs up, upon which the helper ends.
    #[cfg(target_os = "macos")]
    pub fn end(&self) {
        *self.input.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

fn refusal(message: &str, delivered: Option<Delivered>) -> Reply {
    Reply { ok: false, error: Some(message.to_owned()), delivered, ..Reply::default() }
}
