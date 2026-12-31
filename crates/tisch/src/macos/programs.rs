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
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceDidActivateApplicationNotification, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSNotification, NSString, NSURL};

use crate::setup::{firefox_prefs, is_url};

/// How long a program may take to start. At the first start of a download the system checks it.
const START: Duration = Duration::from_secs(60);
/// How long the first window may take to open.
const WINDOW: Duration = Duration::from_secs(20);
/// How long the programs get to close by themselves.
const GRACE: Duration = Duration::from_secs(3);

struct Program {
    pid: i32,
    app: PathBuf,
    /// Held for as long as the program runs.
    #[allow(dead_code)]
    placing: Option<Placing>,
}

/// The programs started on the desk, in the order they last showed.
#[derive(Clone)]
pub struct Started {
    display: u32,
    all: Arc<Mutex<Vec<Program>>>,
}

fn running(pid: i32) -> Option<objc2::rc::Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).filter(|app| !app.isTerminated())
}

impl Started {
    pub fn on(display: u32) -> Started {
        Started { display, all: Arc::default() }
    }

    fn list(&self) -> MutexGuard<'_, Vec<Program>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets the person's program keep the front when one on the desk takes it. The main run loop
    /// hears of it.
    pub fn give_the_front_back(&self) {
        let started = self.clone();
        let persons = Mutex::new(macos::front_pid());
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| {
            let front = macos::front_pid();
            let mut persons = persons.lock().unwrap_or_else(PoisonError::into_inner);
            if started.has(front) {
                macos::activate(*persons);
            } else {
                *persons = front;
            }
        });
        unsafe { NSWorkspace::sharedWorkspace().notificationCenter().addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidActivateApplicationNotification), None, None, &changed) };
    }

    /// Ends every program and returns once they are gone.
    pub fn end(&self) {
        let pids: Vec<i32> = self.list().drain(..).map(|program| program.pid).collect();
        for app in pids.iter().filter_map(|&pid| running(pid)) {
            app.terminate();
        }
        let until = Instant::now() + GRACE;
        while pids.iter().any(|&pid| running(pid).is_some()) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        for app in pids.iter().filter_map(|&pid| running(pid)) {
            app.forceTerminate();
        }
    }

    fn place(&self, pid: i32) -> bool {
        macos::place(pid, macos::display_bounds(self.display))
    }

    fn open(&self, app: &Path, args: &[String]) -> Result<(), String> {
        let pid = launch(app, args)?;
        self.list().push(Program { pid, app: app.to_owned(), placing: None });
        let until = Instant::now() + WINDOW;
        while running(pid).is_some() && !self.place(pid) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        if running(pid).is_none() {
            // It handed over to the one that runs already.
            let other = self.list().iter().rev().find(|program| program.app == app && running(program.pid).is_some()).map(|program| program.pid);
            if let Some(other) = other {
                self.show(other);
            }
            return Ok(());
        }
        if let Some(program) = self.list().iter_mut().find(|program| program.pid == pid) {
            program.placing = Placing::watch(pid, self.display);
        }
        self.show(pid);
        self.place(pid);
        Ok(())
    }

    fn show(&self, pid: i32) {
        let mut all = self.list();
        all.retain(|program| running(program.pid).is_some());
        if let Some(at) = all.iter().position(|program| program.pid == pid) {
            let program = all.remove(at);
            all.push(program);
        }
        for app in all.iter().filter_map(|program| running(program.pid)) {
            if app.processIdentifier() == pid {
                app.unhide();
            } else {
                app.hide();
            }
        }
    }
}

impl Programs for Started {
    fn has(&self, pid: i32) -> bool {
        self.list().iter().any(|program| program.pid == pid)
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
        let next = self.list().iter().map(|program| program.pid).find(|&pid| running(pid).is_some());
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
