//! Shares a text editor through the desktop's own dialog and types a line into it. Needs a
//! Wayland desktop with its portal and an editor open, and someone to answer the dialog:
//! `sh crates/wayland/tests/e2e/run.sh` sets up a headless GNOME Shell that does both.
#![cfg(target_os = "linux")]

use std::env;
use std::fs;
use std::path::PathBuf;

use knightsight_desk::geometry::centre;
use knightsight_desk::{Action, Desk};
use knightsight_wayland::{Kind, PortalDesk, choose, screens};

const LINE: &str = "A line typed through the portal.";

#[test]
#[ignore = "needs a Wayland desktop and someone to answer its dialog"]
fn a_window_chosen_in_the_dialog_is_seen_and_typed_into() {
    let chosen = choose(Kind::Window).unwrap().expect("a window is chosen");
    println!("chosen: {chosen:?}");
    let mut desk = PortalDesk::window(chosen.id).unwrap();
    let look = desk.look().unwrap();
    if let Some(out) = env::var_os("E2E_OUT") {
        fs::write(PathBuf::from(out).join("look.png"), &look.png).unwrap();
    }
    println!("look: {} x {}, {:?}", look.width, look.height, look.elements);
    assert!(look.width > 200 && look.height > 200, "the picture is {} x {}", look.width, look.height);

    let field = look.elements.iter().filter(|e| e.role == "edit").max_by_key(|e| e.width * e.height).expect("the look lists the editor's text");
    let (x, y) = centre(field);
    for action in [
        Action::Click { x, y, right: false, double: false, foreground: false },
        Action::Key("ctrl+end".into()),
        Action::Type(format!("\n{LINE}")),
        Action::Key("ctrl+s".into()),
    ] {
        println!("{action:?}: {}", desk.act(&action).unwrap());
    }
}

#[test]
#[ignore = "needs a Wayland desktop"]
fn the_compositor_lists_its_screens_with_their_size() {
    let screens = screens();
    assert!(!screens.is_empty() && screens.iter().all(|s| s.width > 0 && s.height > 0), "{screens:?}");
}
