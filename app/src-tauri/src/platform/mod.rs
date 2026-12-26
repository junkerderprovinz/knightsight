#[cfg(not(windows))]
mod elsewhere;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use elsewhere::{Hotkeys, Platform};
#[cfg(windows)]
pub use windows::{Hotkeys, Platform};
