//! The agent's own desk: a child session of the signed-in user, hosted in a window of
//! KnightSight, where the agent runs its programs without touching the person's desktop.
//!
//! [`Desk::enable`] switches child sessions on once, through UAC. [`Desk::open`] asks for the
//! Windows password, hosts the Remote Desktop control and connects it to the child session.
//! [`Desk::run`] starts a program there through `knightsight-desk-helper`, which a logon task
//! starts inside the child session and which answers on a named pipe only this user can open.
//! [`Desk::relay`] hands the helper the panel's requests, which it carries out on the session's
//! screen.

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
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
mod system;

#[cfg(windows)]
pub use desk::{Desk, Error, Options, Status};
