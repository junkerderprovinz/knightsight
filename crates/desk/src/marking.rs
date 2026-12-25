//! Single elements of the share for the pinboard to point at. The app draws the marks; this is
//! the reading underneath: which element lies under the pointer, the one around it, and the
//! words that name it.

pub use knightsight_protocol::MarkedElement;

use crate::geometry::Rect;

/// The most steps a path names, the window included.
const LONGEST_PATH: usize = 5;

/// What the pinboard asks of a desk to let the person mark single elements.
pub trait Marking {
    /// Every element of the share in screen pixels, topmost window first, so a menu comes
    /// before the window that owns it. `None` when the walk broke.
    fn parts(&self) -> Option<Vec<Part>>;
}

/// One element of the shared window. Unlike a look's controls it includes the containers, since
/// a mark may grow out to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The type in English words, such as "menu item".
    pub kind: String,
    /// The type in the words of the person's Windows, empty when it has none.
    pub local: String,
    pub name: String,
    pub bounds: Rect,
    /// The element it hangs from in the same list, `None` for a window.
    pub parent: Option<usize>,
    /// Counts the windows from the top.
    pub layer: usize,
}

/// The element a mark sits on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// What the round tells the assistant, its path in English.
    pub element: MarkedElement,
    /// The path in the person's words.
    pub shown: String,
    /// The element alone in the person's words.
    pub own: String,
}

/// The smallest element under the point in the topmost window that has one there. Of two the
/// same size the later one wins, which the walk met deeper down.
pub fn at(parts: &[Part], x: i32, y: i32) -> Option<usize> {
    let extent = |r: Rect| i64::from(r.width) * i64::from(r.height);
    let mut best: Option<usize> = None;
    for (i, part) in parts.iter().enumerate() {
        if !part.bounds.contains(x, y) {
            continue;
        }
        let better = match best.map(|b| &parts[b]) {
            None => true,
            Some(b) => part.layer < b.layer || part.layer == b.layer && extent(part.bounds) <= extent(b.bounds),
        };
        if better {
            best = Some(i);
        }
    }
    best
}

/// The element around this one, skipping those that cover exactly the same box, so every step
/// up shows. `None` above the window.
pub fn up(parts: &[Part], i: usize) -> Option<usize> {
    let mut p = parts[i].parent;
    while let Some(around) = p {
        if parts[around].bounds != parts[i].bounds {
            return Some(around);
        }
        p = parts[around].parent;
    }
    None
}

/// One step back from `current` towards `hit`, the element first found under the pointer.
pub fn down(parts: &[Part], hit: usize, current: usize) -> usize {
    let mut below = hit;
    let mut i = Some(hit);
    while let Some(step) = i.filter(|&step| step != current) {
        below = step;
        i = up(parts, step);
    }
    below
}

/// The window, the named elements in between and the element itself. `quote` sets a name in
/// the quotation marks of the person's language.
pub fn describe(parts: &[Part], i: usize, quote: impl Fn(&str) -> String) -> Target {
    let mut chain = Vec::new();
    let mut at = Some(i);
    while let Some(step) = at {
        let part = &parts[step];
        if step == i || part.parent.is_none() || !part.name.is_empty() {
            chain.insert(0, part);
        }
        at = part.parent;
    }
    // A step that repeats the name above it, as Chromium's panes do with the window's title,
    // tells nothing new.
    for k in (1..chain.len().saturating_sub(1)).rev() {
        if chain[k].name == chain[k - 1].name {
            chain.remove(k);
        }
    }
    if chain.len() > LONGEST_PATH {
        chain.drain(1..chain.len() - LONGEST_PATH + 1);
    }
    let path: Vec<String> = chain.iter().map(|p| step(&p.kind, &p.name, english)).collect();
    let shown: Vec<String> = chain.iter().map(|p| self::shown(p, &quote)).collect();
    Target {
        element: MarkedElement { role: parts[i].kind.clone(), name: parts[i].name.clone(), path: path.join(" > ") },
        own: shown.last().cloned().unwrap_or_default(),
        shown: shown.join(" > "),
    }
}

/// The element alone, in the words of the person's Windows.
pub fn shown(part: &Part, quote: impl Fn(&str) -> String) -> String {
    let kind = if part.local.is_empty() { &part.kind } else { &part.local };
    step(kind, &part.name, quote)
}

fn step(kind: &str, name: &str, quote: impl Fn(&str) -> String) -> String {
    if name.is_empty() { kind.to_owned() } else { format!("{kind} {}", quote(name)) }
}

fn english(name: &str) -> String {
    format!("\"{name}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: &str, name: &str, parent: Option<usize>, layer: usize, [x, y, width, height]: [i32; 4]) -> Part {
        Part { kind: kind.into(), local: String::new(), name: name.into(), bounds: Rect::new(x, y, width, height), parent, layer }
    }

    fn english(name: &str) -> String {
        format!("\"{name}\"")
    }

    fn german(name: &str) -> String {
        format!("„{name}“")
    }

    // A Notepad window with its File menu open above it.
    fn notepad() -> Vec<Part> {
        vec![
            node("menu", "File", None, 0, [10, 40, 200, 300]),
            node("menu item", "Save", Some(0), 0, [12, 80, 196, 24]),
            node("window", "notes.txt - Notepad", None, 1, [0, 0, 800, 600]),
            node("pane", "", Some(2), 1, [0, 30, 800, 570]),
            node("menu bar", "Application", Some(3), 1, [0, 30, 800, 24]),
            node("menu item", "Edit", Some(4), 1, [50, 30, 40, 24]),
            node("document", "Text editor", Some(3), 1, [0, 54, 800, 546]),
            node("pane", "", Some(6), 1, [0, 54, 800, 546]),
            node("button", "", Some(7), 1, [780, 54, 20, 20]),
        ]
    }

    #[test]
    fn the_smallest_element_under_the_pointer_is_found() {
        let parts = notepad();
        assert_eq!(at(&parts, 60, 35), Some(5));
        assert_eq!(at(&parts, 500, 35), Some(4));
        assert_eq!(at(&parts, 790, 60), Some(8));
    }

    #[test]
    fn an_open_menu_comes_before_the_window_under_it() {
        assert_eq!(at(&notepad(), 100, 90), Some(1));
    }

    #[test]
    fn of_two_elements_the_same_size_the_deeper_one_is_found() {
        assert_eq!(at(&notepad(), 400, 300), Some(7));
    }

    #[test]
    fn a_point_outside_every_element_finds_nothing() {
        assert_eq!(at(&notepad(), 900, 900), None);
    }

    #[test]
    fn walking_up_skips_an_element_of_the_same_size() {
        let parts = notepad();
        assert_eq!(up(&parts, 8), Some(7));
        assert_eq!(up(&parts, 7), Some(3));
        assert_eq!(up(&parts, 2), None);
        assert_eq!(up(&parts, 0), None);
    }

    #[test]
    fn walking_down_returns_towards_the_first_element_found() {
        let parts = notepad();
        assert_eq!(down(&parts, 8, 3), 7);
        assert_eq!(down(&parts, 8, 7), 8);
        assert_eq!(down(&parts, 8, 8), 8);
    }

    #[test]
    fn the_path_names_the_window_and_the_named_steps_down_to_the_element() {
        let target = describe(&notepad(), 5, english);
        assert_eq!(target.element.role, "menu item");
        assert_eq!(target.element.name, "Edit");
        assert_eq!(target.element.path, "window \"notes.txt - Notepad\" > menu bar \"Application\" > menu item \"Edit\"");
    }

    #[test]
    fn a_nameless_element_goes_by_its_type() {
        assert_eq!(describe(&notepad(), 8, english).element.path, "window \"notes.txt - Notepad\" > document \"Text editor\" > button");
    }

    #[test]
    fn a_path_in_a_menu_starts_at_the_menu() {
        assert_eq!(describe(&notepad(), 1, english).element.path, "menu \"File\" > menu item \"Save\"");
    }

    #[test]
    fn a_step_that_repeats_the_name_above_it_is_left_out() {
        let parts = vec![
            node("window", "Quest Log", None, 0, [0, 0, 900, 700]),
            node("pane", "Quest Log", Some(0), 0, [0, 30, 900, 670]),
            node("document", "Quest Log", Some(1), 0, [0, 30, 900, 670]),
            node("button", "Add", Some(2), 0, [800, 80, 60, 36]),
        ];
        assert_eq!(describe(&parts, 3, english).element.path, "window \"Quest Log\" > button \"Add\"");
    }

    #[test]
    fn a_long_path_keeps_the_window_and_the_steps_nearest_the_element() {
        let mut parts = vec![node("window", "Deep", None, 0, [0, 0, 900, 900])];
        for i in 1..=7 {
            parts.push(node("group", &format!("Level {i}"), Some(i - 1), 0, [i as i32, i as i32, 900 - 2 * i as i32, 900 - 2 * i as i32]));
        }
        assert_eq!(describe(&parts, 7, english).element.path, "window \"Deep\" > group \"Level 4\" > group \"Level 5\" > group \"Level 6\" > group \"Level 7\"");
    }

    #[test]
    fn the_shown_path_uses_the_words_of_the_persons_windows() {
        let mut parts = vec![node("window", "Editor", None, 0, [0, 0, 400, 300]), node("button", "Speichern", Some(0), 0, [10, 10, 80, 24])];
        parts[0].local = "Fenster".into();
        parts[1].local = "Schaltfläche".into();
        let target = describe(&parts, 1, german);
        assert_eq!(target.shown, "Fenster „Editor“ > Schaltfläche „Speichern“");
        assert_eq!(target.own, "Schaltfläche „Speichern“");
        assert_eq!(target.element.path, "window \"Editor\" > button \"Speichern\"");
        assert_eq!(shown(&parts[1], german), "Schaltfläche „Speichern“");
    }
}
