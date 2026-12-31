//! What the KnightSight panel knows and does, apart from the window it shows it in: the
//! snapshot the page renders, the state machine every command goes through, the notes on the
//! pinboard and the rounds the assistant fetches, all in the formats 1.x kept on disk.

pub mod bar;
#[cfg(windows)]
pub mod desk;
pub mod instance;
pub mod keys;
pub mod lang;
pub mod legacy;
pub mod notes;
pub mod overlay;
pub mod page;
pub mod paint;
pub mod picture;
pub mod popup;
pub mod rounds;
pub mod seal;
pub mod snapshot;
pub mod state;
pub mod unpack;
pub mod update;

pub use state::{App, DeskEvent, DeskTrouble, Draft, Picture};

#[cfg(test)]
mod testing;
