//! The agent's own desk: a child session of the signed-in user, hosted in a window of
//! KnightSight, where the agent runs its programs without touching the person's desktop.
//!
//! On Windows, [`Desk::enable`] switches child sessions on once, through UAC. [`Desk::open`] asks for the
//! Windows password, hosts the Remote Desktop control and connects it to the child session.
//! [`Desk::run`] starts a program there through `knightsight-desk-helper`, which a logon task
//! starts inside the child session and which answers on a named pipe only this user can open.
//! [`Desk::relay`] hands the helper the panel's requests, which it carries out on the session's
//! screen.
//!
//! On Linux it is an X server without a screen, which needs no password and nothing set up.
//! There [`Desk::open`] starts the server and a helper on it, and [`inside`] is that helper.
//!
//! On a Mac it is a screen without a monitor beside the person's, which belongs to such a helper
//! too. Its programs take their input in the background.

pub mod session;
pub mod setup;
pub mod wire;

#[cfg(windows)]
mod auto;
#[cfg(windows)]
mod creds;
#[cfg(windows)]
mod desk;
#[cfg(windows)]
pub mod helper;
#[cfg(windows)]
mod host;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
mod system;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod talk;

#[cfg(windows)]
pub use desk::{Desk, Error, Options, Status};
#[cfg(target_os = "linux")]
pub use linux::{Desk, Ended, View, inside};
#[cfg(target_os = "macos")]
pub use macos::{Desk, Ended, Picture, View, inside};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use talk::Error;
