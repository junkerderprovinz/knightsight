//! The program the cases start on the own desk: one window in one colour that writes what it
//! hears into a file, a line each.

use std::fs::{File, OpenOptions};
use std::io::Write;

use x11rb::connection::Connection;
use x11rb::properties::{WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, WindowClass};
use x11rb::wrapper::ConnectionExt as _;

/// `title colour log [fixed]`, where a fixed window cannot be resized, as a dialog often is.
pub fn run(args: &[String]) {
    let [title, colour, log, rest @ ..] = args else { panic!("window title colour log [fixed]") };
    let colour = u32::from_str_radix(colour, 16).expect("a colour in hex");
    let mut log = OpenOptions::new().create(true).append(true).open(log).expect("the log opens");
    let (conn, screen) = x11rb::connect(None).expect("the own desk's display");
    let root = conn.setup().roots[screen].root;
    let id = conn.generate_id().unwrap();
    let events = EventMask::BUTTON_PRESS | EventMask::KEY_PRESS | EventMask::STRUCTURE_NOTIFY | EventMask::FOCUS_CHANGE;
    let aux = CreateWindowAux::new().background_pixel(colour).event_mask(events);
    conn.create_window(0, id, root, 5, 5, 300, 200, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
    conn.change_property8(PropMode::REPLACE, id, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes()).unwrap();
    let delete = conn.intern_atom(false, b"WM_DELETE_WINDOW").unwrap().reply().unwrap().atom;
    let protocols = conn.intern_atom(false, b"WM_PROTOCOLS").unwrap().reply().unwrap().atom;
    conn.change_property32(PropMode::REPLACE, id, protocols, AtomEnum::ATOM, &[delete]).unwrap();
    if rest.first().is_some_and(|word| word == "fixed") {
        let mut hints = WmSizeHints::new();
        hints.size = Some((WmSizeHintsSpecification::ProgramSpecified, 300, 200));
        hints.min_size = Some((300, 200));
        hints.max_size = Some((300, 200));
        hints.set_normal_hints(&conn, id).unwrap();
    }
    conn.map_window(id).unwrap();
    conn.flush().unwrap();

    let env = |name| std::env::var(name).unwrap_or_default();
    say(&mut log, &format!("pid {}", std::process::id()));
    say(&mut log, &format!("display {}", env("DISPLAY")));
    say(&mut log, &format!("wayland [{}]", env("WAYLAND_DISPLAY")));
    say(&mut log, &format!("bus {}", env("DBUS_SESSION_BUS_ADDRESS")));
    while let Ok(event) = conn.wait_for_event() {
        match event {
            Event::ButtonPress(press) => say(&mut log, &format!("click {} {}", press.event_x, press.event_y)),
            Event::KeyPress(key) => {
                let map = conn.get_keyboard_mapping(key.detail, 1).unwrap().reply().unwrap();
                say(&mut log, &format!("key {:x}", map.keysyms[0]));
            }
            Event::FocusIn(_) => say(&mut log, "focus"),
            Event::ConfigureNotify(to) => say(&mut log, &format!("size {} {}", to.width, to.height)),
            Event::ClientMessage(message) if message.data.as_data32()[0] == delete => {
                say(&mut log, "closed");
                return;
            }
            _ => {}
        }
    }
}

fn say(log: &mut File, line: &str) {
    writeln!(log, "{line}").expect("the log takes a line");
}
