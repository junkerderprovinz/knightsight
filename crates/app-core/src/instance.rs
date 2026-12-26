//! One panel at a time, shared with 1.x through the mutex it holds, so the two never fight
//! over the pipe. A second start brings the running panel forward and ends.

/// The mutex 1.x holds for as long as its panel runs.
pub const MUTEX: &str = r"Local\KnightSightPanel";

/// The window class of the panel's main window, which tells it from the pinboard's bar.
pub const PANEL_CLASS: &str = "KnightSightPanel";

/// The panel's window title, which names the version as 1.x's title bar did.
pub fn panel_title(version: &str) -> String {
    format!("KnightSight {version}")
}

/// Whether a top-level window is the panel of a KnightSight that already runs, this version's
/// or one of 1.x, which every release titled plainly "KnightSight".
pub fn is_panel(title: &str, class: &str) -> bool {
    let named = title == "KnightSight" || title.strip_prefix("KnightSight ").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    named && (class == PANEL_CLASS || class.starts_with("WindowsForms10."))
}

#[cfg(test)]
mod tests {
    use super::is_panel;

    #[test]
    fn the_panel_of_either_version_is_found_by_title_and_class() {
        assert!(is_panel("KnightSight", "KnightSightPanel"));
        assert!(is_panel("KnightSight", "WindowsForms10.Window.8.app.0.141b42a_r9_ad1"));
    }

    #[test]
    fn the_panel_is_found_with_its_version_in_the_title() {
        assert!(is_panel(&super::panel_title("2.0.1"), "KnightSightPanel"));
        assert!(!is_panel(&super::panel_title("2.0.1"), "Tauri Window"));
        assert!(!is_panel("KnightSight Notes", "KnightSightPanel"));
    }

    #[test]
    fn the_bar_and_strangers_are_not_the_panel() {
        assert!(!is_panel("KnightSight", "Tauri Window"));
        assert!(!is_panel("KnightSight - Firefox", "MozillaWindowClass"));
        assert!(!is_panel("Notes", "KnightSightPanel"));
    }
}
