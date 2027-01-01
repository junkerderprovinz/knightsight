//! The programs on the desk. One shows at a time, as each fills the screen.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::NonNull;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use knightsight_desk::macos::{self, Placing, Programs};
use knightsight_desk::{Launch, Refusal};
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSNotification, NSString, NSURL};
use rustix::process::{Pid, Signal, kill_process, test_kill_process};

use crate::setup::{firefox_prefs, is_url};

/// How long a program may take to start. At the first start of a download the system checks it.
const START: Duration = Duration::from_secs(60);
/// How long the first window may take to open.
const WINDOW: Duration = Duration::from_secs(20);
/// How long a program may take to show or hide.
const SHOW: Duration = Duration::from_secs(5);
/// How long the programs get to close by themselves.
const GRACE: Duration = Duration::from_secs(3);

struct Program {
    pid: i32,
    app: PathBuf,
    /// Held for as long as the program runs.
    #[allow(dead_code)]
    placing: Option<Placing>,
}

/// The programs started on the desk.
#[derive(Clone)]
pub struct Started {
    display: u32,
    now: Arc<Mutex<Now>>,
}

#[derive(Default)]
struct Now {
    /// In the order they last showed.
    programs: Vec<Program>,
    /// The program the person works in.
    persons: i32,
    /// The one they worked in before.
    before: i32,
    /// A program is starting and may be in front before its process is known.
    starting: bool,
}

impl Now {
    fn has(&self, pid: i32) -> bool {
        self.programs.iter().any(|program| program.pid == pid)
    }

    /// Lets the person's program keep the front when one on the desk has taken it.
    fn front(&mut self) {
        let active = NSWorkspace::sharedWorkspace().frontmostApplication().map_or(0, |app| app.processIdentifier());
        if self.taken_by(macos::front_pid(), active) {
            macos::activate(self.persons);
        }
    }

    /// Whether the program in front is one on the desk. Any other becomes the person's.
    /// Accessibility names nobody while the front changes hands, and no notice follows once it
    /// does. The workspace's active program tells then, but it may be the login window.
    fn taken_by(&mut self, front: i32, active: i32) -> bool {
        if front == 0 {
            return self.has(active);
        }
        let taken = self.has(front);
        if !taken && !self.starting && front != self.persons {
            self.before = self.persons;
            self.persons = front;
        }
        taken
    }

    /// Takes in a program that may have been in front before it was known to belong here.
    fn add(&mut self, pid: i32, app: PathBuf) {
        self.programs.push(Program { pid, app, placing: None });
        if self.persons == pid {
            self.persons = self.before;
        }
        self.front();
    }
}

/// The process behind a number. A program that has ended already reports -1, and kill() takes that
/// for every process of the person.
fn process(pid: i32) -> Option<Pid> {
    if pid > 0 { Pid::from_raw(pid) } else { None }
}

/// Whether the process runs. The workspace drops a program from its list for a moment now and then
/// while it starts, so the kernel is asked.
fn runs(pid: i32) -> bool {
    process(pid).is_some_and(|pid| test_kill_process(pid).is_ok())
}

fn app(pid: i32) -> Option<Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
}

impl Started {
    pub fn on(display: u32) -> Started {
        Started { display, now: Arc::default() }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Watches which program has the front and which ones start. The main run loop hears of it.
    pub fn give_the_front_back(&self) {
        self.now().front();
        let started = self.clone();
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| started.now().front());
        let started = self.clone();
        let launched = RcBlock::new(move |_: NonNull<NSNotification>| {
            if started.now().starting {
                return;
            }
            if let Some(pid) = started.adopt() {
                let started = started.clone();
                thread::spawn(move || started.settle(pid, true));
            }
        });
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidActivateApplicationNotification), None, None, &changed);
            center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidLaunchApplicationNotification), None, None, &launched);
        }
    }

    /// Ends every program and returns once they are gone.
    pub fn end(&self) {
        let pids: Vec<i32> = self.now().programs.drain(..).map(|program| program.pid).collect();
        for app in pids.iter().filter_map(|&pid| app(pid)) {
            app.terminate();
        }
        let until = Instant::now() + GRACE;
        while pids.iter().any(|&pid| runs(pid)) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        for pid in pids.into_iter().filter_map(process) {
            let _ = kill_process(pid, Signal::KILL);
        }
    }

    fn place(&self, pid: i32) -> bool {
        macos::place(pid, macos::display_bounds(self.display))
    }

    fn open(&self, app: &Path, args: &[String], ours: bool) -> Result<(), String> {
        self.now().starting = true;
        let launched = launch(app, args);
        let mut now = self.now();
        now.starting = false;
        let pid = launched?;
        now.add(pid, app.to_owned());
        drop(now);
        self.settle(pid, ours);
        Ok(())
    }

    /// Takes in the desk's Firefox when it runs as a process the desk did not start. After an
    /// update it starts itself again, and one may be left from a desk that broke off.
    fn adopt(&self) -> Option<i32> {
        let app = find("Firefox")?;
        let running = Command::new("ps").args(["-axwwo", "pid=,args="]).output().ok()?;
        let pid = with_profile(&String::from_utf8_lossy(&running.stdout), &app, &profile_folder().ok()?)?;
        let mut now = self.now();
        if now.has(pid) {
            return None;
        }
        now.add(pid, app);
        Some(pid)
    }

    /// Waits for the program's first window, puts it on the desk and shows it. `ours` is the desk's
    /// own Firefox, which may come back as another process.
    fn settle(&self, mut pid: i32, ours: bool) {
        let app = self.now().programs.iter().find(|program| program.pid == pid).map(|program| program.app.clone()).unwrap_or_default();
        let until = Instant::now() + WINDOW;
        while !(runs(pid) && self.place(pid)) && Instant::now() < until {
            if !runs(pid) {
                // It handed over to the one that runs already.
                let other = self.now().programs.iter().rev().find(|program| program.app == app && runs(program.pid)).map(|program| program.pid);
                match other.or_else(|| if ours { self.adopt() } else { None }) {
                    Some(other) => pid = other,
                    None if ours => {}
                    None => return,
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        if let Some(program) = self.now().programs.iter_mut().find(|program| program.pid == pid && program.placing.is_none()) {
            program.placing = Placing::watch(pid, self.display);
        }
        self.show(pid);
        self.place(pid);
    }

    /// Shows one program and hides the others. A program started hidden hides only at the end of
    /// its start, whatever it was told before.
    fn show(&self, pid: i32) {
        let mut now = self.now();
        now.programs.retain(|program| runs(program.pid));
        now.programs.sort_by_key(|program| program.pid == pid);
        let pids: Vec<i32> = now.programs.iter().map(|program| program.pid).collect();
        drop(now);
        let until = Instant::now() + SHOW;
        loop {
            let mut settled = true;
            for &each in pids.iter().filter(|&&pid| runs(pid)) {
                let shows = each == pid;
                let app = app(each);
                if app.as_ref().is_some_and(|app| app.isFinishedLaunching() && app.isHidden() != shows) {
                    continue;
                }
                settled = false;
                if let Some(app) = app {
                    if shows { app.unhide() } else { app.hide() };
                }
            }
            if settled || Instant::now() > until {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        while !macos::surface(pid) && Instant::now() < until {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Programs for Started {
    fn has(&self, pid: i32) -> bool {
        self.now().has(pid)
    }

    fn start(&mut self, launch: &Launch) -> Result<String, Refusal> {
        match launch {
            Launch::Program { program, args } => {
                let app = find(program).ok_or_else(|| Refusal::new(format!("{program} is no app this Mac knows. The own desk opens apps by name, such as TextEdit, or by their path.")))?;
                self.open(&app, args, false).map_err(|err| Refusal::new(format!("{program}: {err}")))?;
                Ok(format!("Started {program}. Look once its window shows."))
            }
            Launch::Page { url } if !is_url(url) => Err(Refusal::new("A url needs its scheme, such as https:// or about:.")),
            Launch::Page { url } => {
                let cannot = |err: String| Refusal::new(format!("Firefox cannot start: {err}."));
                let app = find("Firefox").ok_or_else(|| cannot("it is not installed".to_owned()))?;
                let profile = profile().map_err(|err| cannot(err.to_string()))?;
                self.open(&app, &["-profile".into(), profile.display().to_string(), url.into()], true).map_err(cannot)?;
                Ok(format!("Opened {url} in the own desk's Firefox. Look once its window shows."))
            }
        }
    }

    fn next(&mut self) {
        let next = self.now().programs.iter().map(|program| program.pid).find(|&pid| runs(pid));
        if let Some(pid) = next {
            self.show(pid);
        }
    }
}

/// The desk's own Firefox profile, beside what KnightSight keeps for the person.
fn profile_folder() -> io::Result<PathBuf> {
    let home = env::home_dir().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no home folder"))?;
    Ok(home.join("Library/Application Support/KnightSight/desk/firefox"))
}

/// The process of this app that runs with the profile, out of a list of processes and their
/// arguments. Firefox's helpers lie deeper in the app.
fn with_profile(running: &str, app: &Path, profile: &Path) -> Option<i32> {
    let start = format!("{}/Contents/MacOS/firefox ", app.display());
    let given = format!("-profile {} ", profile.display());
    running.lines().filter_map(|line| line.trim_start().split_once(' ')).find(|(_, args)| args.starts_with(&start) && format!("{args} ").contains(&given)).and_then(|(pid, _)| pid.parse().ok())
}

/// Prepares the profile for the desk.
fn profile() -> io::Result<PathBuf> {
    let profile = profile_folder()?;
    fs::create_dir_all(&profile)?;
    fs::write(profile.join("user.js"), firefox_prefs())?;
    Ok(profile)
}

/// Starts an app hidden and behind the person's, and returns its process.
fn launch(app: &Path, args: &[String]) -> Result<i32, String> {
    let config = NSWorkspaceOpenConfiguration::configuration();
    config.setActivates(false);
    config.setHides(true);
    config.setAddsToRecentItems(false);
    config.setCreatesNewApplicationInstance(true);
    let args: Vec<_> = args.iter().map(|arg| NSString::from_str(arg)).collect();
    config.setArguments(&NSArray::from_retained_slice(&args));
    let (tell, told) = mpsc::channel();
    let done = RcBlock::new(move |app: *mut NSRunningApplication, error: *mut NSError| {
        let error = unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string());
        let _ = tell.send(unsafe { app.as_ref() }.map(|app| app.processIdentifier()).ok_or(error.unwrap_or_default()));
    });
    let url = NSURL::fileURLWithPath(&NSString::from_str(&app.display().to_string()));
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(&url, &config, Some(&done));
    told.recv_timeout(START).unwrap_or_else(|_| Err("it did not start within a minute".to_owned()))
}

/// The app meant by its name, its bundle identifier, its path or that of the program in it.
fn find(program: &str) -> Option<PathBuf> {
    let path = Path::new(program);
    if path.is_absolute() {
        return path.ancestors().find(|part| is_app(part)).map(Path::to_owned);
    }
    let home = env::home_dir().unwrap_or_default();
    let folders = [Path::new("/Applications"), Path::new("/Applications/Utilities"), Path::new("/System/Applications"), Path::new("/System/Applications/Utilities"), &home.join("Applications")];
    let name = format!("{}.app", program.strip_suffix(".app").unwrap_or(program));
    folders.into_iter().map(|folder| folder.join(&name)).find(|app| is_app(app)).or_else(|| {
        let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(program))?;
        Some(url.path()?.to_string().into())
    })
}

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "app") && path.join("Contents/Info.plist").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(programs: &[i32]) -> Now {
        Now { programs: programs.iter().map(|&pid| Program { pid, app: PathBuf::new(), placing: None }).collect(), ..Now::default() }
    }

    #[test]
    fn a_program_that_has_ended_already_stands_for_no_process() {
        assert_eq!(process(-1), None);
        assert!(!runs(-1));
    }

    #[test]
    fn the_persons_program_is_remembered_while_nobody_is_in_front() {
        let mut now = now(&[5]);
        assert!(!now.taken_by(7, 7));
        assert!(!now.taken_by(0, 9));
        assert!(now.taken_by(5, 5));
        assert_eq!(now.persons, 7);
    }

    #[test]
    fn a_program_on_the_desk_is_noticed_in_front_before_accessibility_names_it() {
        let mut now = now(&[5]);
        assert!(!now.taken_by(7, 7));
        assert!(now.taken_by(0, 5));
        assert_eq!(now.persons, 7);
    }

    #[test]
    fn a_program_taken_in_late_gives_the_front_back_to_the_persons() {
        let mut now = now(&[]);
        now.taken_by(7, 7);
        now.taken_by(5, 5);
        now.taken_by(5, 5);
        now.add(5, PathBuf::new());
        assert_eq!(now.persons, 7);
    }

    #[test]
    fn the_desks_firefox_is_told_from_the_persons_by_its_profile() {
        let (app, profile) = (Path::new("/Applications/Firefox.app"), Path::new("/Users/a b/desk/firefox"));
        let persons = "  12 /Applications/Firefox.app/Contents/MacOS/firefox\n  13 /Applications/Firefox.app/Contents/MacOS/firefox -profile /Users/a b/desk/firefox-2 x\n";
        assert_eq!(with_profile(persons, app, profile), None);
        let helper = "  14 /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -profile /Users/a b/desk/firefox x\n";
        let desks = format!("{persons}{helper}  15 /Applications/Firefox.app/Contents/MacOS/firefox -profile /Users/a b/desk/firefox file:///x\n");
        assert_eq!(with_profile(&desks, app, profile), Some(15));
    }
}
