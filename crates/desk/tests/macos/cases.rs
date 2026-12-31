use std::env;
use std::fs;
use std::panic;
use std::path::PathBuf;
use std::process::{self, Child, Command};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use knightsight_desk::geometry::Rect;
use knightsight_desk::macos::{self, MacDesk};
use knightsight_desk::{Action, Desk};
use objc2_core_graphics::{CGEvent, CGEventTapLocation};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    fn NSApplicationLoad() -> bool;
}

/// Runs every case on a thread of its own and ends the process with the verdict. The main
/// thread serves the main queue meanwhile, where the desk asks for the keyboard layout.
pub fn run() {
    // The window server tells which window lies at a point only to a process it knows as an
    // app, as the panel always is.
    unsafe { NSApplicationLoad() };
    thread::spawn(|| {
        let mut failed = 0;
        for (name, case) in CASES {
            let passed = panic::catch_unwind(case).is_ok();
            println!("test {name} ... {}", if passed { "ok" } else { "FAILED" });
            failed += usize::from(!passed);
        }
        println!("test result: {} passed; {failed} failed", CASES.len() - failed);
        process::exit(i32::from(failed > 0));
    });
    dispatch2::dispatch_main();
}

const CASES: &[(&str, fn())] = &[
    ("the_tests_may_record_the_screen_and_send_input", the_tests_may_record_the_screen_and_send_input),
    ("an_open_window_is_offered_with_its_title_and_place", an_open_window_is_offered_with_its_title_and_place),
    ("a_look_pictures_the_window_and_names_its_button", a_look_pictures_the_window_and_names_its_button),
    ("a_click_on_a_covered_button_presses_it_in_the_background", a_click_on_a_covered_button_presses_it_in_the_background),
    ("a_foreground_click_on_a_button_is_a_real_one", a_foreground_click_on_a_button_is_a_real_one),
    ("a_click_into_text_is_a_real_one", a_click_into_text_is_a_real_one),
    ("a_button_that_opens_a_dialog_is_pressed_once_and_the_dialog_guards_the_window", a_button_that_opens_a_dialog_is_pressed_once_and_the_dialog_guards_the_window),
    ("a_choice_in_a_menu_gives_the_front_back", a_choice_in_a_menu_gives_the_front_back),
    ("a_menu_the_person_closes_gives_the_front_back", a_menu_the_person_closes_gives_the_front_back),
    ("the_front_stays_with_an_app_the_person_moved_on_to", the_front_stays_with_an_app_the_person_moved_on_to),
    ("a_share_that_ended_leaves_the_front_alone", a_share_that_ended_leaves_the_front_alone),
    ("typed_text_reaches_the_window_in_the_background", typed_text_reaches_the_window_in_the_background),
    ("a_shortcut_with_cmd_reaches_the_window", a_shortcut_with_cmd_reaches_the_window),
    ("a_region_pictures_what_shows_there", a_region_pictures_what_shows_there),
    ("a_closed_window_ends_the_share", a_closed_window_ends_the_share),
];

/// The target, built once from its Swift source.
fn program() -> &'static PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/macos/Target.swift");
        let program = env::temp_dir().join("knightsight-desk-target");
        let built = Command::new("swiftc").arg("-O").arg("-o").arg(&program).arg(&source).status().expect("swiftc runs");
        assert!(built.success(), "the target builds");
        program
    })
}

fn wait_for<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(Instant::now() < give_up, "waited in vain for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

struct Target {
    child: Child,
    title: String,
    log: PathBuf,
    handle: isize,
}

impl Target {
    /// A window with its top left corner at this spot, its red band over a text view and the
    /// controls in the band.
    fn open(title: &str, corner: (i32, i32)) -> Target {
        let log = env::temp_dir().join(format!("{title}.log"));
        let _ = fs::remove_file(&log);
        let child = Command::new(program()).args([title, "cc3333", &corner.0.to_string(), &corner.1.to_string()]).arg(&log).spawn().expect("the target starts");
        let handle = wait_for("the window to be listed", || macos::open_windows().into_iter().find(|w| w.title == title).map(|w| w.handle));
        // The window comes up before it has drawn.
        thread::sleep(Duration::from_millis(500));
        Target { child, title: title.to_owned(), log, handle }
    }

    fn desk(&self) -> MacDesk {
        MacDesk::window(self.handle, ())
    }

    fn heard(&self) -> Vec<String> {
        let log = fs::read_to_string(&self.log).unwrap_or_default();
        log.lines().filter_map(|line| line.strip_prefix(&self.title)).map(|line| line.trim().to_owned()).collect()
    }

    fn hears(&self, what: &str, wanted: impl Fn(&[String]) -> bool) {
        wait_for(what, || wanted(&self.heard()).then_some(()));
    }

    fn typed(&self) -> String {
        self.heard().iter().filter_map(|line| line.strip_prefix("key ")).collect()
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn red(png: &[u8], x: u32, y: u32) -> bool {
    let picture = image::load_from_memory(png).unwrap().to_rgb8();
    let [r, g, b] = picture.get_pixel(x, y).0;
    r > 150 && g < 110 && b < 110
}

/// Clicks the middle of the control a fresh look names, and gives back the desk's answer.
fn click(desk: &mut MacDesk, name: &str, foreground: bool) -> String {
    let look = desk.look().unwrap();
    let e = look.elements.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("{name} is found among {:?}", look.elements));
    let (x, y) = (f64::from(e.x) + f64::from(e.width) / 2.0, f64::from(e.y) + f64::from(e.height) / 2.0);
    desk.act(&Action::Click { x, y, right: false, double: false, foreground }).unwrap()
}

/// Escape as the person at the Mac presses it.
fn press_escape() {
    for down in [true, false] {
        CGEvent::post(CGEventTapLocation::HIDEventTap, CGEvent::new_keyboard_event(None, 53, down).as_deref());
    }
}

fn the_tests_may_record_the_screen_and_send_input() {
    assert!(macos::allowed_screen(), "Screen Recording is allowed");
    assert!(macos::allowed_input(), "Accessibility is allowed");
}

fn an_open_window_is_offered_with_its_title_and_place() {
    let target = Target::open("KnightSightList", (200, 200));
    let listed = macos::open_windows().into_iter().find(|w| w.handle == target.handle).unwrap();
    assert_eq!((listed.bounds.x, listed.bounds.y, listed.bounds.width), (200, 200, 400));
    assert_eq!(macos::window_at(300, 300), Some(target.handle));
}

fn a_look_pictures_the_window_and_names_its_button() {
    let target = Target::open("KnightSightLook", (220, 180));
    let mut desk = target.desk();
    let look = desk.look().unwrap();
    let scale = f64::from(look.width) / f64::from(desk.area().width);
    let band = (desk.area().height - 300 + 50) as f64 * scale;
    assert_eq!((look.title.as_str(), look.note), ("KnightSightLook", None));
    assert!(red(&look.png, (200.0 * scale) as u32, band as u32), "the band shows red");
    assert!(look.elements.iter().any(|e| e.role == "button" && e.name == "Go"), "the Go button is named among {:?}", look.elements);
}

fn a_click_on_a_covered_button_presses_it_in_the_background() {
    let target = Target::open("KnightSightCovered", (240, 160));
    let cover = Target::open("KnightSightCover", (240, 160));
    let mut desk = target.desk();
    assert!(desk.look().unwrap().note.is_some(), "the window is covered");
    assert_eq!(click(&mut desk, "Go", false), "Clicked.");
    target.hears("the press", |heard| heard == ["pressed Go"]);
    assert_eq!(macos::window_at(300, 300), Some(cover.handle), "the cover stays in front");
    assert!(cover.heard().is_empty(), "the cover heard {:?}", cover.heard());
}

fn a_foreground_click_on_a_button_is_a_real_one() {
    let target = Target::open("KnightSightClick", (240, 160));
    assert_eq!(click(&mut target.desk(), "Go", true), "Clicked, briefly in the foreground.");
    target.hears("the click", |heard| heard.iter().any(|line| line.starts_with("click ")));
    target.hears("the press", |heard| heard.iter().any(|line| line == "pressed Go"));
}

fn a_click_into_text_is_a_real_one() {
    let target = Target::open("KnightSightText", (240, 160));
    let mut desk = target.desk();
    let look = desk.look().unwrap();
    let said = desk.act(&Action::Click { x: f64::from(look.width) / 2.0, y: f64::from(look.height) * 0.8, right: false, double: false, foreground: false }).unwrap();
    assert_eq!(said, "Clicked, briefly in the foreground.");
    target.hears("the click", |heard| heard.iter().any(|line| line.starts_with("click ")));
}

fn a_button_that_opens_a_dialog_is_pressed_once_and_the_dialog_guards_the_window() {
    let target = Target::open("KnightSightAsk", (40, 60));
    let mut desk = target.desk();
    assert_eq!(click(&mut desk, "Ask", false), "Clicked.");
    target.hears("the press", |heard| heard == ["pressed Ask"]);
    assert_eq!(click(&mut desk, "Go", false), "Clicked, briefly in the foreground.");
    thread::sleep(Duration::from_millis(500));
    let pressed: Vec<_> = target.heard().into_iter().filter(|line| line.starts_with("pressed")).collect();
    assert_eq!(pressed, ["pressed Ask"]);
}

fn a_choice_in_a_menu_gives_the_front_back() {
    let target = Target::open("KnightSightMenu", (240, 160));
    let cover = Target::open("KnightSightMenuCover", (240, 160));
    let mut desk = target.desk();
    for (opener, said, choice) in [("More", "Clicked, briefly in the foreground.", "Green"), ("Pop", "Clicked.", "Violet")] {
        assert_eq!(click(&mut desk, opener, false), format!("{said} A menu is open, so the window stays in front until it closes."));
        assert_eq!(click(&mut desk, choice, false), "Clicked, briefly in the foreground.");
        target.hears(choice, |heard| heard.last() == Some(&format!("chose {choice}")));
        wait_for("the cover to come back", || (macos::window_at(300, 300) == Some(cover.handle)).then_some(()));
    }
}

fn a_menu_the_person_closes_gives_the_front_back() {
    let target = Target::open("KnightSightClosed", (240, 160));
    let cover = Target::open("KnightSightClosedCover", (240, 160));
    let mut desk = target.desk();
    for opener in ["More", "Pop"] {
        click(&mut desk, opener, false);
        assert_eq!(macos::window_at(300, 300), Some(target.handle), "the window with the open menu is in front");
        press_escape();
        wait_for("the cover to come back", || (macos::window_at(300, 300) == Some(cover.handle)).then_some(()));
    }
    assert!(!target.heard().iter().any(|line| line.starts_with("chose")), "nothing was chosen");
}

fn the_front_stays_with_an_app_the_person_moved_on_to() {
    let target = Target::open("KnightSightLeft", (240, 160));
    let _cover = Target::open("KnightSightLeftCover", (240, 160));
    let mut desk = target.desk();
    click(&mut desk, "More", false);
    assert_eq!(macos::window_at(500, 290), None, "the menu lies there");
    let other = Target::open("KnightSightLeftOther", (240, 160));
    press_escape();
    wait_for("the menu to close", || (macos::window_at(500, 290) == Some(other.handle)).then_some(()));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(macos::window_at(300, 300), Some(other.handle));
}

fn a_share_that_ended_leaves_the_front_alone() {
    let target = Target::open("KnightSightEnded", (240, 160));
    let _cover = Target::open("KnightSightEndedCover", (240, 160));
    let mut desk = target.desk();
    click(&mut desk, "More", false);
    drop(desk);
    press_escape();
    wait_for("the menu to close", || (macos::window_at(500, 290) == Some(target.handle)).then_some(()));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(macos::window_at(300, 300), Some(target.handle));
}

fn typed_text_reaches_the_window_in_the_background() {
    let target = Target::open("KnightSightType", (260, 140));
    assert_eq!(target.desk().act(&Action::Type("hello".into())).unwrap(), "Typed.");
    target.hears("the letters", |_| target.typed().contains("hello"));
}

fn a_shortcut_with_cmd_reaches_the_window() {
    let target = Target::open("KnightSightKey", (280, 120));
    assert_eq!(target.desk().act(&Action::Key("cmd+a".into())).unwrap(), "Pressed, briefly in the foreground.");
    target.hears("the shortcut", |heard| heard.iter().any(|line| line == "key a cmd"));
}

fn a_region_pictures_what_shows_there() {
    let target = Target::open("KnightSightRegion", (300, 200));
    let top = target.desk().area().bottom() - 300;
    let look = MacDesk::region(Rect::new(350, top + 30, 60, 40), "Region", ()).look().unwrap();
    assert!(red(&look.png, look.width / 2, look.height / 2), "the region shows the red band");
}

fn a_closed_window_ends_the_share() {
    let target = Target::open("KnightSightGone", (320, 220));
    let mut desk = target.desk();
    drop(target);
    let refused = wait_for("the window to close", || desk.look().err());
    assert_eq!(refused.message, "The shared window has closed, so the share has ended.");
}
