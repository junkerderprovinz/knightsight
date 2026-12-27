//! The desk on a Wayland session, through the XDG desktop portals. ScreenCast lets the person
//! pick a window or a screen in the desktop's own dialog and sends its frames over PipeWire,
//! RemoteDesktop, started in the same session, carries clicks and keys, and GlobalShortcuts
//! holds the shortcuts.
#![cfg(target_os = "linux")]

mod desk;
mod frames;
mod outputs;
mod portal;

use std::env;

pub use desk::{Chosen, Kind, PortalDesk, choose, is_running, release, window};
pub use outputs::screens;
pub use portal::Shortcuts;

/// Whether the panel runs in a Wayland session, where an X server, if there is one at all,
/// sees only the windows of programs that still speak X11.
pub fn is_session() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty()) || env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
}
