//! The own desk as an X server that draws into memory. The server, a message bus of its own, the
//! helper and every program started there share one process group, so they end together.

mod inside;
mod manager;
mod surroundings;
mod view;

use std::env;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use knightsight_protocol::{Delivered, Reply};
use rustix::process::{Pid, Signal, kill_process_group};

use crate::setup::Size;

pub use inside::inside;
pub use view::View;

/// The way an X server asks for its key.
const COOKIE: &[u8] = b"MIT-MAGIC-COOKIE-1";

type Key = [u8; 16];

/// How long the programs get to close by themselves.
const GRACE: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub enum Error {
    /// A program the desk is made of is not installed.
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

type Group = Arc<Mutex<Option<Pid>>>;

/// The agent's own desk while it runs.
pub struct Desk {
    line: Mutex<(ChildStdin, BufReader<ChildStdout>)>,
    group: Group,
    display: String,
    key: Key,
}

/// The desk's processes. Dropping this ends them.
pub struct Ended(Processes);

struct Processes {
    group: Group,
    children: Vec<Child>,
    key: PathBuf,
}

impl Desk {
    /// The program the desk still needs before it can open.
    pub fn missing() -> Option<&'static str> {
        ["Xvfb", "dbus-daemon"].into_iter().find(|program| surroundings::installed(program).is_none())
    }

    /// Opens the desk. `helper` is the program that runs [`inside`] on it.
    pub fn open(helper: &mut Command) -> Result<(Desk, Ended), Error> {
        let (key, file) = write_key()?;
        let mut processes = Processes { group: Group::default(), children: Vec::new(), key: file };

        let Size { width, height } = Size::default();
        let mut server = Command::new("Xvfb");
        server.args(["-displayfd", "1", "-dpi", "96", "-nolisten", "tcp", "-noreset", "-screen", "0"]);
        server.arg(format!("{width}x{height}x24")).arg("-auth").arg(&processes.key);
        surroundings::leave_bundle(&mut server);
        let display = format!(":{}", first_line(processes.start("Xvfb", &mut server)?)?);

        let mut bus = Command::new("dbus-daemon");
        bus.args(["--session", "--nofork", "--nopidfile", "--print-address=1"]);
        surroundings::leave_bundle(&mut bus);
        surroundings::settle(&mut bus, &display, &processes.key);
        // The accessibility service on this bus would write its switch into the person's settings.
        bus.env("GSETTINGS_BACKEND", "memory");
        let address = first_line(processes.start("dbus-daemon", &mut bus)?)?;

        // Without it the desk keeps the American layout it starts with.
        if let Ok(conn) = view::connect(&display, &key) {
            let _ = view::take_over_keyboard(&conn);
        }

        surroundings::settle(helper, &display, &processes.key);
        helper.env("DBUS_SESSION_BUS_ADDRESS", address).stdin(Stdio::piped());
        let running = processes.start("the desk's helper", helper)?;
        let input = running.stdin.take().expect("the helper's input is piped");
        first_line(running)?;
        let output = BufReader::new(running.stdout.take().expect("the helper's output is piped"));

        let group = Arc::clone(&processes.group);
        Ok((Desk { line: Mutex::new((input, output)), group, display, key }, Ended(processes)))
    }

    /// Hands one line of the panel's protocol to the desk and returns its reply. Whatever goes
    /// wrong on the way comes back as a refusal.
    pub fn relay(&self, line: &str) -> Reply {
        let mut held = lock(&self.line);
        let (input, output) = &mut *held;
        if input.write_all(format!("{}\n", line.trim_end()).as_bytes()).is_err() {
            return refusal("The own desk is not running any more. Ask the person to open it again in KnightSight.", None);
        }
        let mut reply = String::new();
        let _ = output.read_line(&mut reply);
        serde_json::from_str(&reply).unwrap_or_else(|_| refusal("The own desk ended before it answered. Ask the person to open it again in KnightSight.", Some(Delivered::Maybe)))
    }

    /// A way for the person to look at the desk and work on it.
    pub fn view(&self) -> io::Result<View> {
        View::new(view::connect(&self.display, &self.key)?).map_err(io::Error::other)
    }

    /// Ends the desk with every program on it. [`Ended::wait`] returns once they are gone.
    pub fn end(&self) {
        if let Some(group) = *lock(&self.group) {
            let _ = kill_process_group(group, Signal::TERM);
        }
    }
}

impl Ended {
    /// Waits until the desk is over, whether it was ended or broke off, and clears up after it.
    pub fn wait(mut self) {
        if let Some(helper) = self.0.children.last_mut() {
            let _ = helper.wait();
        }
    }
}

impl Processes {
    // The first child leads the group that the others join.
    fn start(&mut self, name: &'static str, command: &mut Command) -> Result<&mut Child, Error> {
        let mut group = lock(&self.group);
        command.stdout(Stdio::piped()).stderr(Stdio::null()).process_group(group.map_or(0, |group| group.as_raw_nonzero().get()));
        let child = command.spawn().map_err(|err| if err.kind() == io::ErrorKind::NotFound { Error::Missing(name) } else { Error::Io(err) })?;
        group.get_or_insert_with(|| Pid::from_child(&child));
        drop(group);
        self.children.push(child);
        Ok(self.children.last_mut().expect("a child was just added"))
    }
}

impl Drop for Processes {
    fn drop(&mut self) {
        if let Some(group) = lock(&self.group).take() {
            let _ = kill_process_group(group, Signal::TERM);
            let until = Instant::now() + GRACE;
            while runs(group) && Instant::now() < until {
                thread::sleep(Duration::from_millis(20));
            }
            let _ = kill_process_group(group, Signal::KILL);
        }
        // The server leads the group. Its id stays taken until it is waited for, so the signals
        // above cannot reach a stranger.
        for child in &mut self.children {
            let _ = child.wait();
        }
        let _ = fs::remove_file(&self.key);
    }
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn refusal(message: &str, delivered: Option<Delivered>) -> Reply {
    Reply { ok: false, error: Some(message.to_owned()), delivered, ..Reply::default() }
}

/// What a program says as soon as it is up. It says nothing more until it is asked.
fn first_line(child: &mut Child) -> io::Result<String> {
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().expect("every output is piped")).read_line(&mut line)?;
    if line.is_empty() {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "a program of the own desk ended as it started"));
    }
    Ok(line.trim_end().to_owned())
}

/// Whether a process of the group still runs. One that only waits to be collected does not.
fn runs(group: Pid) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else { return false };
    entries.flatten().filter_map(|entry| fs::read_to_string(entry.path().join("stat")).ok()).any(|stat| member(&stat) == Some(group.as_raw_nonzero().get()))
}

fn member(stat: &str) -> Option<i32> {
    let mut fields = stat[stat.rfind(')')? + 1..].split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    fields.nth(1)?.parse().ok()
}

/// Writes the key that opens the desk's display to a file only this user can read.
fn write_key() -> io::Result<(Key, PathBuf)> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let folder = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|dir| dir.is_dir()).unwrap_or_else(env::temp_dir);
    let path = folder.join(format!("knightsight-desk-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    let mut key = Key::default();
    File::open("/dev/urandom")?.read_exact(&mut key)?;
    // A file left by a crashed process of the same id would keep its old key.
    let _ = fs::remove_file(&path);
    OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?.write_all(&authority(&key))?;
    Ok((key, path))
}

/// One entry of an Xauthority file, good for any display.
fn authority(key: &Key) -> Vec<u8> {
    let mut entry = vec![0xFF, 0xFF, 0, 0, 0, 0, 0, COOKIE.len() as u8];
    entry.extend_from_slice(COOKIE);
    entry.extend_from_slice(&[0, key.len() as u8]);
    entry.extend_from_slice(key);
    entry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_belongs_to_the_group_in_its_status() {
        assert_eq!(member("4242 (my (odd) prog) S 1 4240 4100 0 -1"), Some(4240));
        assert_eq!(member("4242 (gone) Z 1 4240 4100 0 -1"), None);
        assert_eq!(member("nonsense"), None);
    }

    #[test]
    fn a_key_entry_fits_every_display() {
        let entry = authority(&[7; 16]);
        assert_eq!(entry[..8], [0xFF, 0xFF, 0, 0, 0, 0, 0, 18]);
        assert_eq!(&entry[8..26], b"MIT-MAGIC-COOKIE-1");
        assert_eq!(entry[26..], [[0, 16].as_slice(), &[7; 16]].concat());
    }
}
