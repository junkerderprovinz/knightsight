//! The X11 desk against real windows. They need an X server and share its pointer and focus,
//! so they run one at a time:
//! `xvfb-run -a cargo test -p knightsight-desk --test x11 -- --ignored --test-threads=1`
#![cfg(target_os = "linux")]

use std::env;
use std::io::{self, BufRead, BufReader, Read};
use std::process::{self, Command, Stdio};
use std::time::{Duration, Instant};

use knightsight_desk::geometry::Rect;
use knightsight_desk::x11::{self, X11Desk};
use knightsight_desk::{Action, Desk, Refusal};
use x11rb::connection::Connection;
use x11rb::properties::{WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, KeyButMask, PropMode, WindowClass};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const RED: u32 = 0xFF0000;
const BLUE: u32 = 0x0000FF;
/// Hands the pid a second process writes into its window, see below.
const BORROWED_PID: &str = "KNIGHTSIGHT_BORROWED_PID";

/// A window of a program of its own, on a connection of its own, that keeps what it hears.
struct Target {
    conn: RustConnection,
    id: u32,
}

impl Target {
    fn open(title: &str, area: Rect, colour: u32) -> Target {
        Target::create(title, area, colour, false)
    }

    /// A window the window manager leaves alone, as a menu is.
    fn popup(area: Rect, colour: u32) -> Target {
        Target::create("", area, colour, true)
    }

    fn create(title: &str, area: Rect, colour: u32, popup: bool) -> Target {
        let (conn, screen) = x11rb::connect(None).expect("an X display");
        let root = conn.setup().roots[screen].root;
        let id = conn.generate_id().unwrap();
        let events = EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::KEY_PRESS | EventMask::STRUCTURE_NOTIFY;
        let aux = CreateWindowAux::new().background_pixel(colour).event_mask(events).override_redirect(u32::from(popup));
        conn.create_window(0, id, root, area.x as i16, area.y as i16, area.width as u16, area.height as u16, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
        conn.change_property8(PropMode::REPLACE, id, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes()).unwrap();
        // A window manager would place it by its own rules otherwise.
        let mut hints = WmSizeHints::new();
        hints.position = Some((WmSizeHintsSpecification::UserSpecified, area.x, area.y));
        hints.set_normal_hints(&conn, id).unwrap();
        conn.map_window(id).unwrap();
        conn.flush().unwrap();
        let target = Target { conn, id };
        target.wait_for(|e| matches!(e, Event::Expose(_)));
        target
    }

    fn wait_for(&self, wanted: impl Fn(&Event) -> bool) -> Event {
        let give_up = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(event) = self.conn.poll_for_event().unwrap()
                && wanted(&event)
            {
                return event;
            }
            assert!(Instant::now() < give_up, "the window heard nothing it waited for");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The keysyms of the keys pressed so far, as the window reads them with Shift.
    fn typed(&self) -> Vec<(u32, KeyButMask)> {
        let setup = self.conn.setup();
        let map = self.conn.get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1).unwrap().reply().unwrap();
        let per = usize::from(map.keysyms_per_keycode);
        let mut found = Vec::new();
        while let Some(event) = self.conn.poll_for_event().unwrap() {
            if let Event::KeyPress(key) = event {
                let row = usize::from(key.detail - setup.min_keycode) * per;
                let level = usize::from(key.state.contains(KeyButMask::SHIFT));
                found.push((map.keysyms[row + level], key.state));
            }
        }
        found
    }

    fn desk(&self) -> X11Desk {
        X11Desk::window(self.id as isize, ())
    }
}

fn colour_at(png: &[u8], x: u32, y: u32) -> [u8; 3] {
    let picture = image::load_from_memory(png).unwrap().to_rgb8();
    picture.get_pixel(x, y).0
}

#[test]
#[ignore = "needs an X display"]
fn an_open_window_is_listed_with_its_title_and_place() {
    let target = Target::open("KnightSight list test", Rect::new(30, 40, 200, 120), RED);
    let listed = x11::open_windows().into_iter().find(|w| w.handle == target.id as isize).expect("the window is listed");
    assert_eq!(listed.title, "KnightSight list test");
    // A window manager may still resize the window it just framed, so the size counts as the
    // window itself sees it.
    let size = target.conn.get_geometry(target.id).unwrap().reply().unwrap();
    assert_eq!((listed.bounds.width, listed.bounds.height), (i32::from(size.width), i32::from(size.height)));
}

#[test]
#[ignore = "needs an X display"]
fn a_look_pictures_the_window_at_its_size() {
    let target = Target::open("KnightSight look test", Rect::new(50, 50, 320, 200), RED);
    let look = target.desk().look().unwrap();
    assert_eq!((look.width, look.height, look.title.as_str()), (320, 200, "KnightSight look test"));
    assert_eq!(colour_at(&look.png, 160, 100), [255, 0, 0]);
}

#[test]
#[ignore = "needs an X display"]
fn a_window_kept_drawing_is_pictured_under_another() {
    let target = Target::open("KnightSight covered test", Rect::new(60, 60, 200, 150), RED);
    let mut desk = target.desk();
    desk.keep_drawing();
    let _cover = Target::open("KnightSight cover", Rect::new(40, 40, 300, 250), BLUE);
    assert_eq!(colour_at(&desk.look().unwrap().png, 100, 75), [255, 0, 0]);
}

#[test]
#[ignore = "needs an X display"]
fn a_region_pictures_what_shows_there() {
    let _target = Target::open("KnightSight region test", Rect::new(100, 100, 200, 200), BLUE);
    let look = X11Desk::region(Rect::new(150, 150, 50, 40), "Region 50 x 40", ()).look().unwrap();
    assert_eq!((look.width, look.height), (50, 40));
    assert_eq!(colour_at(&look.png, 25, 20), [0, 0, 255]);
}

#[test]
#[ignore = "needs an X display"]
fn a_click_lands_where_it_points_and_the_pointer_goes_back() {
    let target = Target::open("KnightSight click test", Rect::new(70, 80, 300, 200), RED);
    let before = pointer(&target);
    let said = target.desk().act(&Action::Click { x: 30.0, y: 40.0, right: false, double: false, foreground: false }).unwrap();
    assert_eq!(said, "Clicked, briefly in the foreground.");
    let Event::ButtonPress(press) = target.wait_for(|e| matches!(e, Event::ButtonPress(_))) else { unreachable!() };
    assert_eq!((press.detail, press.event_x, press.event_y), (1, 30, 40));
    assert_eq!(pointer(&target), before);
}

#[test]
#[ignore = "needs an X display"]
fn a_scroll_turns_the_wheel_by_its_notches() {
    let target = Target::open("KnightSight scroll test", Rect::new(70, 80, 300, 200), RED);
    target.desk().act(&Action::Scroll { x: 100.0, y: 100.0, amount: -2.0 }).unwrap();
    for _ in 0..2 {
        let Event::ButtonPress(press) = target.wait_for(|e| matches!(e, Event::ButtonPress(_))) else { unreachable!() };
        assert_eq!(press.detail, 4);
    }
}

#[test]
#[ignore = "needs an X display"]
fn typed_text_arrives_with_shift_where_a_character_needs_it() {
    let target = Target::open("KnightSight type test", Rect::new(70, 80, 300, 200), RED);
    target.desk().act(&Action::Type("aB\n".into())).unwrap();
    target.conn.sync().unwrap();
    let keys: Vec<u32> = target.typed().into_iter().map(|(keysym, _)| keysym).filter(|k| !(0xFFE1..=0xFFEE).contains(k)).collect();
    assert_eq!(keys, [0x61, 0x42, 0xFF0D]);
}

#[test]
#[ignore = "needs an X display"]
fn a_character_the_keyboard_lacks_still_arrives() {
    let target = Target::open("KnightSight spare key test", Rect::new(70, 80, 300, 200), RED);
    target.desk().act(&Action::Type("ж".into())).unwrap();
    target.wait_for(|e| matches!(e, Event::KeyPress(_)));
}

#[test]
#[ignore = "needs an X display"]
fn a_chord_holds_its_modifiers_around_the_key() {
    let target = Target::open("KnightSight chord test", Rect::new(70, 80, 300, 200), RED);
    target.desk().act(&Action::Key("ctrl+l".into())).unwrap();
    target.conn.sync().unwrap();
    let (_, state) = target.typed().into_iter().find(|(keysym, _)| *keysym == 0x6C).expect("the l arrived");
    assert!(state.contains(KeyButMask::CONTROL));
}

#[test]
#[ignore = "needs an X display"]
fn a_closed_window_counts_as_gone_and_is_refused() {
    let target = Target::open("KnightSight gone test", Rect::new(70, 80, 300, 200), RED);
    let mut desk = target.desk();
    assert!(!desk.is_gone());
    drop(target);
    std::thread::sleep(Duration::from_millis(100));
    assert!(desk.is_gone());
    assert_eq!(desk.look(), Err(Refusal::new("The shared window has closed, so the share has ended.")));
}

#[test]
#[ignore = "needs an X display"]
fn a_click_in_a_region_reaches_a_menu_that_never_comes_to_the_front() {
    let _owner = Target::open("KnightSight menu owner", Rect::new(100, 100, 300, 200), RED);
    let menu = Target::popup(Rect::new(150, 150, 100, 80), BLUE);
    let mut desk = X11Desk::region(Rect::new(100, 100, 300, 200), "Region 300 x 200", ());
    desk.act(&Action::Click { x: 75.0, y: 75.0, right: false, double: false, foreground: false }).unwrap();
    let Event::ButtonPress(press) = menu.wait_for(|e| matches!(e, Event::ButtonPress(_))) else { unreachable!() };
    assert_eq!((press.event_x, press.event_y), (25, 25));
}

// A second program in the same Flatpak sandbox writes the same small pid into its windows.
#[test]
#[ignore = "needs an X display"]
fn a_window_of_another_process_with_our_pid_can_be_shared() {
    let mut other = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "a_second_process_shows_a_window_with_a_borrowed_pid", "--nocapture", "--test-threads=1"])
        .env(BORROWED_PID, process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The harness prints the test's name on the same line before the test's own output.
    let mut lines = BufReader::new(other.stdout.take().unwrap()).lines().map_while(Result::ok);
    let id = lines.find_map(|line| line.rsplit_once("window ")?.1.parse::<isize>().ok()).expect("the other process shows its window");
    assert!(x11::open_windows().iter().any(|w| w.handle == id));
    drop(other.stdin.take());
    lines.for_each(drop);
    other.wait().unwrap();
}

#[test]
#[ignore = "needs an X display"]
fn a_second_process_shows_a_window_with_a_borrowed_pid() {
    let Ok(pid) = env::var(BORROWED_PID) else { return };
    let target = Target::open("KnightSight borrowed pid", Rect::new(40, 40, 200, 120), BLUE);
    let atom = target.conn.intern_atom(false, b"_NET_WM_PID").unwrap().reply().unwrap().atom;
    target.conn.change_property32(PropMode::REPLACE, target.id, atom, AtomEnum::CARDINAL, &[pid.parse().unwrap()]).unwrap();
    target.conn.sync().unwrap();
    println!("window {}", target.id);
    let _ = io::stdin().read_to_end(&mut Vec::new());
}

fn pointer(target: &Target) -> (i16, i16) {
    let reply = target.conn.query_pointer(target.id).unwrap().reply().unwrap();
    (reply.root_x, reply.root_y)
}
