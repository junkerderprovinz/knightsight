//! The line protocol between the KnightSight panel and its MCP server: one JSON request per
//! line, answered by one JSON reply per line, over the named pipe on Windows or the loopback
//! port elsewhere.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum Request {
    Look,
    Click(Point),
    Scroll {
        #[serde(flatten)]
        at: Target,
        amount: f64,
    },
    Type {
        text: String,
    },
    Key {
        keys: String,
    },
    Notes(Notes),
    Start(Launch),
}

/// Where a pointer action lands and how.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    #[serde(flatten)]
    pub at: Target,
    #[serde(default, skip_serializing_if = "is_false")]
    pub right: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub double: bool,
    /// Bring the window forward and send real input when posted messages are not enough.
    #[serde(default, skip_serializing_if = "is_false")]
    pub foreground: bool,
}

/// A control from the last look, or a spot in window coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "TargetWire", into = "TargetWire")]
pub enum Target {
    Element(String),
    Spot { x: f64, y: f64 },
}

#[derive(Serialize, Deserialize)]
struct TargetWire {
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    element: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
}

impl TryFrom<TargetWire> for Target {
    type Error = &'static str;

    fn try_from(wire: TargetWire) -> Result<Self, Self::Error> {
        match wire {
            TargetWire { element: Some(element), .. } => Ok(Target::Element(element)),
            TargetWire { x: Some(x), y: Some(y), .. } => Ok(Target::Spot { x, y }),
            _ => Err("needs a ref or both x and y"),
        }
    }
}

impl From<Target> for TargetWire {
    fn from(target: Target) -> Self {
        match target {
            Target::Element(element) => TargetWire { element: Some(element), x: None, y: None },
            Target::Spot { x, y } => TargetWire { element: None, x: Some(x), y: Some(y) },
        }
    }
}

/// What a start brings onto the own desk: a program, or a page in the desk's Firefox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "LaunchWire", into = "LaunchWire")]
pub enum Launch {
    Program { program: String, args: Vec<String> },
    Page { url: String },
}

#[derive(Serialize, Deserialize)]
struct LaunchWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

impl TryFrom<LaunchWire> for Launch {
    type Error = &'static str;

    fn try_from(wire: LaunchWire) -> Result<Self, Self::Error> {
        match wire {
            LaunchWire { program: Some(program), args, url: None } => Ok(Launch::Program { program, args }),
            LaunchWire { program: None, args, url: Some(url) } if args.is_empty() => Ok(Launch::Page { url }),
            LaunchWire { program: None, url: None, .. } => Err("needs a program or a url"),
            _ => Err("takes a program with its args or a url, not both"),
        }
    }
}

impl From<Launch> for LaunchWire {
    fn from(launch: Launch) -> Self {
        match launch {
            Launch::Program { program, args } => LaunchWire { program: Some(program), args, url: None },
            Launch::Page { url } => LaunchWire { program: None, args: Vec::new(), url: Some(url) },
        }
    }
}

/// Pinboard notes: mark the first `read` as handled, or fetch them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Notes {
    Confirm {
        read: u64,
    },
    Fetch {
        #[serde(default, skip_serializing_if = "is_false")]
        unread: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        confirm: bool,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Set on a failed action whose input may still have reached the window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered: Option<Delivered>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The shared window as a base64 PNG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<Element>,
    /// Fields only some replies carry, such as the pinboard's round and notes.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Reply {
    /// The pinboard round this reply brings, if it brings notes. A reply to an ask with no
    /// unread round carries the round number alone.
    pub fn round(&self) -> serde_json::Result<Option<Round>> {
        if !self.extra.contains_key("notes") {
            return Ok(None);
        }
        serde_json::to_value(self).and_then(serde_json::from_value).map(Some)
    }
}

/// Notes the person pinned onto the share and sent together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Round {
    pub round: u64,
    #[serde(default)]
    pub sent: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub image: String,
    /// Sent with All good: the person signed the preview off.
    #[serde(default, skip_serializing_if = "is_false")]
    pub approved: bool,
    pub notes: Vec<Note>,
    /// One picture per screen the window showed while the notes were pinned, in place of
    /// the single image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<Vec<Picture>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub number: u32,
    pub text: String,
    #[serde(default)]
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<u32>,
    #[serde(default)]
    pub marks: Vec<Mark>,
}

/// A box, a pin or a freehand drawing, with a crop of the spot it marks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub label: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pin: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub drawing: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<MarkedElement>,
    #[serde(default)]
    pub image: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub width: f64,
    pub points: Vec<[f64; 2]>,
}

/// The control a mark was made on and the way to it from the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkedElement {
    #[serde(rename = "type")]
    pub role: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub image: String,
    pub width: u32,
    pub height: u32,
    pub notes: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Delivered {
    Maybe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Element {
    pub r#ref: String,
    pub role: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// One message as a single line, newline included.
pub fn encode<T: Serialize>(message: &T) -> String {
    let mut line = serde_json::to_string(message).expect("protocol types always serialize");
    line.push('\n');
    line
}

pub fn decode<T: DeserializeOwned>(line: &str) -> serde_json::Result<T> {
    serde_json::from_str(line.trim_end())
}

fn is_false(value: &bool) -> bool {
    !value
}

#[cfg(test)]
mod tests;
