//! The helper on the desk: it manages the windows there and answers the panel's requests on its
//! standard input until the panel is gone.

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command, ExitCode, Stdio};
use std::thread;
use std::time::Duration;

use knightsight_desk::x11::X11Desk;
use knightsight_desk::{Action, Desk, Launch, Look, Refusal, Share, answer};
use knightsight_protocol::{Notes, encode};
use rustix::process::{Signal, kill_current_process_group};
use serde_json::Map;
use zbus::blocking::connection;
use zbus::zvariant::Value;

use super::manager::Manager;
use super::surroundings::{firefox_profile, installed, leave_bundle};
use crate::setup::{firefox_prefs, is_url};

/// Runs on the own desk for as long as the panel holds the other end of the standard input.
pub fn inside() -> ExitCode {
    let Ok(manager) = Manager::start() else { return ExitCode::FAILURE };
    thread::spawn(move || {
        manager.run();
        process::exit(1);
    });
    // Without the service a look still brings the picture, only without the controls.
    let _ = name_controls();
    let _ = serve();
    if let Some(key) = env::var_os("XAUTHORITY") {
        let _ = fs::remove_file(key);
    }
    let _ = kill_current_process_group(Signal::TERM);
    ExitCode::SUCCESS
}

fn serve() -> io::Result<()> {
    let mut share = Share::new(Screen(X11Desk::alone("Own desk")));
    // The panel answers notes itself and never sends them here.
    let mut no_notes = |_: &Notes| Map::new();
    let mut output = io::stdout().lock();
    writeln!(output, "ready")?;
    for line in io::stdin().lock().lines() {
        output.write_all(encode(&answer(&line?, Some(&mut share), &mut no_notes)).as_bytes())?;
        output.flush()?;
    }
    Ok(())
}

/// Programs name their controls only while something on the desktop asks for it.
fn name_controls() -> zbus::Result<()> {
    let session = connection::Builder::session()?.method_timeout(Duration::from_secs(5)).build()?;
    let on = ("org.a11y.Status", "IsEnabled", Value::from(true));
    session.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.freedesktop.DBus.Properties"), "Set", &on)?;
    Ok(())
}

struct Screen(X11Desk);

impl Desk for Screen {
    fn look(&mut self) -> Result<Look, Refusal> {
        self.0.look()
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        self.0.act(action)
    }

    fn start(&mut self, launch: &Launch) -> Result<String, Refusal> {
        match launch {
            Launch::Program { program, args } => {
                run(Path::new(program), args).map_err(|err| Refusal::new(format!("{program}: {err}")))?;
                Ok(format!("Started {program}. Look once its window shows."))
            }
            Launch::Page { url } if !is_url(url) => Err(Refusal::new("A url needs its scheme, such as https:// or about:.")),
            Launch::Page { url } => {
                firefox(url).map_err(|err| Refusal::new(format!("Firefox cannot start: {err}.")))?;
                Ok(format!("Opened {url} in the own desk's Firefox. Look once its window shows."))
            }
        }
    }
}

fn run(program: &Path, args: &[String]) -> io::Result<()> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    leave_bundle(&mut command);
    if let Some(home) = env::home_dir().filter(|home| home.is_dir()) {
        command.current_dir(home);
    }
    let mut child = command.spawn()?;
    thread::spawn(move || child.wait());
    Ok(())
}

/// Opens a page in a Firefox with a profile of its own. A second page goes to the same Firefox,
/// which it finds through the profile.
fn firefox(url: &str) -> io::Result<()> {
    let missing = |what: &str| io::Error::new(io::ErrorKind::NotFound, what);
    let program = installed("firefox").ok_or_else(|| missing("it is not installed"))?;
    let home = env::home_dir().ok_or_else(|| missing("there is no home folder"))?;
    let data = env::var_os("XDG_DATA_HOME").filter(|dir| !dir.is_empty()).map(PathBuf::from);
    let profile = firefox_profile(&home, data.as_deref(), Path::new("/snap/bin/firefox").exists());
    fs::create_dir_all(&profile)?;
    fs::write(profile.join("user.js"), firefox_prefs())?;
    run(&program, &["-profile".into(), profile.display().to_string(), url.into()])
}
