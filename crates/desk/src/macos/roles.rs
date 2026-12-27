//! What the accessibility tree of a Mac window says about its nodes, read into the closed set
//! of roles a look lists and into the words the pinboard names a part by.

use crate::geometry::{Found, Rect};

const LONGEST_NAME: usize = 80;

/// One node as accessibility reports it, in screen points.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub role: String,
    pub subrole: Option<String>,
    /// The role of the node it hangs under, which tells a tab from a radio button.
    pub parent: Option<String>,
    pub title: Option<String>,
    pub label: Option<String>,
    /// The words of static text. An edit field's value is what someone typed, so it is never read.
    pub text: Option<String>,
    pub frame: Rect,
    pub enabled: bool,
}

/// The role a look reports for a node, or `None` for panes, groups and the like, which no one
/// clicks.
pub fn role(node: &Node) -> Option<&'static str> {
    Some(match node.role.as_str() {
        "AXButton" | "AXMenuButton" | "AXDisclosureTriangle" => "button",
        "AXLink" => "link",
        "AXTextField" | "AXTextArea" => "edit",
        "AXComboBox" | "AXPopUpButton" => "combobox",
        "AXCheckBox" => "checkbox",
        "AXRadioButton" if node.parent.as_deref() == Some("AXTabGroup") || node.subrole.as_deref() == Some("AXTabButton") => "tab",
        "AXRadioButton" => "radio",
        "AXMenuItem" => "menuitem",
        "AXRow" if node.subrole.as_deref() == Some("AXOutlineRow") => "treeitem",
        "AXRow" => "listitem",
        "AXSlider" => "slider",
        "AXStaticText" => "text",
        _ => return None,
    })
}

pub fn is_password(subrole: Option<&str>) -> bool {
    subrole == Some("AXSecureTextField")
}

/// What a node is called, on one line and cut to a length that fits a list.
pub fn name(node: &Node, role: &str) -> Option<String> {
    if is_password(node.subrole.as_deref()) {
        return None;
    }
    let candidates = if role == "text" { [&node.text, &node.title, &node.label] } else { [&node.title, &node.label, &None] };
    candidates.into_iter().flatten().map(|raw| one_line(raw)).find(|name| !name.is_empty())
}

pub fn one_line(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect()
}

/// The nodes a look lists, with their roles and names. Text without words and a greyed control
/// without a name tell the assistant nothing.
pub fn found(nodes: &[Node]) -> Vec<Found> {
    nodes
        .iter()
        .filter_map(|node| {
            let role = role(node)?;
            let name = name(node, role);
            if name.is_none() && (role == "text" || !node.enabled) {
                return None;
            }
            Some(Found { role: role.to_owned(), name: name.unwrap_or_default(), bounds: node.frame })
        })
        .collect()
}

/// A role such as `AXMenuItem` in plain English words, "menu item".
pub fn kind(role: &str) -> String {
    let bare = role.strip_prefix("AX").unwrap_or(role);
    let mut words = String::new();
    for (i, c) in bare.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry;

    fn node(role: &str) -> Node {
        Node { role: role.into(), enabled: true, ..Node::default() }
    }

    fn with(role: &str, subrole: Option<&str>, parent: Option<&str>) -> Node {
        Node { subrole: subrole.map(Into::into), parent: parent.map(Into::into), ..node(role) }
    }

    fn button(title: &str, x: i32, y: i32, width: i32, height: i32) -> Node {
        Node { title: Some(title.into()), frame: Rect::new(x, y, width, height), ..node("AXButton") }
    }

    #[test]
    fn roles_map_onto_the_closed_set() {
        let roles = [
            (with("AXButton", None, None), Some("button")),
            (with("AXButton", Some("AXCloseButton"), None), Some("button")),
            (with("AXDisclosureTriangle", None, None), Some("button")),
            (with("AXLink", None, None), Some("link")),
            (with("AXTextField", None, None), Some("edit")),
            (with("AXTextArea", None, None), Some("edit")),
            (with("AXTextField", Some("AXSecureTextField"), None), Some("edit")),
            (with("AXCheckBox", Some("AXSwitch"), None), Some("checkbox")),
            (with("AXRadioButton", None, None), Some("radio")),
            (with("AXRadioButton", None, Some("AXTabGroup")), Some("tab")),
            (with("AXRadioButton", Some("AXTabButton"), None), Some("tab")),
            (with("AXPopUpButton", None, None), Some("combobox")),
            (with("AXComboBox", None, None), Some("combobox")),
            (with("AXMenuItem", None, None), Some("menuitem")),
            (with("AXRow", None, None), Some("listitem")),
            (with("AXRow", Some("AXOutlineRow"), None), Some("treeitem")),
            (with("AXSlider", None, None), Some("slider")),
            (with("AXStaticText", None, None), Some("text")),
            (with("AXGroup", None, None), None),
            (with("AXScrollArea", None, None), None),
            (with("AXWindow", None, None), None),
            (with("AXImage", None, None), None),
            (with("AXWebArea", None, None), None),
        ];
        for (node, expected) in roles {
            assert_eq!(role(&node), expected, "{} {:?}", node.role, node.subrole);
        }
    }

    #[test]
    fn a_name_is_trimmed_onto_one_line_and_cut() {
        assert_eq!(name(&Node { title: Some("  Save\n now ".into()), ..node("AXButton") }, "button").as_deref(), Some("Save now"));
        assert_eq!(name(&Node { title: Some(String::new()), label: Some("Close".into()), ..node("AXButton") }, "button").as_deref(), Some("Close"));
        let long = "word ".repeat(40);
        assert_eq!(name(&Node { title: Some(long), ..node("AXLink") }, "link").map(|n| n.chars().count()), Some(80));
        assert_eq!(name(&Node { title: Some(" \n ".into()), ..node("AXButton") }, "button"), None);
    }

    #[test]
    fn static_text_is_named_by_its_words() {
        assert_eq!(name(&Node { text: Some("Quest Log".into()), ..node("AXStaticText") }, "text").as_deref(), Some("Quest Log"));
    }

    #[test]
    fn an_edit_field_never_names_what_is_typed_and_a_password_field_gives_nothing() {
        assert_eq!(name(&Node { text: Some("my draft".into()), ..node("AXTextField") }, "edit"), None);
        assert_eq!(name(&Node { label: Some("Search".into()), text: Some("my draft".into()), ..node("AXTextField") }, "edit").as_deref(), Some("Search"));
        let password = Node { title: Some("Password".into()), label: Some("Password".into()), ..with("AXTextField", Some("AXSecureTextField"), None) };
        assert_eq!(name(&password, "edit"), None);
        assert_eq!(found(&[password]), vec![Found { role: "edit".into(), name: String::new(), bounds: Rect::default() }]);
    }

    #[test]
    fn what_cannot_be_clicked_or_tells_nothing_is_left_out() {
        let listed = found(&[
            Node { title: Some("Pane".into()), ..node("AXGroup") },
            Node { enabled: false, ..node("AXButton") },
            node("AXStaticText"),
            Node { enabled: false, ..button("Greyed", 0, 0, 40, 20) },
            node("AXButton"),
        ]);
        assert_eq!(listed.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Greyed", ""]);
    }

    // Two picture pixels to the point, as on a Retina screen.
    #[test]
    fn elements_land_in_picture_coordinates_cut_to_the_share() {
        let area = Rect::new(100, 200, 784, 600);
        let listed = geometry::arrange(&found(&[button("Inside", 110, 210, 40, 20), button("Across", 860, 780, 50, 50)]), area, 2.0);
        let shown: Vec<_> = listed.iter().map(|e| (e.r#ref.as_str(), e.name.as_str(), e.x, e.y, e.width, e.height)).collect();
        assert_eq!(shown, [("e1", "Inside", 20, 20, 80, 40), ("e2", "Across", 1520, 1160, 48, 40)]);
    }

    #[test]
    fn a_role_reads_as_plain_words() {
        assert_eq!(kind("AXMenuItem"), "menu item");
        assert_eq!(kind("AXButton"), "button");
        assert_eq!(kind("AXWindow"), "window");
        assert_eq!(kind("AXPopUpButton"), "pop up button");
    }
}
