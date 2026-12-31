//! The share inside the child session: its whole screen, pictured and driven the way a region of
//! the person's screen is, and the programs the assistant starts there.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use knightsight_desk::win32::{self, WindowsDesk};
use knightsight_desk::{Action, Desk, Launch, Look, Refusal, Share, answer as reply};
use knightsight_protocol::{Notes, Reply};
use serde_json::Map;

use crate::Error;
use crate::setup::{firefox_args, firefox_candidates, firefox_prefs, is_url};
use crate::startup;

pub struct Screen(WindowsDesk);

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
                run(program, args, None).map_err(Refusal::new)?;
                Ok(format!("Started {program}. Look once its window shows, and click into it before typing."))
            }
            Launch::Page { url } if !is_url(url) => Err(Refusal::new("A url needs its scheme, such as https:// or about:.")),
            Launch::Page { url } => {
                let (exe, args) = firefox(url).map_err(|err| Refusal::new(format!("Firefox cannot start: {err}.")))?;
                run(&exe.display().to_string(), &args, None).map_err(Refusal::new)?;
                Ok(format!("Opened {url} in the own desk's Firefox. Look once its window shows."))
            }
        }
    }
}

/// Answers one line of the panel's protocol. The share begins with the first line, once the
/// session's screen has its size.
pub fn answer(line: &str, share: &mut Option<Share<Screen>>) -> Reply {
    if share.is_none() {
        *share = win32::screens().first().map(|&area| Share::new(Screen(WindowsDesk::region(area, "Own desk", ()))));
    }
    // The panel answers notes itself and never sends them here.
    let mut no_notes = |_: &Notes| Map::new();
    reply(line, share.as_mut(), &mut no_notes)
}

/// Starts a program in this session and returns its process id.
pub fn run(program: &str, args: &[String], dir: Option<&str>) -> Result<u32, String> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let child = command.spawn().map_err(|err| format!("{program}: {err}"))?;
    startup::spare(child.id());
    Ok(child.id())
}

/// The installed Firefox and the arguments that open `url` in the desk's own profile.
pub fn firefox(url: &str) -> Result<(PathBuf, Vec<String>), Error> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let programs = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let exe = firefox_candidates(local.as_deref(), programs.as_deref())
        .into_iter()
        .find(|path| path.is_file())
        .ok_or(Error::NoFirefox)?;
    let profile = local.as_deref().unwrap_or(Path::new(".")).join("KnightSight").join("desk").join("firefox");
    std::fs::create_dir_all(&profile).map_err(Error::Io)?;
    std::fs::write(profile.join("user.js"), firefox_prefs()).map_err(Error::Io)?;
    Ok((exe, firefox_args(&profile, url)))
}
