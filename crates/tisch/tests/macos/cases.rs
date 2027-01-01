use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::panic;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use knightsight_desk::geometry::Rect;
use knightsight_desk::macos;
use knightsight_protocol::Reply;
use knightsight_tisch::{Desk, Ended};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventType, CGMouseButton};
use objc2_io_surface::{IOSurfaceLockOptions, IOSurfaceRef};
use serde_json::{Value, json};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    fn NSApplicationLoad() -> bool;
}

const RED: [u8; 3] = [0xCC, 0x33, 0x33];
const BLUE: [u8; 3] = [0x33, 0x33, 0xCC];

/// Runs the cases on a thread of their own, as the main thread serves the main queue.
pub fn run(only: Option<String>) {
    let cases: [(&str, fn()); 16] = [
        ("this_macos_can_run_the_desk", this_macos_can_run_the_desk),
        ("the_desk_is_a_screen_beside_the_persons", the_desk_is_a_screen_beside_the_persons),
        ("a_program_opens_on_the_desk_and_leaves_the_person_alone", a_program_opens_on_the_desk_and_leaves_the_person_alone),
        ("a_window_that_can_grow_fills_the_desk", a_window_that_can_grow_fills_the_desk),
        ("typing_needs_a_window", typing_needs_a_window),
        ("a_click_and_keys_reach_the_program_in_the_background", a_click_and_keys_reach_the_program_in_the_background),
        ("a_dialog_and_a_menu_take_clicks", a_dialog_and_a_menu_take_clicks),
        ("cmd_tab_goes_to_the_other_program", cmd_tab_goes_to_the_other_program),
        ("a_window_of_the_persons_takes_no_click", a_window_of_the_persons_takes_no_click),
        ("a_second_page_opens_in_the_same_firefox", a_second_page_opens_in_the_same_firefox),
        ("a_firefox_that_comes_back_as_another_process_stays_on_the_desk", a_firefox_that_comes_back_as_another_process_stays_on_the_desk),
        ("a_program_that_ends_at_once_leaves_the_desk_open", a_program_that_ends_at_once_leaves_the_desk_open),
        ("what_is_no_app_does_not_start", what_is_no_app_does_not_start),
        ("ending_the_desk_ends_its_programs_and_its_screen", ending_the_desk_ends_its_programs_and_its_screen),
        ("a_desk_whose_helper_dies_is_over", a_desk_whose_helper_dies_is_over),
        ("the_person_sees_the_desk_and_can_work_there", the_person_sees_the_desk_and_can_work_there),
    ];
    unsafe { NSApplicationLoad() };
    thread::spawn(move || {
        let mut failed = 0;
        for (name, case) in cases.into_iter().filter(|(name, _)| only.as_ref().is_none_or(|only| name.contains(only.as_str()))) {
            let began = Instant::now();
            let passed = panic::catch_unwind(case).is_ok();
            println!("test {name} ... {} after {:.1?}", if passed { "ok" } else { "FAILED" }, began.elapsed());
            failed += u32::from(!passed);
        }
        println!("test result: {failed} failed");
        process::exit(i32::from(failed > 0));
    });
    dispatch2::dispatch_main();
}

/// The target the shared desk is tested with, as a program and as an app.
fn target() -> &'static (PathBuf, PathBuf) {
    static BUILT: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    BUILT.get_or_init(|| {
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../desk/tests/macos/Target.swift");
        let program = env::temp_dir().join("KnightSightPerson");
        let app = env::temp_dir().join("KnightSightTarget.app");
        // macOS refuses to start a program written over one it has run before.
        let _ = fs::remove_dir_all(&app);
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/Info.plist"), INFO).unwrap();
        assert!(Command::new("swiftc").args(["-O", "-o"]).arg(&program).arg(source).status().expect("swiftc runs").success());
        fs::copy(&program, app.join("Contents/MacOS/KnightSightTarget")).unwrap();
        (program, app)
    })
}

const INFO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>KnightSightTarget</string>
<key>CFBundleIdentifier</key><string>io.github.junkerderprovinz.knightsight.target</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
"#;

/// The program the person works in, in front on their screen.
struct Person {
    child: Child,
    log: PathBuf,
}

impl Person {
    fn at(corner: (i32, i32)) -> Person {
        let log = env::temp_dir().join("KnightSightPerson.log");
        let _ = fs::remove_file(&log);
        let child = Command::new(&target().0).args(["Person", "3366cc", &corner.0.to_string(), &corner.1.to_string()]).arg(&log).spawn().unwrap();
        let person = Person { child, log };
        eventually("the person's program in front", || {
            macos::activate(person.child.id() as i32);
            person.is_in_front().then_some(())
        });
        person
    }

    fn is_in_front(&self) -> bool {
        macos::front_pid() == self.child.id() as i32
    }
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn output(program: &str, args: &[&str]) -> String {
    String::from_utf8_lossy(&Command::new(program).args(args).output().unwrap().stdout).trim().to_owned()
}

fn pointer() -> (i32, i32) {
    let at = CGEvent::location(CGEvent::new(None).as_deref());
    (at.x as i32, at.y as i32)
}

fn is_running(pid: &str) -> bool {
    Command::new("ps").args(["-p", pid]).output().unwrap().status.success()
}

/// The desk's screen, the only one of its size.
fn screen() -> Option<Rect> {
    macos::screens().into_iter().find(|screen| (screen.width, screen.height) == (1280, 800))
}

struct Open {
    desk: Desk,
    ended: Option<Ended>,
    folder: PathBuf,
}

impl Open {
    fn new() -> Open {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = env::temp_dir().join(format!("knightsight-own-desk-{}-{}", process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&folder).unwrap();
        eventually("the last screen to go", || screen().is_none().then_some(()));
        let (desk, ended) = Desk::open(&mut Command::new(env!("CARGO_BIN_EXE_knightsight-desk-helper"))).expect("the desk opens");
        Open { desk, ended: Some(ended), folder }
    }

    fn ask(&self, request: Value) -> Reply {
        self.desk.relay(&request.to_string())
    }

    fn done(&self, request: Value) -> String {
        let reply = self.ask(request);
        assert!(reply.ok, "{:?}", reply.error);
        reply.message.unwrap_or_default()
    }

    fn area(&self) -> Rect {
        screen().expect("the desk's screen")
    }

    /// Starts the target there and waits until its window shows its colour.
    fn window(&self, title: &str, colour: &str) -> PathBuf {
        let log = self.folder.join(title);
        self.done(json!({ "cmd": "start", "program": target().1, "args": [title, colour, "150", "150", log] }));
        eventually(&format!("the window of {title}"), || (self.look().1.title.as_deref() == Some("Own desk") && self.find("Go").is_some()).then_some(()));
        log
    }

    fn page(&self, colour: &str) {
        let page = self.folder.join(format!("{colour}.html"));
        fs::write(&page, format!("<body bgcolor=#{colour}>")).unwrap();
        self.done(json!({ "cmd": "start", "url": format!("file://{}", page.display()) }));
    }

    fn look(&self) -> (image::RgbImage, Reply) {
        let reply = self.ask(json!({ "cmd": "look" }));
        assert!(reply.ok, "{:?}", reply.error);
        let png = STANDARD.decode(reply.image.as_deref().unwrap()).unwrap();
        (image::load_from_memory(&png).unwrap().to_rgb8(), reply)
    }

    /// The middle of the control with this name.
    fn find(&self, name: &str) -> Option<(f64, f64)> {
        let (_, reply) = self.look();
        reply.elements.iter().find(|e| e.name == name).map(|e| (f64::from(e.x) + f64::from(e.width) / 2.0, f64::from(e.y) + f64::from(e.height) / 2.0))
    }

    fn click(&self, name: &str) {
        let (x, y) = eventually(name, || self.find(name));
        assert_eq!(self.done(json!({ "cmd": "click", "x": x, "y": y })), "Clicked.");
    }

    fn shows(&self, x: u32, y: u32, colour: [u8; 3]) {
        eventually(&format!("{colour:?} at {x}, {y}"), || near(self.look().0.get_pixel(x, y).0, colour).then_some(()));
    }

    fn wait(&mut self) {
        self.ended.take().unwrap().wait();
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        if thread::panicking()
            && let Some(folder) = env::var_os("PICTURES")
        {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let reply = self.ask(json!({ "cmd": "look" }));
            if let Some(png) = reply.image.and_then(|image| STANDARD.decode(image).ok()) {
                let _ = fs::write(Path::new(&folder).join(format!("failed-{}.png", COUNT.fetch_add(1, Ordering::Relaxed))), png);
            }
            for log in fs::read_dir(&self.folder).into_iter().flatten().flatten().filter(|entry| entry.path().extension().is_none()) {
                println!("{:?}: {:?}", log.path(), lines(&log.path()));
            }
        }
        self.desk.end();
        if let Some(ended) = self.ended.take() {
            ended.wait();
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Colours go through the screen's profile on their way into a picture.
fn near(one: [u8; 3], other: [u8; 3]) -> bool {
    one.iter().zip(other).all(|(a, b)| a.abs_diff(b) < 48)
}

fn eventually<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(value) = found() {
            return value;
        }
        assert!(Instant::now() < until, "gave up waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

fn lines(log: &Path) -> Vec<String> {
    // A typed Return is a carriage return, which `lines` would swallow.
    fs::read_to_string(log).unwrap_or_default().split('\n').filter_map(|line| line.split_once(' ')).map(|(_, line)| line.to_owned()).collect()
}

fn heard(log: &Path, wanted: &str) {
    eventually(&format!("{wanted:?} in {log:?}"), || lines(log).iter().any(|line| line == wanted).then_some(()));
}

/// Where a click lands may be off by one, as the title bar's height depends on the system.
fn clicked(log: &Path, kind: &str, (x, y): (i32, i32)) {
    let lands = |line: &String| {
        let at = line.strip_prefix(kind)?.trim().split_once(' ')?;
        let near = |text: &str, wanted: i32| text.parse::<i32>().is_ok_and(|is| is.abs_diff(wanted) <= 1);
        (near(at.0, x) && near(at.1, y)).then_some(())
    };
    eventually(&format!("a {kind} at {x}, {y} in {log:?}"), || lines(log).iter().find_map(lands));
}

fn typed(log: &Path, wanted: &str) {
    eventually(&format!("{wanted:?} typed in {log:?}"), || lines(log).iter().filter_map(|line| line.strip_prefix("key ")).collect::<String>().contains(wanted).then_some(()));
}

fn this_macos_can_run_the_desk() {
    assert!(Desk::is_supported());
}

fn the_desk_is_a_screen_beside_the_persons() {
    let before = macos::screens().len();
    let open = Open::new();
    let area = open.area();
    let others: Vec<Rect> = macos::screens().into_iter().filter(|screen| *screen != area).collect();
    assert_eq!(others.len(), before);
    assert!(others.iter().all(|screen| screen.intersect(area).is_empty()), "{area:?} lies beside {others:?}");
    let (picture, reply) = open.look();
    assert_eq!(picture.dimensions(), (1280, 800));
    assert_eq!(reply.title.as_deref(), Some("Own desk"));
}

fn a_program_opens_on_the_desk_and_leaves_the_person_alone() {
    let person = Person::at((100, 100));
    let before = pointer();
    let open = Open::new();
    let log = open.window("Red", "cc3333");
    // A window of a fixed size sits in the middle.
    open.shows(640, 320, RED);
    open.click("Go");
    heard(&log, "pressed Go");
    open.done(json!({ "cmd": "type", "text": "hi" }));
    typed(&log, "hi");
    assert!(person.is_in_front(), "the person's program stays in front");
    assert_eq!(pointer(), before, "the pointer stays where it is");
    assert!(lines(&person.log).is_empty(), "the person's program heard {:?}", lines(&person.log));
}

fn a_window_that_can_grow_fills_the_desk() {
    let open = Open::new();
    open.done(json!({ "cmd": "start", "program": "TextEdit" }));
    let area = open.area();
    let window = eventually("TextEdit's window", || macos::open_windows().into_iter().find(|w| area.contains(w.bounds.x, w.bounds.y) && w.bounds.width == area.width));
    assert_eq!(window.bounds.bottom(), area.bottom());
}

fn typing_needs_a_window() {
    let open = Open::new();
    assert_eq!(open.ask(json!({ "cmd": "type", "text": "x" })).error.as_deref(), Some("No window is open on the own desk yet. Start a program first."));
}

fn a_click_and_keys_reach_the_program_in_the_background() {
    let _person = Person::at((100, 100));
    let open = Open::new();
    let log = open.window("Red", "cc3333");
    let (x, y) = open.find("Go").unwrap();
    // The band lies left of the buttons, and Go in its middle at 350, 25 of the content.
    open.done(json!({ "cmd": "click", "x": x - 250.0, "y": y + 25.0 }));
    clicked(&log, "click", (100, 50));
    open.done(json!({ "cmd": "click", "x": x - 250.0, "y": y + 25.0, "right": true }));
    clicked(&log, "right click", (100, 50));
    open.done(json!({ "cmd": "key", "keys": "esc" }));
    open.done(json!({ "cmd": "type", "text": "ab\ncd" }));
    typed(&log, "ab\rcd");
    open.done(json!({ "cmd": "key", "keys": "cmd+a" }));
    heard(&log, "key a cmd");
}

fn a_dialog_and_a_menu_take_clicks() {
    let person = Person::at((100, 100));
    let open = Open::new();
    let log = open.window("Red", "cc3333");
    for (opener, choice) in [("More", "Green"), ("Pop", "Violet")] {
        open.click(opener);
        open.click(choice);
        heard(&log, &format!("chose {choice}"));
    }
    open.click("Ask");
    heard(&log, "pressed Ask");
    open.click("OK");
    eventually("the dialog to close", || open.find("OK").is_none().then_some(()));
    open.click("Go");
    heard(&log, "pressed Go");
    assert!(person.is_in_front(), "the person's program stays in front");
}

fn cmd_tab_goes_to_the_other_program() {
    let open = Open::new();
    let red = open.window("Red", "cc3333");
    open.shows(640, 320, RED);
    let blue = open.window("Blue", "3333cc");
    open.shows(640, 320, BLUE);
    open.done(json!({ "cmd": "type", "text": "b" }));
    typed(&blue, "b");
    open.done(json!({ "cmd": "key", "keys": "cmd+tab" }));
    open.shows(640, 320, RED);
    open.done(json!({ "cmd": "type", "text": "r" }));
    typed(&red, "r");
}

fn a_window_of_the_persons_takes_no_click() {
    let open = Open::new();
    let area = open.area();
    let person = Person::at((area.x + 200, area.y + 200));
    let refused = open.ask(json!({ "cmd": "click", "x": 300, "y": 280 }));
    assert_eq!(refused.error.as_deref(), Some("No program of the own desk lies at this point."));
    assert!(open.ask(json!({ "cmd": "type", "text": "x" })).error.is_some());
    assert!(lines(&person.log).is_empty());
}

fn a_second_page_opens_in_the_same_firefox() {
    let person = Person::at((100, 100));
    let open = Open::new();
    open.page("cc3333");
    open.shows(640, 500, RED);
    open.page("3333cc");
    open.shows(640, 500, BLUE);
    assert!(person.is_in_front(), "the person's program stays in front");
}

/// Firefox starts itself again like this after an update.
fn a_firefox_that_comes_back_as_another_process_stays_on_the_desk() {
    let person = Person::at((100, 100));
    let open = Open::new();
    open.page("cc3333");
    open.shows(640, 500, RED);
    let profile = env::home_dir().unwrap().join("Library/Application Support/KnightSight/desk/firefox");
    let first = output("pgrep", &["-f", &format!("firefox -profile {}", profile.display())]);
    assert!(Command::new("kill").arg(&first).status().unwrap().success());
    eventually("the first Firefox to end", || (!is_running(&first)).then_some(()));
    let page = open.folder.join("3333cc.html");
    fs::write(&page, "<body bgcolor=#3333cc>").unwrap();
    assert!(Command::new("open").args(["-n", "-a", "Firefox", "--args", "-profile"]).args([&profile, &page]).status().unwrap().success());
    open.shows(640, 500, BLUE);
    eventually("the person's program in front", || person.is_in_front().then_some(()));
}

fn a_program_that_ends_at_once_leaves_the_desk_open() {
    let open = Open::new();
    let app = open.folder.join("Brief.app");
    let program = app.join("Contents/MacOS/KnightSightTarget");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(app.join("Contents/Info.plist"), INFO).unwrap();
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    for _ in 0..5 {
        open.ask(json!({ "cmd": "start", "program": app }));
    }
    open.look();
}

fn what_is_no_app_does_not_start() {
    let open = Open::new();
    let refused = open.ask(json!({ "cmd": "start", "program": "/bin/ls" }));
    assert_eq!(refused.error.as_deref(), Some("/bin/ls is no app this Mac knows. The own desk opens apps by name, such as TextEdit, or by their path."));
}

fn ending_the_desk_ends_its_programs_and_its_screen() {
    let mut open = Open::new();
    open.window("Red", "cc3333");
    let pid = output("pgrep", &["-n", "KnightSightTarg"]);
    assert!(is_running(&pid));
    open.desk.end();
    open.wait();
    assert!(!is_running(&pid));
    eventually("the screen to go", || screen().is_none().then_some(()));
    let reply = open.ask(json!({ "cmd": "look" }));
    assert_eq!(reply.error.as_deref(), Some("The own desk is not running any more. Ask the person to open it again in KnightSight."));
}

fn a_desk_whose_helper_dies_is_over() {
    let mut open = Open::new();
    let helper = output("pgrep", &["-n", "-P", &process::id().to_string()]);
    assert!(Command::new("kill").args(["-KILL", &helper]).status().unwrap().success());
    open.wait();
    eventually("the screen to go", || screen().is_none().then_some(()));
}

fn the_person_sees_the_desk_and_can_work_there() {
    let person = Person::at((100, 100));
    let open = Open::new();
    let (show, shown) = mpsc::channel();
    let view = open.desk.view(move |surface| {
        let _ = show.send(pixel(surface, 640, 320));
    });
    assert_eq!((view.size().width, view.size().height), (1280, 800));
    let log = open.window("Red", "cc3333");
    eventually("red in the view", || shown.try_iter().any(|colour| near(colour, RED)).then_some(()));
    let click = |at: (i32, i32)| {
        for kind in [CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
            view.pass(&CGEvent::new_mouse_event(None, kind, CGPoint::new(0.0, 0.0), CGMouseButton::Left).unwrap(), Some(at));
        }
    };
    let (x, y) = open.find("Go").unwrap();
    click((x as i32 - 250, y as i32 + 25));
    clicked(&log, "click", (100, 50));
    for name in ["More", "Green"] {
        let (x, y) = eventually(name, || open.find(name));
        click((x as i32, y as i32));
    }
    heard(&log, "chose Green");
    for down in [true, false] {
        view.pass(&CGEvent::new_keyboard_event(None, 0, down).unwrap(), None);
    }
    typed(&log, "a");
    assert!(person.is_in_front(), "the person's program stays in front");
}

fn pixel(surface: &IOSurfaceRef, x: usize, y: usize) -> [u8; 3] {
    let mut seed = 0;
    unsafe { surface.lock(IOSurfaceLockOptions::ReadOnly, &mut seed) };
    let at = surface.base_address().as_ptr().cast::<u8>().wrapping_add(y * surface.bytes_per_row() + x * 4);
    let [b, g, r, _] = unsafe { at.cast::<[u8; 4]>().read() };
    unsafe { surface.unlock(IOSurfaceLockOptions::ReadOnly, &mut seed) };
    [r, g, b]
}
