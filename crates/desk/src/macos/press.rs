//! Which clicks accessibility can carry out as a press, which works on a covered window in the
//! background, and what its answer to one means.

use std::time::Duration;

use super::roles::Node;

/// How long a press may take. One that opens a modal dialog answers only once that has closed
/// again.
pub const PATIENCE: Duration = Duration::from_secs(1);

/// How many elements up from the point the control may be, the one under the point included.
const REACH: usize = 5;

const CANNOT_COMPLETE: i32 = -25204;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Pressed,
    /// Nothing happened, so a real click may follow.
    Untouched,
    /// The press may have arrived, and a second one could act twice.
    Unclear,
}

/// The control a click at the point is meant for, among the element there and those above it.
/// Text, pictures and groups pass a click on to the control they are part of. Anything else,
/// such as a text field or a list, needs to know where it was clicked or takes the focus. A menu
/// comes to the front even for a press, and some that a press opened take no clicks.
pub fn control<T>(upward: impl IntoIterator<Item = (T, Node)>, (x, y): (i32, i32)) -> Option<T> {
    let (element, node) = upward.into_iter().take(REACH).find(|(_, node)| !matches!(node.role.as_str(), "AXStaticText" | "AXImage" | "AXGroup" | "AXHeading"))?;
    let presses = matches!(node.role.as_str(), "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXLink" | "AXDisclosureTriangle");
    (presses && node.enabled && node.frame.contains(x, y)).then_some(element)
}

/// What the error a press came back with says about it. An app that runs a modal dialog inside
/// the press answers too late, while one that quits over it drops the connection at once.
pub fn answer(error: i32, waited: Duration) -> Answer {
    match error {
        0 => Answer::Pressed,
        // The system may give up a moment before the time is over.
        CANNOT_COMPLETE if waited >= PATIENCE * 9 / 10 => Answer::Pressed,
        CANNOT_COMPLETE => Answer::Unclear,
        _ => Answer::Untouched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;

    const AT: (i32, i32) = (50, 20);

    fn node(role: &str) -> Node {
        Node { role: role.into(), frame: Rect::new(0, 0, 100, 40), enabled: true, ..Node::default() }
    }

    fn pressed(roles: &[&str]) -> Option<String> {
        control(roles.iter().map(|role| (role.to_string(), node(role))), AT)
    }

    #[test]
    fn a_control_under_the_point_is_pressed() {
        for role in ["AXButton", "AXCheckBox", "AXRadioButton", "AXLink", "AXDisclosureTriangle"] {
            assert_eq!(pressed(&[role, "AXWindow"]).as_deref(), Some(role));
        }
    }

    #[test]
    fn the_words_and_pictures_inside_a_control_press_it() {
        assert_eq!(pressed(&["AXStaticText", "AXButton"]).as_deref(), Some("AXButton"));
        assert_eq!(pressed(&["AXImage", "AXGroup", "AXButton"]).as_deref(), Some("AXButton"));
        assert_eq!(pressed(&["AXStaticText", "AXHeading", "AXLink", "AXWebArea"]).as_deref(), Some("AXLink"));
    }

    #[test]
    fn a_click_that_sets_the_focus_or_depends_on_its_spot_stays_a_click() {
        for role in ["AXTextField", "AXTextArea", "AXComboBox", "AXPopUpButton", "AXMenuButton", "AXMenuItem", "AXWebArea", "AXList", "AXTable", "AXOutline", "AXRow", "AXCell", "AXSlider", "AXScrollArea", "AXWindow"] {
            assert_eq!(pressed(&[role]), None, "{role}");
            assert_eq!(pressed(&["AXStaticText", role, "AXButton"]), None, "text in {role}");
        }
    }

    #[test]
    fn a_control_far_above_the_point_is_not_the_one_meant() {
        assert_eq!(pressed(&["AXStaticText", "AXGroup", "AXGroup", "AXGroup", "AXLink"]).as_deref(), Some("AXLink"));
        assert_eq!(pressed(&["AXStaticText", "AXGroup", "AXGroup", "AXGroup", "AXGroup", "AXLink"]), None);
        assert_eq!(pressed(&["AXGroup"]), None);
    }

    #[test]
    fn a_greyed_control_is_not_pressed() {
        assert_eq!(control([((), Node { enabled: false, ..node("AXButton") })], AT), None);
    }

    #[test]
    fn a_control_that_lies_elsewhere_is_not_pressed() {
        assert_eq!(control([((), Node { frame: Rect::new(200, 0, 100, 40), ..node("AXButton") })], AT), None);
    }

    #[test]
    fn a_press_that_succeeds_is_done() {
        assert_eq!(answer(0, Duration::from_millis(5)), Answer::Pressed);
    }

    // -25206 is an action the element does not offer, -25202 an element that is gone.
    #[test]
    fn a_press_turned_down_leaves_the_control_untouched() {
        for error in [-25200, -25202, -25206, -25211] {
            assert_eq!(answer(error, Duration::from_millis(5)), Answer::Untouched, "{error}");
        }
    }

    #[test]
    fn a_press_still_unanswered_at_the_timeout_has_arrived() {
        assert_eq!(answer(-25204, PATIENCE), Answer::Pressed);
        assert_eq!(answer(-25204, PATIENCE - Duration::from_millis(20)), Answer::Pressed);
    }

    #[test]
    fn a_connection_lost_during_the_press_leaves_it_unclear() {
        assert_eq!(answer(-25204, Duration::from_millis(5)), Answer::Unclear);
    }
}
