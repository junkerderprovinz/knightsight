#[cfg(not(any(windows, target_os = "linux")))]
mod elsewhere;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(not(any(windows, target_os = "linux")))]
pub use elsewhere::{Hotkeys, Platform};
#[cfg(target_os = "linux")]
pub use linux::{Hotkeys, Platform};
#[cfg(windows)]
pub use windows::{Hotkeys, Platform};
