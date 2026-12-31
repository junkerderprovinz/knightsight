//! The own desk as a screen without a monitor beside the person's. The helper owns the screen
//! and starts the programs there. When it ends, its programs and the screen go with it.

mod display;
mod inside;
mod programs;
mod view;

use std::fmt;
use std::io::{self, BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use knightsight_desk::macos;
use knightsight_protocol::Reply;

use crate::talk::Talk;

pub use inside::inside;
pub use view::View;

#[derive(Debug)]
pub struct Error(io::Error);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Error(err)
    }
}

/// The agent's own desk while it runs.
pub struct Desk {
    talk: Talk,
    display: u32,
}

/// The desk's helper. Dropping this ends it.
pub struct Ended(Child);

impl Desk {
    /// Whether this macOS can give the assistant a screen and take its input in the background.
    pub fn is_supported() -> bool {
        display::is_supported() && macos::works_in_background() && macos::has_screenshots()
    }

    /// Opens the desk. `helper` is the program that runs [`inside`] for it.
    pub fn open(helper: &mut Command) -> Result<(Desk, Ended), Error> {
        let mut ended = Ended(helper.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?);
        let input = ended.0.stdin.take().expect("the helper's input is piped");
        let mut output = BufReader::new(ended.0.stdout.take().expect("the helper's output is piped"));
        let mut line = String::new();
        output.read_line(&mut line)?;
        let display = line.trim_end().parse().map_err(|_| io::Error::other("the own desk's screen did not come up"))?;
        Ok((Desk { talk: Talk::new(input, output), display }, ended))
    }

    /// Hands one line of the panel's protocol to the desk and returns its reply.
    pub fn relay(&self, line: &str) -> Reply {
        self.talk.relay(line)
    }

    /// A way for the person to look at the desk and work on it. `show` gets each new picture.
    pub fn view(&self, show: impl Fn(&view::Picture) + Send + 'static) -> View {
        View::new(self.display, show)
    }

    /// Ends the desk with every program on it. [`Ended::wait`] returns once they are gone.
    pub fn end(&self) {
        self.talk.end();
    }
}

impl Ended {
    /// Waits until the desk is over, whether it was ended or broke off.
    pub fn wait(mut self) {
        let _ = self.0.wait();
    }
}

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
