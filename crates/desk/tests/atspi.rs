//! A look reads a GTK window's controls over AT-SPI, and a click on one lands where the look
//! placed it. The pinboard finds the same controls among the window's parts. Needs an X
//! display, a session bus and Python's GTK 3 bindings:
//! `dbus-run-session -- xvfb-run -a cargo test -p knightsight-desk --test atspi -- --ignored --test-threads=1`
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use knightsight_desk::geometry::centre;
use knightsight_desk::marking::{self, Marking};
use knightsight_desk::x11::{self, X11Desk};
use knightsight_desk::{Action, Desk, Element};

const TITLE: &str = "KnightSight controls test";

struct Gtk {
    child: Child,
    printed: Receiver<String>,
}

impl Gtk {
    fn start() -> Gtk {
        let mut child = Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gtk_window.py")).stdout(Stdio::piped()).spawn().expect("python3 starts");
        let stdout = child.stdout.take().unwrap();
        let (tx, printed) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
        Gtk { child, printed }
    }
}

impl Drop for Gtk {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn eventually<T>(mut found: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(value) = found() {
            return value;
        }
        assert!(Instant::now() < until, "gave up waiting");
        thread::sleep(Duration::from_millis(200));
    }
}

fn listed<'e>(elements: &'e [Element], role: &str, name: &str) -> Option<&'e Element> {
    elements.iter().find(|e| e.role == role && e.name == name)
}

#[test]
#[ignore = "needs an X display, a session bus and GTK"]
fn a_look_lists_the_controls_and_a_click_on_one_lands() {
    let gtk = Gtk::start();
    let handle = eventually(|| x11::find_window(|title, _| title == TITLE));
    let mut desk = X11Desk::window(handle, ());
    // GTK joins the accessibility bus a moment after its window shows.
    let elements = eventually(|| {
        let look = desk.look().unwrap();
        listed(&look.elements, "button", "Press me").is_some().then_some(look.elements)
    });
    assert!(listed(&elements, "checkbox", "Remember").is_some(), "{elements:?}");
    assert!(listed(&elements, "text", "A plain line").is_some(), "{elements:?}");
    assert!(elements.iter().any(|e| e.role == "edit"), "{elements:?}");

    let (x, y) = centre(listed(&elements, "button", "Press me").unwrap());
    desk.act(&Action::Click { x, y, right: false, double: false, foreground: false }).unwrap();
    assert_eq!(gtk.printed.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("pressed"));
}

#[test]
#[ignore = "needs an X display, a session bus and GTK"]
fn the_pinboard_finds_a_button_and_the_window_around_it() {
    let _gtk = Gtk::start();
    let handle = eventually(|| x11::find_window(|title, _| title == TITLE));
    let desk = X11Desk::window(handle, ());
    let (parts, button) = eventually(|| {
        let parts = desk.parts()?;
        let button = parts.iter().position(|p| p.kind == "button" && p.name == "Press me")?;
        Some((parts, button))
    });
    let b = parts[button].bounds;
    // The button's label may lie on top of it, the smaller of the two.
    let hit = marking::at(&parts, b.x + b.width / 2, b.y + b.height / 2).unwrap();
    assert!(hit == button || parts[hit].parent == Some(button), "{:?}", parts[hit]);
    let path = marking::describe(&parts, button, |name| format!("\"{name}\"")).element.path;
    assert!(path.starts_with(&format!("window \"{TITLE}\"")) && path.ends_with("button \"Press me\""), "{path}");
}
