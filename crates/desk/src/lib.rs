//! The engine under the KnightSight panel: one shared window that the assistant looks at and
//! acts on through the line protocol. [`Desk`] is the seam between the request loop in
//! [`serve`] and the platform that owns the window.

pub mod geometry;
pub mod marking;
mod serve;
#[cfg(windows)]
pub mod win32;

use std::fmt;

pub use knightsight_protocol::{Element, Launch};
pub use serve::{NOTHING_SHARED, Pinboard, Share, answer, for_own_desk, serve};

/// One shared window, as the platform sees it.
pub trait Desk {
    /// A fresh picture of the share and the controls on it.
    fn look(&mut self) -> Result<Look, Refusal>;

    /// Carries out one action and says how it went, in words for the assistant.
    fn act(&mut self, action: &Action) -> Result<String, Refusal>;

    /// Starts a program or opens a page. Only the own desk does, since anywhere else it would
    /// start on the person's screen.
    fn start(&mut self, _launch: &Launch) -> Result<String, Refusal> {
        Err(Refusal::new("Programs start only on the own desk, and this share lies on the person's screen."))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The picture as PNG, scaled down to [`geometry::picture_size`].
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub note: Option<String>,
    /// The controls in the picture's pixels, numbered by [`geometry::arrange`].
    pub elements: Vec<Element>,
}

/// Points count in the pixels of the last look's picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Click { x: f64, y: f64, right: bool, double: bool, foreground: bool },
    Scroll { x: f64, y: f64, amount: f64 },
    Type(String),
    Key(String),
}

/// Why a request was turned down, in the words the assistant reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub message: String,
    /// Some of the input went out before the refusal and may have reached the window.
    pub delivered: bool,
}

impl Refusal {
    pub fn new(message: impl Into<String>) -> Self {
        Refusal { message: message.into(), delivered: false }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Refusal {}
