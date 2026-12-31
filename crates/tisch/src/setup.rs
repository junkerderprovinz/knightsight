//! The plain decisions around the desk: how the helper is started and told what to do, what
//! Firefox needs there, and where the host window goes.

use crate::wire::Sid;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The logon task that starts the helper in every session of the user.
pub const TASK_NAME: &str = "KnightSight desk";

/// What the helper binary was started to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Inside the child session: answer the main process on the pipe.
    Serve,
    /// Elevated: switch child sessions on and register the logon task for this user.
    Enable(Sid),
    /// Elevated: switch child sessions off and remove the logon task.
    Disable,
}

impl Mode {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Mode, String> {
        let args: Vec<String> = args.into_iter().collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            [] | ["serve"] => Ok(Mode::Serve),
            ["enable", sid] => Sid::parse(sid).map(Mode::Enable).ok_or_else(|| format!("not a SID: {sid}")),
            ["disable"] => Ok(Mode::Disable),
            _ => Err("usage: knightsight-desk-helper [serve | enable <sid> | disable]".to_owned()),
        }
    }
}

pub fn logon_task_xml(sid: &Sid, helper: &str) -> String {
    let helper = xml_escape(helper);
    format!(
        concat!(
            r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">"#,
            "<RegistrationInfo><Description>Lets KnightSight start programs on its own desk.</Description></RegistrationInfo>",
            "<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers>",
            r#"<Principals><Principal id="Author">"#,
            "<UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>",
            "</Principal></Principals>",
            "<Settings>",
            "<MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>",
            "<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>",
            "<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>",
            "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
            "</Settings>",
            r#"<Actions Context="Author"><Exec><Command>{helper}</Command><Arguments>serve</Arguments></Exec></Actions>"#,
            "</Task>",
        ),
        sid = sid,
        helper = helper,
    )
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// A second Firefox for the same user refuses to start next to the first one unless it has a
/// profile of its own and is kept from handing the request over to the running instance.
pub fn firefox_args(profile: &Path, url: &str) -> Vec<String> {
    vec!["-no-remote".into(), "-profile".into(), profile.display().to_string(), url.into()]
}

/// The desk's host window sits off the screens, which Firefox takes for covered and stops
/// drawing, and a first start would open on its welcome pages instead of the address.
pub fn firefox_prefs() -> String {
    [
        ("widget.windows.window_occlusion_tracking.enabled", "false"),
        ("browser.aboutwelcome.enabled", "false"),
        ("browser.shell.checkDefaultBrowser", "false"),
        ("browser.startup.homepage_override.mstone", "\"ignore\""),
        ("datareporting.policy.dataSubmissionPolicyBypassNotification", "true"),
        ("toolkit.telemetry.reportingpolicy.firstRun", "false"),
    ]
    .iter()
    .map(|(name, value)| format!("user_pref(\"{name}\", {value});\n"))
    .collect()
}

/// The program a startup command starts, lower-cased so it compares with a process's image path.
pub fn run_program(command: &str) -> Option<String> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        // Unquoted paths may hold spaces, so the program runs up to its extension.
        None => {
            let lower = command.to_ascii_lowercase();
            match lower.find(".exe") {
                Some(end) => &command[..end + 4],
                None => command.split(' ').next()?,
            }
        }
    };
    (!program.is_empty()).then(|| program.to_lowercase().replace('/', r"\"))
}

/// The program a Store app's startup task starts, as its manifest names it: relative to the
/// folder of the app.
pub fn startup_task_program(manifest: &str, task: &str) -> Option<String> {
    let mut reader = Reader::from_str(manifest);
    let (mut app, mut extension) = (None, None);
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) | Event::Empty(tag) => match tag.local_name().as_ref() {
                "Application" => app = attribute(&tag, "Executable"),
                "Extension" => extension = attribute(&tag, "Executable"),
                "StartupTask" if attribute(&tag, "TaskId").as_deref() == Some(task) => return extension.or(app),
                _ => {}
            },
            Event::Eof => return None,
            _ => {}
        }
    }
}

fn attribute(tag: &BytesStart, name: &str) -> Option<String> {
    let attribute = tag.try_get_attribute(name).ok()??;
    Some(attribute.normalized_value(XmlVersion::Implicit1_0).ok()?.into_owned())
}

/// Whether a session with this name is a person signed in over Remote Desktop. A child session
/// connects through a listener of its own, which has a random name.
pub fn is_remote_desktop(station: &str) -> bool {
    station.to_ascii_lowercase().starts_with("rdp-tcp")
}

/// A process of the child session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    /// When it started, in any unit that grows. Tells apart two processes that got the same id.
    pub started: u64,
    /// The path of its program, lower-cased.
    pub image: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    SignIn,
    Agent,
    Other,
}

/// Tells what the sign-in started in the child session from what the agent did. It remembers
/// every process it was shown, since a launcher is often gone before its program turns up.
pub struct SignIn {
    programs: HashSet<String>,
    helper: u32,
    windows: String,
    met: HashMap<u32, (u64, Origin)>,
}

impl SignIn {
    /// `programs` are lower-cased paths, `helper` is the process that starts what the agent
    /// asks for, and `windows` is the folder of Windows.
    pub fn new(programs: HashSet<String>, helper: u32, windows: &str) -> Self {
        SignIn { programs, helper, windows: format!("{}\\", windows.to_lowercase()), met: HashMap::new() }
    }

    /// Lets a process the agent started run on. Its program does too from here on, because some
    /// programs start themselves anew through the shell, which leaves no trace of the agent.
    pub fn wanted(&mut self, process: &Process) {
        self.programs.remove(&process.image);
        self.met.insert(process.pid, (process.started, Origin::Agent));
    }

    /// The processes to end, each one after the process that started it.
    pub fn unwanted(&mut self, running: &[Process]) -> Vec<u32> {
        let mut running: Vec<&Process> = running.iter().collect();
        running.sort_by_key(|process| process.started);
        running.into_iter().filter(|process| self.origin(process) == Origin::SignIn).map(|process| process.pid).collect()
    }

    fn origin(&mut self, process: &Process) -> Origin {
        if let Some(&(started, origin)) = self.met.get(&process.pid)
            && started == process.started
        {
            return origin;
        }
        let parent = self.met.get(&process.parent).filter(|(started, _)| *started <= process.started).map(|&(_, origin)| origin);
        if process.parent == self.helper || parent == Some(Origin::Agent) {
            self.wanted(process);
            return Origin::Agent;
        }
        let from_sign_in = parent == Some(Origin::SignIn) || self.programs.contains(&process.image);
        let origin = if from_sign_in && !self.is_spared(&process.image) { Origin::SignIn } else { Origin::Other };
        self.met.insert(process.pid, (process.started, origin));
        origin
    }

    // Hardware vendors keep their tray programs in the driver store inside the Windows folder.
    fn is_spared(&self, image: &str) -> bool {
        let of_windows = image.strip_prefix(&self.windows).is_some_and(|rest| !rest.starts_with(r"system32\driverstore\"));
        of_windows || image.rsplit('\\').next().is_some_and(|name| name.starts_with("knightsight"))
    }
}

/// Whether a page starts with a scheme such as `https:` or `about:`. Firefox reads an argument
/// that starts with a dash as an option, and a scheme never does.
pub fn is_url(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once(':') else { return false };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
}

pub fn firefox_candidates(local_app_data: Option<&Path>, program_files: Option<&Path>) -> Vec<PathBuf> {
    [local_app_data, program_files].into_iter().flatten().map(|base| base.join("Mozilla Firefox").join("firefox.exe")).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Default for Size {
    fn default() -> Self {
        Size { width: 1280, height: 800 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Off to the right of every screen but still shown, because input sent inside the child
/// session only arrives while the host window is neither minimized nor hidden.
pub fn park(screens: Rect, size: Size) -> Rect {
    let right = screens.left + screens.width as i32;
    let bottom = screens.top + screens.height as i32;
    Rect { left: right, top: bottom - size.height as i32, width: size.width, height: size.height }
}

/// Where the window goes to be looked at: in the middle of `area`, with `frame` for its title bar
/// and borders around the session. The session shrinks in proportion where it does not fit.
pub fn fit(area: Rect, frame: Size, session: Size) -> Rect {
    let room = Size { width: area.width.saturating_sub(frame.width), height: area.height.saturating_sub(frame.height) };
    let full = Size { width: session.width.min(room.width), height: session.height.min(room.height) };
    let width = full.width.min(full.height * session.width / session.height);
    let height = full.height.min(full.width * session.height / session.width);
    let outer = Size { width: width + frame.width, height: height + frame.height };
    Rect {
        left: area.left + (area.width.saturating_sub(outer.width) / 2) as i32,
        top: area.top + (area.height.saturating_sub(outer.height) / 2) as i32,
        width: outer.width,
        height: outer.height,
    }
}

#[cfg(test)]
mod tests;
