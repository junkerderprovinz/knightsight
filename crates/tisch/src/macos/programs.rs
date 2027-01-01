//! The programs on the desk. One shows at a time, as each fills the screen.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use knightsight_desk::macos::{self, Placing, Programs};
use knightsight_desk::{Launch, Refusal};
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceDidActivateApplicationNotification, NSWorkspaceOpenConfiguration};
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
    /// A program is starting and may be in front before its process is known.
    starting: bool,
}

impl Now {
    fn has(&self, pid: i32) -> bool {
        self.programs.iter().any(|program| program.pid == pid)
    }

    /// Lets the person's program keep the front when one on the desk has taken it.
    fn front(&mut self) {
        let front = macos::front_pid();
        if self.has(front) {
            macos::activate(self.persons);
        } else if !self.starting {
            self.persons = front;
        }
    }
}

/// Whether the process runs. The workspace drops a program from its list for a moment now and then
/// while it starts, so the kernel is asked.
fn runs(pid: i32) -> bool {
    Pid::from_raw(pid).is_some_and(|pid| test_kill_process(pid).is_ok())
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

    /// Watches which program has the front. The main run loop hears of it.
    pub fn give_the_front_back(&self) {
        self.now().front();
        let started = self.clone();
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| started.now().front());
        unsafe { NSWorkspace::sharedWorkspace().notificationCenter().addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidActivateApplicationNotification), None, None, &changed) };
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
        for pid in pids.into_iter().filter_map(Pid::from_raw) {
            let _ = kill_process(pid, Signal::KILL);
        }
    }

    fn place(&self, pid: i32) -> bool {
        macos::place(pid, macos::display_bounds(self.display))
    }

    fn open(&self, app: &Path, args: &[String]) -> Result<(), String> {
        self.now().starting = true;
        let launched = launch(app, args);
        let mut now = self.now();
        now.starting = false;
        let pid = launched?;
        now.programs.push(Program { pid, app: app.to_owned(), placing: None });
        now.front();
        drop(now);
        let until = Instant::now() + WINDOW;
        while runs(pid) && !self.place(pid) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        if !runs(pid) {
            // It handed over to the one that runs already.
            let other = self.now().programs.iter().rev().find(|program| program.app == app && runs(program.pid)).map(|program| program.pid);
            if let Some(other) = other {
                self.show(other);
            }
            return Ok(());
        }
        if let Some(program) = self.now().programs.iter_mut().find(|program| program.pid == pid) {
            program.placing = Placing::watch(pid, self.display);
        }
        self.show(pid);
        self.place(pid);
        Ok(())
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
                self.open(&app, args).map_err(|err| Refusal::new(format!("{program}: {err}")))?;
                Ok(format!("Started {program}. Look once its window shows."))
            }
            Launch::Page { url } if !is_url(url) => Err(Refusal::new("A url needs its scheme, such as https:// or about:.")),
            Launch::Page { url } => {
                let cannot = |err: String| Refusal::new(format!("Firefox cannot start: {err}."));
                let app = find("Firefox").ok_or_else(|| cannot("it is not installed".to_owned()))?;
                let profile = profile().map_err(|err| cannot(err.to_string()))?;
                self.open(&app, &["-profile".into(), profile.display().to_string(), url.into()]).map_err(cannot)?;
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
fn profile() -> io::Result<PathBuf> {
    let home = env::home_dir().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no home folder"))?;
    let profile = home.join("Library/Application Support/KnightSight/desk/firefox");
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
