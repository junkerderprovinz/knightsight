//! The desk on a Mac: a window or a region of the screen, pictured through ScreenCaptureKit,
//! read through accessibility and driven by Quartz events. A click on a button or another plain
//! control goes through accessibility in the background. Other clicks, wheel turns and Cmd
//! shortcuts count only as real input, so for those the window comes to the front for a moment.
//! A screen of the assistant's own is worked in through [`Alone`], which leaves the front alone.

// The rules need no Mac, so they build and run their tests on any machine.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

pub mod keys;
pub mod press;
pub mod roles;
pub mod rules;

#[cfg(target_os = "macos")]
mod alone;
#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
mod capture;
#[cfg(target_os = "macos")]
mod desk;
#[cfg(target_os = "macos")]
mod input;
#[cfg(target_os = "macos")]
mod layout;
#[cfg(target_os = "macos")]
mod post;
#[cfg(target_os = "macos")]
mod windows;

#[cfg(target_os = "macos")]
pub use alone::{Alone, Programs};
#[cfg(target_os = "macos")]
pub use ax::{Placing, activate, front_pid, place, surface};
#[cfg(target_os = "macos")]
pub use capture::{has_screenshots, screen};
#[cfg(target_os = "macos")]
pub use desk::{MacDesk, Window, allowed_input, allowed_screen, ask_for_input, ask_for_screen, density_at, open_windows, raise, screens, window_at};
#[cfg(target_os = "macos")]
pub use post::{Hands, works_in_background};
#[cfg(target_os = "macos")]
pub use windows::display_bounds;
