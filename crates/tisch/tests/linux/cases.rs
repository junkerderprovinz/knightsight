use std::env;
use std::fs;
use std::panic;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use knightsight_protocol::Reply;
use knightsight_tisch::{Desk, Ended};
use serde_json::{Value, json};
use x11rb::protocol::xproto::ConnectionExt as _;

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

pub fn run(only: Option<&str>) {
    let cases: [(&str, fn()); 16] = [
        ("a_program_fills_the_desk", a_program_fills_the_desk),
        ("clicks_and_keys_reach_the_program", clicks_and_keys_reach_the_program),
        ("typing_needs_no_click_first", typing_needs_no_click_first),
        ("an_action_does_not_wait_for_a_pause_in_the_input", an_action_does_not_wait_for_a_pause_in_the_input),
        ("a_window_of_a_fixed_size_keeps_it_and_sits_in_the_middle", a_window_of_a_fixed_size_keeps_it_and_sits_in_the_middle),
        ("alt_tab_goes_to_the_other_program_and_alt_f4_closes_it", alt_tab_goes_to_the_other_program_and_alt_f4_closes_it),
        ("programs_there_see_nothing_of_the_persons_session", programs_there_see_nothing_of_the_persons_session),
        ("a_stranger_without_the_key_gets_no_connection", a_stranger_without_the_key_gets_no_connection),
        ("ending_the_desk_ends_its_programs", ending_the_desk_ends_its_programs),
        ("a_desk_whose_helper_dies_is_over", a_desk_whose_helper_dies_is_over),
        ("a_look_names_the_controls_of_a_gtk_program", a_look_names_the_controls_of_a_gtk_program),
        ("a_second_page_opens_in_the_same_firefox", a_second_page_opens_in_the_same_firefox),
        ("the_person_sees_what_changes_on_the_desk", the_person_sees_what_changes_on_the_desk),
        ("the_person_can_click_and_type_there", the_person_can_click_and_type_there),
        ("the_desk_takes_over_the_persons_keyboard_layout", the_desk_takes_over_the_persons_keyboard_layout),
        ("a_view_is_over_with_the_desk", a_view_is_over_with_the_desk),
    ];
    let mut failed = 0;
    for (name, case) in cases.into_iter().filter(|(name, _)| only.is_none_or(|only| name.contains(only))) {
        let passed = panic::catch_unwind(case).is_ok();
        println!("test {name} ... {}", if passed { "ok" } else { "FAILED" });
        failed += u32::from(!passed);
    }
    assert_eq!(failed, 0, "cases failed");
}

struct Open {
    desk: Desk,
    ended: Option<Ended>,
    folder: PathBuf,
}

impl Open {
    fn new() -> Open {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = env::temp_dir().join(format!("knightsight-own-desk-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&folder).unwrap();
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

    /// Starts the test window and waits until it says it has the keyboard.
    fn window(&self, title: &str, colour: &str, more: &[&str]) -> PathBuf {
        let log = self.folder.join(title);
        let program = env::current_exe().unwrap();
        let mut args = vec!["window", title, colour, log.to_str().unwrap()];
        args.extend(more);
        self.done(json!({ "cmd": "start", "program": program, "args": args }));
        heard(&log, "focus");
        log
    }

    /// Opens a page in one colour. Firefox leaves a `data:` address from outside empty.
    fn page(&self, colour: &str) {
        let page = self.folder.join(format!("{colour}.html"));
        fs::write(&page, format!("<body bgcolor={colour}>")).unwrap();
        self.done(json!({ "cmd": "start", "url": format!("file://{}", page.display()) }));
    }

    fn look(&self) -> (image::RgbImage, Reply) {
        let reply = self.ask(json!({ "cmd": "look" }));
        assert!(reply.ok, "{:?}", reply.error);
        let png = STANDARD.decode(reply.image.as_deref().unwrap()).unwrap();
        (image::load_from_memory(&png).unwrap().to_rgb8(), reply)
    }

    fn shows(&self, x: u32, y: u32, colour: [u8; 3]) {
        eventually(&format!("{colour:?} at {x}, {y}"), || (self.look().0.get_pixel(x, y).0 == colour).then_some(()));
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
            let _ = self.look().0.save(Path::new(&folder).join("failed.png"));
        }
        self.desk.end();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn eventually<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    // Firefox takes long over its very first start on a machine.
    let until = Instant::now() + Duration::from_secs(90);
    loop {
        if let Some(value) = found() {
            return value;
        }
        assert!(Instant::now() < until, "gave up waiting for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn lines(log: &Path) -> Vec<String> {
    fs::read_to_string(log).unwrap_or_default().lines().map(str::to_owned).collect()
}

fn heard(log: &Path, wanted: &str) {
    eventually(&format!("{wanted:?} in {log:?}"), || lines(log).iter().any(|line| line == wanted).then_some(()));
}

fn told(log: &Path, about: &str) -> String {
    eventually(about, || lines(log).iter().find_map(|line| line.strip_prefix(about).map(|rest| rest.trim().to_owned())))
}

fn is_running(pid: &str) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z "))
}

fn a_program_fills_the_desk() {
    let open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    heard(&log, "size 1280 800");
    open.shows(2, 2, RED);
    open.shows(1277, 797, RED);
    let (picture, reply) = open.look();
    assert_eq!(picture.dimensions(), (1280, 800));
    assert_eq!(reply.title.as_deref(), Some("Own desk"));
}

fn clicks_and_keys_reach_the_program() {
    let open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    assert_eq!(open.done(json!({ "cmd": "click", "x": 640, "y": 300 })), "Clicked.");
    heard(&log, "click 640 300");
    assert_eq!(open.done(json!({ "cmd": "type", "text": "hi" })), "Typed.");
    heard(&log, "key 68");
    heard(&log, "key 69");
}

fn typing_needs_no_click_first() {
    let open = Open::new();
    assert_eq!(open.ask(json!({ "cmd": "type", "text": "x" })).error.as_deref(), Some("No window is open on the own desk yet. Start a program first."));
    let log = open.window("red", "ff0000", &[]);
    open.done(json!({ "cmd": "key", "keys": "enter" }));
    heard(&log, "key ff0d");
}

fn an_action_does_not_wait_for_a_pause_in_the_input() {
    let open = Open::new();
    open.window("red", "ff0000", &[]);
    open.done(json!({ "cmd": "click", "x": 10, "y": 10 }));
    let before = Instant::now();
    open.done(json!({ "cmd": "click", "x": 20, "y": 20 }));
    assert!(before.elapsed() < Duration::from_millis(900), "the click took {:?}", before.elapsed());
}

fn a_window_of_a_fixed_size_keeps_it_and_sits_in_the_middle() {
    let open = Open::new();
    open.window("blue", "0000ff", &["fixed"]);
    open.shows(640, 400, BLUE);
    open.shows(492, 302, BLUE);
    let (picture, _) = open.look();
    assert_ne!(picture.get_pixel(480, 400).0, BLUE);
    assert_ne!(picture.get_pixel(640, 290).0, BLUE);
}

fn alt_tab_goes_to_the_other_program_and_alt_f4_closes_it() {
    let open = Open::new();
    let red = open.window("red", "ff0000", &[]);
    let blue = open.window("blue", "0000ff", &[]);
    open.shows(640, 400, BLUE);
    open.done(json!({ "cmd": "key", "keys": "alt+tab" }));
    open.shows(640, 400, RED);
    open.done(json!({ "cmd": "type", "text": "r" }));
    heard(&red, "key 72");
    open.done(json!({ "cmd": "key", "keys": "alt+f4" }));
    heard(&red, "closed");
    open.shows(640, 400, BLUE);
    open.done(json!({ "cmd": "type", "text": "b" }));
    heard(&blue, "key 62");
}

fn programs_there_see_nothing_of_the_persons_session() {
    let open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    assert_ne!(told(&log, "display "), env::var("DISPLAY").unwrap_or_default());
    assert_eq!(told(&log, "wayland "), "[]");
    let bus = told(&log, "bus ");
    assert!(!bus.is_empty());
    assert_ne!(bus, env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default());
}

fn a_stranger_without_the_key_gets_no_connection() {
    let open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    let display = told(&log, "display ");
    // The person's own key file knows nothing of the desk.
    assert!(x11rb::connect(Some(&display)).is_err());
}

fn ending_the_desk_ends_its_programs() {
    let mut open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    let pid = told(&log, "pid ");
    assert!(is_running(&pid));
    open.desk.end();
    open.wait();
    eventually("the program to end", || (!is_running(&pid)).then_some(()));
    let reply = open.ask(json!({ "cmd": "look" }));
    assert_eq!(reply.error.as_deref(), Some("The own desk is not running any more. Ask the person to open it again in KnightSight."));
}

fn a_desk_whose_helper_dies_is_over() {
    let mut open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    let pid = told(&log, "pid ");
    let helper = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let helper = helper[helper.rfind(')').unwrap() + 2..].split_whitespace().nth(1).unwrap().to_owned();
    assert!(Command::new("kill").args(["-KILL", &helper]).status().unwrap().success());
    open.wait();
    eventually("the program to end", || (!is_running(&pid)).then_some(()));
}

fn a_look_names_the_controls_of_a_gtk_program() {
    let open = Open::new();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../desk/tests/gtk_window.py");
    open.done(json!({ "cmd": "start", "program": "python3", "args": [script] }));
    eventually("the button", || {
        let (_, reply) = open.look();
        reply.elements.iter().any(|e| e.role == "button" && e.name == "Press me").then_some(())
    });
}

fn a_second_page_opens_in_the_same_firefox() {
    let open = Open::new();
    open.page("ff0000");
    open.shows(640, 500, RED);
    open.page("0000ff");
    open.shows(640, 500, BLUE);
}

fn the_person_sees_what_changes_on_the_desk() {
    let open = Open::new();
    let mut view = open.desk.view().unwrap();
    assert_eq!((view.size().width, view.size().height), (1280, 800));
    let at_first = view.frame(Duration::from_secs(5)).expect("the first look brings a picture");
    assert_eq!(at_first.len(), 1280 * 800 * 4);
    assert_eq!(view.frame(Duration::from_millis(300)), None);
    open.window("red", "ff0000", &[]);
    let middle = (400 * 1280 + 640) * 4;
    eventually("red in the view", || view.frame(Duration::from_millis(100)).filter(|frame| frame[middle..middle + 3] == [0, 0, 255]));
}

fn the_person_can_click_and_type_there() {
    let open = Open::new();
    let log = open.window("red", "ff0000", &[]);
    let view = open.desk.view().unwrap();
    view.point(320, 200);
    view.button(1, true);
    view.button(1, false);
    heard(&log, "click 320 200");
    // Keycode 38 is the A key on every PC keyboard.
    view.key(38, true);
    view.key(38, false);
    heard(&log, "key 61");
}

fn the_desk_takes_over_the_persons_keyboard_layout() {
    let (persons, _) = x11rb::connect(None).unwrap();
    let before = persons.get_keyboard_mapping(47, 1).unwrap().reply().unwrap();
    let mut german = before.keysyms.clone();
    german[0] = 0xf6;
    persons.change_keyboard_mapping(1, 47, before.keysyms_per_keycode, &german).unwrap().check().unwrap();
    let open = Open::new();
    persons.change_keyboard_mapping(1, 47, before.keysyms_per_keycode, &before.keysyms).unwrap().check().unwrap();
    let log = open.window("red", "ff0000", &[]);
    let view = open.desk.view().unwrap();
    view.key(47, true);
    view.key(47, false);
    heard(&log, "key f6");
}

fn a_view_is_over_with_the_desk() {
    let mut open = Open::new();
    let mut view = open.desk.view().unwrap();
    open.desk.end();
    open.wait();
    view.frame(Duration::from_millis(100));
    assert!(view.is_over());
}
