#[cfg(not(windows))]
mod elsewhere;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use elsewhere::Platform;
#[cfg(windows)]
pub use windows::Platform;
