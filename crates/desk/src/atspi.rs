//! The controls of a window, read from its application's accessibility tree over AT-SPI. A look
//! goes out with its picture alone when there is no accessibility bus or the tree cannot be read.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use zbus::blocking::{Connection, connection};
use zbus::export::serde::Serialize;
use zbus::zvariant::{DynamicDeserialize, DynamicType, OwnedObjectPath, OwnedValue};

use crate::geometry::{Found, Rect};
use crate::marking::Part;

const BUDGET: Duration = Duration::from_millis(1500);
/// So that one application that hangs cannot eat the whole budget.
const CALL: Duration = Duration::from_millis(400);
const LONGEST_NAME: usize = 80;
const MOST_NODES: usize = 4000;
/// How much larger than its frame a window's picture may come, in all and from one axis to the
/// other, as a shadow hangs a little lower than wide.
const SHADOW: i32 = 160;
const SHADOW_SKEW: i32 = 24;

const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
/// Extents count from the top left corner of the node's window.
const WINDOW_COORDS: u32 = 1;

/// The AT-SPI roles a look tells apart, by their numbers on the bus.
mod role {
    pub const CHECK_BOX: u32 = 7;
    pub const CHECK_MENU_ITEM: u32 = 8;
    pub const COMBO_BOX: u32 = 11;
    pub const DIALOG: u32 = 16;
    pub const FRAME: u32 = 23;
    pub const LABEL: u32 = 29;
    pub const LIST_ITEM: u32 = 32;
    pub const MENU_ITEM: u32 = 35;
    pub const PAGE_TAB: u32 = 37;
    pub const PASSWORD_TEXT: u32 = 40;
    pub const PUSH_BUTTON: u32 = 43;
    pub const RADIO_BUTTON: u32 = 44;
    pub const RADIO_MENU_ITEM: u32 = 45;
    pub const SLIDER: u32 = 51;
    pub const SPIN_BUTTON: u32 = 52;
    pub const TEXT: u32 = 61;
    pub const TOGGLE_BUTTON: u32 = 62;
    pub const WINDOW: u32 = 69;
    pub const ENTRY: u32 = 79;
    pub const HEADING: u32 = 83;
    pub const LINK: u32 = 88;
    pub const TREE_ITEM: u32 = 91;
    pub const STATIC: u32 = 116;
    pub const PUSH_BUTTON_MENU: u32 = 129;
    pub const SWITCH: u32 = 130;
}

/// AT-SPI states, by their bit in the state set.
mod state {
    pub const DEFUNCT: u32 = 6;
    pub const EDITABLE: u32 = 7;
    pub const ENABLED: u32 = 8;
    pub const SENSITIVE: u32 = 24;
    pub const SHOWING: u32 = 25;
}

/// What these hold is part of them, such as a button's label, and would only be listed twice.
const LEAVES: [&str; 7] = ["button", "link", "edit", "checkbox", "radio", "slider", "text"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct States([u32; 2]);

impl States {
    fn has(self, state: u32) -> bool {
        self.0[(state / 32) as usize] >> (state % 32) & 1 == 1
    }
}

/// The role a look reports, `None` for one it leaves out. A text that can be edited is a field.
fn kind(role: u32, states: States) -> Option<&'static str> {
    use role::*;
    Some(match role {
        PUSH_BUTTON | TOGGLE_BUTTON | PUSH_BUTTON_MENU => "button",
        LINK => "link",
        ENTRY | PASSWORD_TEXT | SPIN_BUTTON => "edit",
        TEXT if states.has(state::EDITABLE) => "edit",
        CHECK_BOX | SWITCH => "checkbox",
        RADIO_BUTTON => "radio",
        COMBO_BOX => "combobox",
        MENU_ITEM | CHECK_MENU_ITEM | RADIO_MENU_ITEM => "menuitem",
        PAGE_TAB => "tab",
        LIST_ITEM => "listitem",
        TREE_ITEM => "treeitem",
        SLIDER => "slider",
        TEXT | LABEL | STATIC | HEADING => "text",
        _ => return None,
    })
}

/// A control without a name goes in only while it can be used, and a text only when it says
/// more than the control it sits in. GTK 4 marks a usable control sensitive without enabled.
fn worth_listing(kind: &str, name: &str, states: States, inside: &str) -> bool {
    if kind == "text" {
        return !name.is_empty() && name != inside;
    }
    !name.is_empty() || states.has(state::ENABLED) || states.has(state::SENSITIVE)
}

/// The name on one line, cut to the length a look sends.
fn clean(name: &str) -> String {
    let line = name.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(LONGEST_NAME).collect::<String>().trim_end().to_owned()
}

/// A top-level node of an application: a frame, window or dialog.
#[derive(Debug, Clone, PartialEq)]
struct Frame {
    name: String,
    extents: Rect,
    node: Node,
}

/// Whether a frame shows in a picture of this size: as large as the frame, or larger by a
/// shadow about as wide on every side.
fn fits(extents: Rect, (width, height): (i32, i32)) -> bool {
    let (dw, dh) = (width - extents.width, height - extents.height);
    (-2..=SHADOW).contains(&dw) && (-2..=SHADOW).contains(&dh) && (dw - dh).abs() <= SHADOW_SKEW
}

/// The frame that shows the window, `None` while it stays unclear. A title, where there is one,
/// decides between frames of the same size.
fn pick_frame<'f>(frames: &'f [Frame], title: Option<&str>, size: (i32, i32)) -> Option<&'f Frame> {
    let fitting = |f: &&Frame| fits(f.extents, size);
    let named = |f: &&Frame| title.is_some_and(|t| f.name == t);
    let groups: [Vec<&Frame>; 3] = [frames.iter().filter(|f| named(f) && fitting(f)).collect(), frames.iter().filter(named).collect(), frames.iter().filter(fitting).collect()];
    if let Some(&[only]) = groups.iter().map(Vec::as_slice).find(|group| group.len() == 1) {
        return Some(only);
    }
    match frames {
        [only] if title.is_some() => Some(only),
        _ => None,
    }
}

/// The controls of one window, in the coordinates of that window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controls {
    /// The window's name in the tree, which is its title.
    pub title: String,
    /// Where the window's frame lies in its own coordinates. A client-side shadow puts it off
    /// the origin.
    pub frame: Rect,
    pub found: Vec<Found>,
}

impl Controls {
    /// Where the window's own coordinates start in a picture of this size from the portal,
    /// which keeps some of the shadow around the window. The frame is taken to sit in its
    /// middle.
    pub fn cast_offset(&self, size: (i32, i32)) -> (i32, i32) {
        cast_offset(self.frame, size)
    }
}

/// Where a window's own coordinates start in a picture of this size from the portal, for a
/// window whose frame lies at `frame` in them.
pub fn cast_offset(frame: Rect, (width, height): (i32, i32)) -> (i32, i32) {
    ((width - frame.width) / 2 - frame.x, (height - frame.height) / 2 - frame.y)
}

/// The controls of the window of this size that process `pid` shows, or any process but this
/// one when it is not known. `title` decides between windows of the same size.
pub fn read(pid: Option<u32>, title: Option<&str>, size: (i32, i32)) -> Option<Controls> {
    let deadline = Instant::now() + BUDGET;
    let bus = Bus::connect().ok()?;
    let frames = bus.frames(pid).ok()?;
    let frame = pick_frame(&frames, title, size)?;
    Some(Controls { title: frame.name.clone(), frame: frame.extents, found: bus.walk(&frame.node, deadline) })
}

/// Every element of the same window as [`read`] picks, containers included, for the pinboard to
/// mark. Each part's parent comes before it.
pub fn parts(pid: Option<u32>, title: Option<&str>, size: (i32, i32)) -> Option<Vec<Part>> {
    let deadline = Instant::now() + BUDGET;
    let bus = Bus::connect().ok()?;
    let frames = bus.frames(pid).ok()?;
    let frame = pick_frame(&frames, title, size)?;
    Some(bus.walk_parts(frame, deadline))
}

/// The kind a part goes by, in English words.
fn english_kind(role_name: &str) -> &str {
    match role_name {
        "push button" | "toggle button" => "button",
        "frame" => "window",
        other => other,
    }
}

/// An accessible object: the bus name of its application and its path there.
type Node = (String, OwnedObjectPath);

struct Bus(Connection);

impl Bus {
    /// The accessibility bus is a bus of its own, which the session bus names.
    fn connect() -> zbus::Result<Bus> {
        let session = Connection::session()?;
        let address: String = session.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.a11y.Bus"), "GetAddress", &())?.body().deserialize()?;
        Ok(Bus(connection::Builder::address(address.as_str())?.method_timeout(CALL).build()?))
    }

    fn call<B, R>(&self, node: &Node, interface: &str, method: &str, body: &B) -> zbus::Result<R>
    where
        B: Serialize + DynamicType,
        R: for<'d> DynamicDeserialize<'d>,
    {
        self.0.call_method(Some(node.0.as_str()), node.1.as_str(), Some(interface), method, body)?.body().deserialize()
    }

    fn children(&self, node: &Node) -> zbus::Result<Vec<Node>> {
        self.call(node, ACCESSIBLE, "GetChildren", &())
    }

    fn role(&self, node: &Node) -> zbus::Result<u32> {
        self.call(node, ACCESSIBLE, "GetRole", &())
    }

    fn states(&self, node: &Node) -> zbus::Result<States> {
        let words: Vec<u32> = self.call(node, ACCESSIBLE, "GetState", &())?;
        Ok(States([words.first().copied().unwrap_or(0), words.get(1).copied().unwrap_or(0)]))
    }

    fn name(&self, node: &Node) -> zbus::Result<String> {
        let value: OwnedValue = self.call(node, "org.freedesktop.DBus.Properties", "Get", &(ACCESSIBLE, "Name"))?;
        Ok(String::try_from(value)?)
    }

    fn extents(&self, node: &Node) -> zbus::Result<Rect> {
        let (x, y, width, height): (i32, i32, i32, i32) = self.call(node, "org.a11y.atspi.Component", "GetExtents", &WINDOW_COORDS)?;
        Ok(Rect::new(x, y, width, height))
    }

    fn pid(&self, application: &str) -> zbus::Result<u32> {
        let bus = ("org.freedesktop.DBus".to_owned(), OwnedObjectPath::try_from("/org/freedesktop/DBus")?);
        self.call(&bus, "org.freedesktop.DBus", "GetConnectionUnixProcessID", &application)
    }

    /// The top-level nodes of process `pid`, or of every process but this one. An application
    /// that does not answer is passed over.
    fn frames(&self, pid: Option<u32>) -> zbus::Result<Vec<Frame>> {
        let own = std::process::id();
        let registry = ("org.a11y.atspi.Registry".to_owned(), OwnedObjectPath::try_from(ROOT)?);
        let mut frames = Vec::new();
        for application in self.children(&registry)? {
            let Ok(p) = self.pid(&application.0) else { continue };
            if p == own || pid.is_some_and(|pid| pid != p) {
                continue;
            }
            for node in self.children(&application).unwrap_or_default() {
                let Ok(role) = self.role(&node) else { continue };
                if ![role::FRAME, role::WINDOW, role::DIALOG].contains(&role) {
                    continue;
                }
                if let Ok(extents) = self.extents(&node) {
                    frames.push(Frame { name: self.name(&node).unwrap_or_default(), extents, node });
                }
            }
        }
        Ok(frames)
    }

    fn text(&self, node: &Node, method: &str) -> String {
        self.call(node, ACCESSIBLE, method, &()).unwrap_or_default()
    }

    fn walk_parts(&self, frame: &Frame, deadline: Instant) -> Vec<Part> {
        let mut parts = Vec::new();
        let mut queue = VecDeque::from([(frame.node.clone(), None)]);
        while let Some((node, parent)) = queue.pop_front() {
            if parts.len() >= MOST_NODES || Instant::now() > deadline {
                break;
            }
            let Ok(states) = self.states(&node) else { continue };
            let at_top = parent.is_none();
            if !at_top && (!states.has(state::SHOWING) || states.has(state::DEFUNCT)) {
                continue;
            }
            let bounds = if at_top { Ok(frame.extents) } else { self.extents(&node) };
            let Ok(bounds) = bounds.map(|b| b.intersect(frame.extents)) else { continue };
            let mut own = parent;
            if !bounds.is_empty() {
                let password = self.role(&node).is_ok_and(|role| role == role::PASSWORD_TEXT);
                let name = if password { String::new() } else { clean(&self.name(&node).unwrap_or_default()) };
                parts.push(Part { kind: english_kind(&self.text(&node, "GetRoleName")).to_owned(), local: self.text(&node, "GetLocalizedRoleName"), name, bounds, parent, layer: 0 });
                own = Some(parts.len() - 1);
            }
            for child in self.children(&node).unwrap_or_default() {
                queue.push_back((child, own));
            }
        }
        parts
    }

    /// The controls below a frame that the walk reaches before the deadline. Whatever is not
    /// showing is left out with all it holds. Breadth first, so a walk cut short has covered the
    /// whole window at the outer levels rather than one corner of it in depth.
    fn walk(&self, frame: &Node, deadline: Instant) -> Vec<Found> {
        let mut found = Vec::new();
        let mut queue = VecDeque::from([(frame.clone(), String::new())]);
        let mut visited = 0;
        while let Some((node, inside)) = queue.pop_front() {
            visited += 1;
            if visited > MOST_NODES || Instant::now() > deadline {
                break;
            }
            let Ok(states) = self.states(&node) else { continue };
            if &node != frame && (!states.has(state::SHOWING) || states.has(state::DEFUNCT)) {
                continue;
            }
            let Ok(role) = self.role(&node) else { continue };
            let mut around = inside;
            if let Some(kind) = kind(role, states) {
                // A password field gives away nothing but its role.
                let name = if role == role::PASSWORD_TEXT { String::new() } else { clean(&self.name(&node).unwrap_or_default()) };
                if worth_listing(kind, &name, states, &around)
                    && let Ok(bounds) = self.extents(&node)
                    && !bounds.is_empty()
                {
                    found.push(Found { role: kind.to_owned(), name: name.clone(), bounds });
                }
                if LEAVES.contains(&kind) {
                    continue;
                }
                if !name.is_empty() {
                    around = name;
                }
            }
            for child in self.children(&node).unwrap_or_default() {
                queue.push_back((child, around.clone()));
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(states: &[u32]) -> States {
        let mut set = States::default();
        for &s in states {
            set.0[(s / 32) as usize] |= 1 << (s % 32);
        }
        set
    }

    fn frame(name: &str, width: i32, height: i32) -> Frame {
        Frame { name: name.to_owned(), extents: Rect::new(0, 0, width, height), node: (format!(":1.{name}"), OwnedObjectPath::try_from(ROOT).unwrap()) }
    }

    #[test]
    fn a_text_counts_as_a_field_once_it_can_be_edited() {
        assert_eq!(kind(role::TEXT, States::default()), Some("text"));
        assert_eq!(kind(role::TEXT, with(&[state::EDITABLE])), Some("edit"));
        assert_eq!(kind(role::PUSH_BUTTON, States::default()), Some("button"));
        assert_eq!(kind(role::FRAME, States::default()), None);
    }

    #[test]
    fn a_nameless_control_is_listed_only_while_it_can_be_used() {
        assert!(!worth_listing("button", "", States::default(), ""));
        assert!(worth_listing("button", "", with(&[state::ENABLED]), ""));
        assert!(worth_listing("button", "", with(&[state::SENSITIVE]), ""));
        assert!(worth_listing("button", "Save", States::default(), ""));
    }

    #[test]
    fn a_text_that_repeats_its_control_is_left_out() {
        assert!(!worth_listing("text", "Save", with(&[state::ENABLED]), "Save"));
        assert!(!worth_listing("text", "", with(&[state::ENABLED]), ""));
        assert!(worth_listing("text", "Saved at noon", States::default(), "Save"));
    }

    #[test]
    fn a_name_goes_out_on_one_line_and_cut_short() {
        assert_eq!(clean("  Save\n as\tcopy  "), "Save as copy");
        assert_eq!(clean(&"ä".repeat(100)).chars().count(), LONGEST_NAME);
    }

    #[test]
    fn a_frame_fits_a_picture_its_size_or_larger_by_a_shadow() {
        assert!(fits(Rect::new(0, 0, 400, 300), (400, 300)));
        assert!(fits(Rect::new(26, 23, 400, 300), (452, 346)));
        assert!(!fits(Rect::new(0, 0, 400, 300), (800, 300)));
        assert!(!fits(Rect::new(0, 0, 400, 300), (300, 200)));
    }

    #[test]
    fn the_title_decides_between_frames_of_the_same_size() {
        let frames = [frame("Notes", 400, 300), frame("Draft", 400, 300)];
        assert_eq!(pick_frame(&frames, Some("Draft"), (400, 300)), Some(&frames[1]));
        assert_eq!(pick_frame(&frames, None, (400, 300)), None);
    }

    #[test]
    fn a_frame_of_the_right_size_is_taken_when_no_title_matches() {
        let frames = [frame("Notes", 400, 300), frame("Find", 200, 100)];
        assert_eq!(pick_frame(&frames, Some("Untitled"), (200, 100)), Some(&frames[1]));
        assert_eq!(pick_frame(&frames, None, (900, 900)), None);
    }

    #[test]
    fn the_only_frame_of_a_titled_window_is_taken_whatever_its_size() {
        let frames = [frame("Notes", 400, 300)];
        assert_eq!(pick_frame(&frames, Some("Notes - draft"), (900, 900)), Some(&frames[0]));
    }

    #[test]
    fn a_cast_with_a_shadow_has_the_frame_in_its_middle() {
        let controls = Controls { title: String::new(), frame: Rect::new(20, 10, 400, 300), found: Vec::new() };
        assert_eq!(controls.cast_offset((440, 340)), (0, 10));
        assert_eq!(controls.cast_offset((400, 300)), (-20, -10));
    }

    #[test]
    fn a_part_goes_by_the_kind_windows_would_name() {
        assert_eq!(english_kind("push button"), "button");
        assert_eq!(english_kind("frame"), "window");
        assert_eq!(english_kind("check box"), "check box");
    }

    #[test]
    fn a_state_is_read_from_its_bit() {
        let set = with(&[state::SHOWING, 33]);
        assert!(set.has(state::SHOWING));
        assert!(set.has(33));
        assert!(!set.has(state::DEFUNCT));
    }
}
