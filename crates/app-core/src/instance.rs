//! One panel at a time, shared with 1.x through the mutex it holds, so the two never fight
//! over the pipe. A second start brings the running panel forward and ends.

/// The mutex 1.x holds for as long as its panel runs.
pub const MUTEX: &str = r"Local\KnightSightPanel";

/// The window class of the panel's main window, which tells it from the pinboard's bar.
pub const PANEL_CLASS: &str = "KnightSightPanel";

/// Whether a top-level window is the panel of a KnightSight that already runs, this version's
/// or one of 1.x, which every release titled the same.
pub fn is_panel(title: &str, class: &str) -> bool {
    title == "KnightSight" && (class == PANEL_CLASS || class.starts_with("WindowsForms10."))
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
    fn the_bar_and_strangers_are_not_the_panel() {
        assert!(!is_panel("KnightSight", "Tauri Window"));
        assert!(!is_panel("KnightSight - Firefox", "MozillaWindowClass"));
        assert!(!is_panel("Notes", "KnightSightPanel"));
    }
}
