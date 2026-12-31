#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod elsewhere;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod own_desk;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod place;
#[cfg(windows)]
mod windows;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use elsewhere::{Hotkeys, Platform};
#[cfg(target_os = "linux")]
pub use linux::{Hotkeys, Platform};
#[cfg(target_os = "macos")]
pub use macos::{Hotkeys, Platform};
#[cfg(windows)]
pub use windows::{Hotkeys, Platform};
