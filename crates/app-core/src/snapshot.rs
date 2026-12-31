//! The panel's state in the shape of app/src/lib/backend/types.ts. The page gets it whole after
//! every change, so these types are the contract and the tests below pin their spelling.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TargetKind {
    Window,
    Region,
    Screen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub kind: TargetKind,
    pub title: String,
    pub width: u32,
    pub height: u32,
    /// Counted from 1, for a whole screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<u32>,
}

/// What the assistant is doing in the share right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Look,
    Click,
    RightClick,
    DoubleClick,
    Scroll,
    Type,
    Key {
        #[serde(skip_serializing_if = "Vec::is_empty")]
        keys: Vec<String>,
    },
}

impl Action {
    /// What a request line from the assistant does on the share. `None` for a line that asks
    /// for notes, names no known command or does not read.
    pub fn of_request(line: &str) -> Option<Action> {
        let request: Value = serde_json::from_str(line).ok()?;
        let flag = |key: &str| request.get(key).and_then(Value::as_bool).unwrap_or(false);
        Some(match request.get("cmd")?.as_str()? {
            "look" => Action::Look,
            "click" if flag("right") => Action::RightClick,
            "click" if flag("double") => Action::DoubleClick,
            "click" => Action::Click,
            "scroll" => Action::Scroll,
            "type" => Action::Type,
            "key" => {
                let keys = request.get("keys").and_then(Value::as_str).unwrap_or_default();
                Action::Key { keys: keys.split('+').map(|key| key.trim().to_lowercase()).filter(|key| !key.is_empty()).collect() }
            }
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    #[default]
    Mark,
    Pin,
    Area,
    Pen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SpotKind {
    Mark,
    Pin,
    Area,
    Drawing,
}

/// One spot a note points at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub kind: SpotKind,
    /// What the share calls the marked element, in the person's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A note as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub id: u32,
    pub text: String,
    pub author: String,
    pub spots: Vec<Spot>,
    pub kind: SpotKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strokes: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Sent {
    pub notes: u32,
    pub approved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pinboard {
    pub open: bool,
    pub tool: Option<Tool>,
    pub low: bool,
    pub colour: String,
    pub pen_width: u32,
    pub notes: Vec<Note>,
    pub list_open: bool,
    pub marks_hidden: bool,
    pub editing: Option<Note>,
    pub sent: Option<Sent>,
    pub fetched: bool,
    pub waiting: u32,
}

/// Where the panel goes when the person closes or minimises it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// Whether there is an icon in the notification area to come back from.
    pub tray: bool,
    pub close_to_tray: bool,
    pub minimise_to_tray: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Desk {
    Unsupported,
    /// It needs a program that is not installed.
    Missing { program: &'static str },
    Absent,
    SettingUp,
    Closed,
    Opening,
    /// `shown` while the person has its window on the screen.
    Open { shown: bool },
    Failed { reason: DeskFailure },
}

impl Desk {
    /// Whether it is not open but can be opened. That finds out whether a missing program came.
    pub fn is_at_rest(self) -> bool {
        matches!(self, Desk::Closed | Desk::Missing { .. } | Desk::Failed { reason: DeskFailure::SignIn | DeskFailure::Opening })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeskFailure {
    /// The Windows prompt was turned down.
    Declined,
    /// Windows did not take the password when the desk was opened.
    SignIn,
    /// It is set up, but it did not open.
    Opening,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    WindowClosed,
    Capture,
    Unreachable,
}

/// The permissions the app still waits for, where the system asks the person for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Missing {
    pub screen: bool,
    pub input: bool,
}

/// Where the assistant clicked last, as fractions of the share's width and height. `n` counts
/// the clicks, so a second one on the same spot shows as new.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Click {
    pub x: f64,
    pub y: f64,
    pub n: u32,
}

/// The system the own desk runs on. Only on Windows it is set up before it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeskOn {
    Windows,
    Linux,
    Mac,
}

impl DeskOn {
    pub const HERE: DeskOn = if cfg!(windows) {
        DeskOn::Windows
    } else if cfg!(target_os = "macos") {
        DeskOn::Mac
    } else {
        DeskOn::Linux
    };
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub version: String,
    pub picking: bool,
    pub target: Option<Target>,
    pub shared: bool,
    pub working: Option<Action>,
    pub clicked: Option<Click>,
    pub pinboard: Pinboard,
    pub desk: Desk,
    pub desk_on: DeskOn,
    pub window: Window,
    pub error: Option<ErrorCode>,
    /// A small picture of the share as a data URL.
    pub preview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<Missing>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn idle() -> Snapshot {
        Snapshot {
            version: "1.2.0".into(),
            picking: false,
            target: None,
            shared: false,
            working: None,
            clicked: None,
            pinboard: Pinboard {
                open: false,
                tool: Some(Tool::Mark),
                low: true,
                colour: "blue".into(),
                pen_width: 5,
                notes: Vec::new(),
                list_open: false,
                marks_hidden: false,
                editing: None,
                sent: None,
                fetched: false,
                waiting: 0,
            },
            desk: Desk::Absent,
            desk_on: DeskOn::Windows,
            window: Window { tray: false, close_to_tray: true, minimise_to_tray: false },
            error: None,
            preview: None,
            missing: None,
        }
    }

    #[test]
    fn the_idle_snapshot_matches_the_one_the_page_starts_with() {
        let expected = json!({
            "version": "1.2.0",
            "picking": false,
            "target": null,
            "shared": false,
            "working": null,
            "clicked": null,
            "pinboard": {
                "open": false, "tool": "mark", "low": true, "colour": "blue", "penWidth": 5, "notes": [], "listOpen": false,
                "marksHidden": false, "editing": null, "sent": null, "fetched": false, "waiting": 0
            },
            "desk": { "state": "absent" },
            "deskOn": "windows",
            "window": { "tray": false, "closeToTray": true, "minimiseToTray": false },
            "error": null,
            "preview": null
        });
        assert_eq!(serde_json::to_value(idle()).unwrap(), expected);
    }

    #[test]
    fn missing_permissions_show_only_where_some_are_missing() {
        let waiting = Snapshot { missing: Some(Missing { screen: true, input: false }), ..idle() };
        assert_eq!(serde_json::to_value(waiting).unwrap()["missing"], json!({ "screen": true, "input": false }));
    }

    #[test]
    fn a_click_carries_its_spot_and_its_count() {
        assert_eq!(serde_json::to_value(Click { x: 0.25, y: 0.5, n: 3 }).unwrap(), json!({"x": 0.25, "y": 0.5, "n": 3}));
    }

    #[test]
    fn a_screen_target_names_its_number_and_a_window_leaves_it_out() {
        let screen = Target { kind: TargetKind::Screen, title: "Screen 2 (1920 x 1080)".into(), width: 1920, height: 1080, screen: Some(2) };
        assert_eq!(serde_json::to_value(screen).unwrap(), json!({"kind": "screen", "title": "Screen 2 (1920 x 1080)", "width": 1920, "height": 1080, "screen": 2}));
        let window = Target { kind: TargetKind::Window, title: "Notes".into(), width: 640, height: 480, screen: None };
        assert_eq!(serde_json::to_value(window).unwrap(), json!({"kind": "window", "title": "Notes", "width": 640, "height": 480}));
    }

    #[test]
    fn actions_carry_their_kind_and_keys_only_when_there_are_some() {
        assert_eq!(serde_json::to_value(Action::RightClick).unwrap(), json!({"kind": "rightClick"}));
        assert_eq!(serde_json::to_value(Action::Key { keys: vec!["ctrl".into(), "s".into()] }).unwrap(), json!({"kind": "key", "keys": ["ctrl", "s"]}));
        assert_eq!(serde_json::to_value(Action::Key { keys: Vec::new() }).unwrap(), json!({"kind": "key"}));
    }

    #[test]
    fn a_request_line_tells_what_the_assistant_does() {
        assert_eq!(Action::of_request(r#"{"cmd":"look"}"#), Some(Action::Look));
        assert_eq!(Action::of_request(r#"{"cmd":"click","x":1,"y":2,"right":true}"#), Some(Action::RightClick));
        assert_eq!(Action::of_request(r#"{"cmd":"click","ref":"e3","double":true}"#), Some(Action::DoubleClick));
        assert_eq!(Action::of_request(r#"{"cmd":"click","ref":"e3"}"#), Some(Action::Click));
        assert_eq!(Action::of_request(r#"{"cmd":"scroll","x":1,"y":2,"amount":3}"#), Some(Action::Scroll));
        assert_eq!(Action::of_request(r#"{"cmd":"type","text":"hi"}"#), Some(Action::Type));
        assert_eq!(Action::of_request(r#"{"cmd":"key","keys":"Ctrl + Shift+T"}"#), Some(Action::Key { keys: vec!["ctrl".into(), "shift".into(), "t".into()] }));
        assert_eq!(Action::of_request(r#"{"cmd":"key"}"#), Some(Action::Key { keys: Vec::new() }));
    }

    #[test]
    fn notes_and_unreadable_lines_are_no_work_on_the_share() {
        assert_eq!(Action::of_request(r#"{"cmd":"notes","unread":true}"#), None);
        assert_eq!(Action::of_request(r#"{"cmd":"drag"}"#), None);
        assert_eq!(Action::of_request("{\"cmd\""), None);
    }

    #[test]
    fn desk_states_and_errors_use_the_pages_words() {
        assert_eq!(serde_json::to_value(Desk::SettingUp).unwrap(), json!({"state": "settingUp"}));
        assert_eq!(serde_json::to_value(Desk::Missing { program: "Xvfb" }).unwrap(), json!({"state": "missing", "program": "Xvfb"}));
        assert_eq!(serde_json::to_value(Desk::Open { shown: true }).unwrap(), json!({"state": "open", "shown": true}));
        assert_eq!(serde_json::to_value(Desk::Failed { reason: DeskFailure::Declined }).unwrap(), json!({"state": "failed", "reason": "declined"}));
        assert_eq!(serde_json::to_value(Desk::Failed { reason: DeskFailure::SignIn }).unwrap(), json!({"state": "failed", "reason": "signIn"}));
        assert_eq!(serde_json::to_value(Desk::Failed { reason: DeskFailure::Opening }).unwrap(), json!({"state": "failed", "reason": "opening"}));
        assert_eq!(serde_json::to_value(ErrorCode::WindowClosed).unwrap(), json!("windowClosed"));
        assert_eq!(serde_json::to_value(ErrorCode::Unreachable).unwrap(), json!("unreachable"));
    }

    #[test]
    fn a_drawing_note_counts_its_strokes() {
        let spots = vec![Spot { kind: SpotKind::Drawing, name: None }];
        let note = Note { id: 4, text: "Here".into(), author: "Sam".into(), spots, kind: SpotKind::Drawing, strokes: Some(3) };
        assert_eq!(serde_json::to_value(note).unwrap(), json!({"id": 4, "text": "Here", "author": "Sam", "spots": [{"kind": "drawing"}], "kind": "drawing", "strokes": 3}));
    }

    #[test]
    fn tools_read_from_the_names_the_page_sends() {
        assert_eq!(serde_json::from_value::<Tool>(json!("pen")).unwrap(), Tool::Pen);
        assert_eq!(serde_json::from_value::<TargetKind>(json!("region")).unwrap(), TargetKind::Region);
    }
}
