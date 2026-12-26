//! The way to the panel: its named pipe or loopback port on this machine, or its loopback port
//! on another machine through one SSH tunnel that stays open, so a click costs a round trip
//! and not a new SSH login.

use std::env;
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::FutureExt;
use futures::future::{BoxFuture, Shared};
use knightsight_protocol::{Reply, Request, decode, encode};
use serde::Deserialize;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::time::{sleep, timeout};

pub const PORT: u16 = 47613;
pub const NOT_RUNNING: &str = "KnightSight is not running. Start KnightSight, choose a window or a region and start sharing.";

/// Where the panel listens on this machine. The pipe exists only on Windows, on macOS and
/// Linux the panel listens on the loopback port.
#[cfg(windows)]
pub type Endpoint = String;
#[cfg(not(windows))]
pub type Endpoint = u16;

#[cfg(windows)]
pub fn local_endpoint() -> Endpoint {
    r"\\.\pipe\knightsight".into()
}
#[cfg(not(windows))]
pub fn local_endpoint() -> Endpoint {
    PORT
}

#[cfg(windows)]
async fn connect(pipe: &Endpoint) -> io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(pipe)
}
#[cfg(not(windows))]
async fn connect(port: &Endpoint) -> io::Result<TcpStream> {
    TcpStream::connect((Ipv4Addr::LOCALHOST, *port)).await
}

#[cfg(windows)]
const ERROR_PIPE_BUSY: i32 = 231;

fn absent(err: &io::Error) -> bool {
    matches!(err.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused)
}

fn busy(err: &io::Error) -> bool {
    #[cfg(windows)]
    return err.raw_os_error() == Some(ERROR_PIPE_BUSY);
    #[cfg(not(windows))]
    return err.kind() == ErrorKind::ResourceBusy;
}

/// The machine the panel runs on, the way ssh takes it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Desk {
    pub host: String,
    #[serde(default)]
    pub user: Option<String>,
}

impl Desk {
    fn login(&self) -> Vec<&str> {
        match &self.user {
            Some(user) => vec!["-l", user, &self.host],
            None => vec![&self.host],
        }
    }
}

/// KNIGHTSIGHT_SSH names the desk: a host, user@host or an alias from ~/.ssh/config.
/// KNIGHTSIGHT_SSH_MODULE names a JavaScript module instead whose desk() returns
/// { host, user } or null, asked before each call, for a setup where the person moves
/// between machines.
pub enum Picker {
    Fixed(Option<Desk>),
    Module(PathBuf),
}

impl Picker {
    pub fn from_env() -> Self {
        let set = |name| env::var_os(name).filter(|value| !value.is_empty());
        if let Some(module) = set("KNIGHTSIGHT_SSH_MODULE") {
            return Picker::Module(module.into());
        }
        Picker::Fixed(set("KNIGHTSIGHT_SSH").map(|host| Desk { host: host.to_string_lossy().into_owned(), user: None }))
    }

    async fn desk(&self) -> io::Result<Option<Desk>> {
        match self {
            Picker::Fixed(desk) => Ok(desk.clone()),
            Picker::Module(path) => ask_module(path).await,
        }
    }
}

async fn ask_module(path: &Path) -> io::Result<Option<Desk>> {
    const ASK: &str = "import { pathToFileURL } from 'node:url'; \
        const { desk } = await import(pathToFileURL(process.argv[1]).href); \
        process.stdout.write(JSON.stringify((await desk()) ?? null));";
    let mut node = Command::new("node");
    node.args(["--input-type=module", "-e", ASK]).arg(path).stdin(Stdio::null()).kill_on_drop(true);
    hide_window(&mut node);
    let out = node.output().await?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(io::Error::other(format!("{} gave no desk: {}", path.display(), why.trim())));
    }
    serde_json::from_slice(&out.stdout).map_err(io::Error::other)
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}
#[cfg(not(windows))]
fn hide_window(_: &mut Command) {}

/// A failure that means KnightSight could not be reached at all. It keeps the notes on its
/// pinboard and every round sent until this server confirms it has read the round, so the
/// pinboard can say that nothing is lost.
pub fn kept(error: String) -> Reply {
    let mut reply = Reply { error: Some(error), ..Reply::default() };
    reply.extra.insert("kept".into(), Value::Bool(true));
    reply
}

fn refused(error: String) -> Reply {
    Reply { error: Some(error), ..Reply::default() }
}

/// One line out, one line back. A connection that closes without an answer means nobody is
/// listening behind it, which through the tunnel is how a stopped share shows up.
async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(stream: S, request: &Request) -> io::Result<Option<Reply>> {
    let mut stream = BufReader::new(stream);
    stream.get_mut().write_all(encode(request).as_bytes()).await?;
    let mut line = String::new();
    stream.read_line(&mut line).await?;
    if !line.ends_with('\n') {
        return Ok(None);
    }
    decode(&line).map(Some).map_err(|err| io::Error::new(ErrorKind::InvalidData, err))
}

struct Tunnel {
    host: String,
    ssh: Arc<Mutex<Child>>,
    ready: Shared<BoxFuture<'static, Result<u16, String>>>,
}

impl Tunnel {
    /// The keepalives end a dead connection, so the next call notices and opens a new one.
    fn open(desk: &Desk) -> Result<Self, String> {
        let unreachable = format!("{} cannot be reached over SSH.", desk.host);
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|free| free.local_addr()).map_err(|_| unreachable.clone())?.port();
        let forward = format!("127.0.0.1:{port}:127.0.0.1:{PORT}");
        let mut ssh = Command::new("ssh");
        ssh.args(["-N", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "ExitOnForwardFailure=yes"])
            .args(["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=2", "-L", &forward])
            .args(desk.login())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        hide_window(&mut ssh);
        let ssh = Arc::new(Mutex::new(ssh.spawn().map_err(|_| unreachable.clone())?));
        let watched = ssh.clone();
        let ready = async move {
            for _ in 0..100 {
                if exited(&watched) {
                    break;
                }
                if TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await.is_ok() {
                    return Ok(port);
                }
                sleep(Duration::from_millis(100)).await;
            }
            let _ = watched.lock().unwrap().start_kill();
            Err(unreachable)
        };
        Ok(Tunnel { host: desk.host.clone(), ssh, ready: ready.boxed().shared() })
    }

    fn serves(&self, desk: &Desk) -> bool {
        self.host == desk.host && !matches!(self.ready.peek(), Some(Err(_))) && !exited(&self.ssh)
    }
}

fn exited(ssh: &Mutex<Child>) -> bool {
    !matches!(ssh.lock().unwrap().try_wait(), Ok(None))
}

pub struct Link {
    local: Endpoint,
    picker: Picker,
    tunnel: Mutex<Option<Tunnel>>,
}

impl Link {
    pub fn new(local: Endpoint, picker: Picker) -> Self {
        Link { local, picker, tunnel: Mutex::new(None) }
    }

    /// Between two clients the panel takes a moment to open the pipe again.
    pub async fn relay(&self, request: &Request) -> io::Result<Reply> {
        let mut desk = None;
        let mut attempt = 0;
        loop {
            let err = match async { exchange(connect(&self.local).await?, request).await }.await {
                Ok(reply) => return Ok(reply.unwrap_or_else(|| kept(NOT_RUNNING.into()))),
                Err(err) => err,
            };
            if absent(&err) {
                if desk.is_none() {
                    desk = Some(self.picker.desk().await?);
                }
                if matches!(desk, Some(Some(_))) || attempt == 20 {
                    break;
                }
            } else if !busy(&err) || attempt == 20 {
                return Err(err);
            }
            attempt += 1;
            sleep(Duration::from_millis(100)).await;
        }
        Ok(match desk.flatten() {
            Some(desk) => self.via_desk(request, &desk).await,
            None => kept(NOT_RUNNING.into()),
        })
    }

    async fn via_desk(&self, request: &Request, desk: &Desk) -> Reply {
        let port = match self.open_tunnel(desk).await {
            Ok(port) => port,
            Err(err) => return refused(err),
        };
        match async { exchange(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?, request).await }.await {
            Ok(Some(reply)) => reply,
            Ok(None) => silence(desk).await,
            Err(err) => refused(format!("The tunnel to {} broke off: {err}", desk.host)),
        }
    }

    async fn open_tunnel(&self, desk: &Desk) -> Result<u16, String> {
        let ready = {
            let mut tunnel = self.tunnel.lock().unwrap();
            match tunnel.as_ref() {
                Some(open) if open.serves(desk) => open.ready.clone(),
                _ => {
                    if let Some(old) = tunnel.take() {
                        let _ = old.ssh.lock().unwrap().start_kill();
                    }
                    let fresh = Tunnel::open(desk)?;
                    let ready = fresh.ready.clone();
                    *tunnel = Some(fresh);
                    ready
                }
            }
        };
        ready.await
    }
}

async fn ask(desk: &Desk, command: &str) -> (i32, String) {
    let mut ssh = Command::new("ssh");
    ssh.args(["-n", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"])
        .args(desk.login())
        .arg(command)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    hide_window(&mut ssh);
    match timeout(Duration::from_secs(20), ssh.output()).await {
        Ok(Ok(out)) => (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned()),
        _ => (-1, String::new()),
    }
}

/// Whether KnightSight runs on the desk, once its port gave no answer: Some(true),
/// Some(false), or None when the desk does not say. tasklist answers on Windows, pgrep
/// everywhere else, where it exits with 1 for no match.
async fn runs_on(desk: &Desk) -> Option<bool> {
    let (code, out) = ask(desk, r#"tasklist /NH /FI "IMAGENAME eq KnightSight*""#).await;
    if code == 0 {
        return Some(panel_listed(&out));
    }
    match ask(desk, "pgrep -if knightsight").await.0 {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// Whether tasklist lists the panel, which ships as KnightSight.exe for x64 and
/// KnightSight-arm64.exe for ARM.
pub fn panel_listed(tasklist: &str) -> bool {
    tasklist.lines().filter_map(|row| row.split_whitespace().next()).any(|image| {
        let image = image.to_lowercase();
        image == "knightsight.exe" || image == "knightsight-arm64.exe"
    })
}

async fn silence(desk: &Desk) -> Reply {
    if runs_on(desk).await == Some(true) {
        return kept(format!(
            "KnightSight runs on {}, but nothing answers on its port {PORT}. Another program may be holding it. \
             KnightSight takes the port once it is free, and restarting KnightSight helps too.",
            desk.host
        ));
    }
    kept(format!("{NOT_RUNNING} It was looked for on {}.", desk.host))
}
