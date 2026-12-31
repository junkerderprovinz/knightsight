//! The words the core says itself, outside the page: the label over the frame, the pinboard's
//! hints, the tray menu, the own desk's password prompt, the names of a region or a screen and
//! the saved notes page. They follow the language of the person's Windows and match the page's
//! own strings.

use knightsight_overlay::Words;

use crate::keys::Hotkey;
use crate::snapshot::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// The language for a tag such as de-AT, English for anything but German.
    pub fn of(tag: &str) -> Lang {
        if tag.get(..2).is_some_and(|two| two.eq_ignore_ascii_case("de")) { Lang::De } else { Lang::En }
    }

    pub(crate) fn say<'a>(self, english: &'a str, deutsch: &'a str) -> &'a str {
        match self {
            Lang::En => english,
            Lang::De => deutsch,
        }
    }

    pub fn code(self) -> &'static str {
        self.say("en", "de")
    }

    /// The name the save dialog suggests for the notes page.
    pub fn file_name(self) -> &'static str {
        self.say("knightsight-notes.html", "knightsight-notizen.html")
    }

    /// What the save dialog calls the notes page.
    pub fn file_kind(self) -> &'static str {
        self.say("Pinboard notes", "Pinnwand-Notizen")
    }

    pub fn region(self, width: i32, height: i32) -> String {
        format!("{} {width} x {height}", self.say("Region", "Bereich"))
    }

    pub fn screen(self, number: usize, width: i32, height: i32) -> String {
        format!("{} {number} ({width} x {height})", self.say("Screen", "Bildschirm"))
    }

    /// What each screen shows while the person picks one.
    pub fn screen_hint(self) -> &'static str {
        self.say("Click to share this screen", "Klick, um diesen Bildschirm freizugeben")
    }

    /// The label over the frame while the assistant works.
    pub fn doing(self, action: &Action) -> String {
        let label = match action {
            Action::Look => self.say("Taking a screenshot", "Macht gerade einen Screenshot"),
            Action::Click => self.say("Clicking", "Klickt gerade"),
            Action::RightClick => self.say("Right-clicking", "Klickt gerade mit rechts"),
            Action::DoubleClick => self.say("Double-clicking", "Doppelklickt gerade"),
            Action::Scroll => self.say("Scrolling", "Scrollt gerade"),
            Action::Type => self.say("Typing", "Tippt gerade"),
            Action::Key { keys } if keys.is_empty() => self.say("Pressing a key", "Drückt gerade eine Taste"),
            Action::Key { keys } => {
                let keys: Vec<String> = keys.iter().map(|key| self.key(key)).collect();
                return format!("{} {}", self.say("Pressing", "Drückt gerade"), keys.join("+"));
            }
        };
        label.to_owned()
    }

    fn key(self, key: &str) -> String {
        let key = key.trim().to_lowercase();
        let named = match (self, key.as_str()) {
            (Lang::De, "ctrl" | "control" | "strg") => "Strg",
            (Lang::De, "shift") => "Umschalt",
            (Lang::De, "pageup") => "Bild auf",
            (Lang::De, "pagedown") => "Bild ab",
            (Lang::De, "backspace") => "Rücktaste",
            (Lang::De, "delete" | "del") => "Entf",
            (Lang::En, "control" | "strg") => "Ctrl",
            (Lang::En, "pageup") => "Page Up",
            (Lang::En, "pagedown") => "Page Down",
            (_, "escape") => "Esc",
            _ => {
                let mut chars = key.chars();
                return chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default();
            }
        };
        named.to_owned()
    }

    /// The pinboard surface's hints.
    pub fn words(self) -> Words {
        Words {
            walk_up: self.say("Scroll up or press ↑ for the part around it", "Nach oben scrollen oder ↑ drücken für den Teil drumherum").to_owned(),
            no_parts: self
                .say(
                    "This window shows no elements here. Drag a box instead, just like with Area (B).",
                    "Dieses Fenster zeigt hier keine Elemente. Zieh einfach ein Rechteck auf, wie mit Bereich (B).",
                )
                .to_owned(),
            quotes: match self {
                Lang::En => ("\"".to_owned(), "\"".to_owned()),
                Lang::De => ("„".to_owned(), "“".to_owned()),
            },
            window: self.say("Pinboard", "Pinnwand").to_owned(),
        }
    }

    pub fn tray_show(self) -> &'static str {
        self.say("Show KnightSight", "KnightSight zeigen")
    }

    pub fn tray_stop(self) -> &'static str {
        self.say("Stop sharing", "Freigabe beenden")
    }

    /// What the desktop lists a global shortcut as, where it asks the person to allow it.
    pub fn shortcut(self, key: Hotkey) -> &'static str {
        match key {
            Hotkey::StopShare => self.tray_stop(),
            Hotkey::Pinboard => self.say("Pinboard", "Pinnwand"),
        }
    }

    pub fn tray_quit(self) -> &'static str {
        self.say("Quit", "Beenden")
    }

    /// Heads the password prompt of the own desk and its window.
    pub fn desk_title(self) -> &'static str {
        self.say("KnightSight: Own desk", "KnightSight: Eigener Desktop")
    }

    /// Asked in the Windows prompt that opens the own desk.
    pub fn desk_password(self) -> &'static str {
        self.say(
            "Please enter the password of your Windows account. Your PIN won't work here, and the password isn't stored.",
            "Gib bitte das Passwort deines Windows-Kontos ein. Die PIN geht hier nicht, und das Passwort wird nicht gespeichert.",
        )
    }

    /// Asked when Windows lacks the runtime the panel's window is drawn with.
    pub fn no_webview(self) -> &'static str {
        self.say(
            "KnightSight needs Microsoft Edge WebView2 to show its window, but it is missing here. It usually comes with Windows 10 and 11, and Microsoft offers it as a free download. Open the download page?",
            "KnightSight braucht Microsoft Edge WebView2 für sein Fenster, und das fehlt hier. Normalerweise ist es bei Windows 10 und 11 dabei, und Microsoft bietet es kostenlos zum Download an. Downloadseite öffnen?",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_follows_the_tag() {
        assert_eq!(Lang::of("de-AT"), Lang::De);
        assert_eq!(Lang::of("DE"), Lang::De);
        assert_eq!(Lang::of("en-GB"), Lang::En);
        assert_eq!(Lang::of(""), Lang::En);
    }

    #[test]
    fn a_region_and_a_screen_are_named_as_the_page_names_them() {
        assert_eq!(Lang::En.region(960, 540), "Region 960 x 540");
        assert_eq!(Lang::De.screen(2, 1920, 1080), "Bildschirm 2 (1920 x 1080)");
    }

    #[test]
    fn the_desktop_lists_the_shortcuts_in_the_persons_words() {
        assert_eq!(Lang::En.shortcut(Hotkey::StopShare), "Stop sharing");
        assert_eq!(Lang::De.shortcut(Hotkey::Pinboard), "Pinnwand");
    }

    #[test]
    fn the_pinboards_own_window_is_titled_in_the_persons_words() {
        assert_eq!(Lang::De.words().window, "Pinnwand");
    }

    #[test]
    fn the_password_prompt_rules_out_the_pin_in_both_languages() {
        for lang in [Lang::En, Lang::De] {
            assert!(lang.desk_password().contains("PIN"));
            assert!(lang.desk_password().contains("Windows"));
        }
    }

    #[test]
    fn the_label_says_what_the_assistant_does() {
        assert_eq!(Lang::En.doing(&Action::Look), "Taking a screenshot");
        assert_eq!(Lang::De.doing(&Action::RightClick), "Klickt gerade mit rechts");
        assert_eq!(Lang::En.doing(&Action::Key { keys: Vec::new() }), "Pressing a key");
    }

    #[test]
    fn keys_are_named_in_the_persons_words() {
        let keys = |list: &[&str]| Action::Key { keys: list.iter().map(|k| k.to_string()).collect() };
        assert_eq!(Lang::En.doing(&keys(&["ctrl", "shift", "t"])), "Pressing Ctrl+Shift+T");
        assert_eq!(Lang::De.doing(&keys(&["ctrl", "shift", "pagedown"])), "Drückt gerade Strg+Umschalt+Bild ab");
        assert_eq!(Lang::En.doing(&keys(&["escape"])), "Pressing Esc");
    }

    #[test]
    fn german_hints_quote_the_german_way() {
        assert_eq!(Lang::De.words().quotes, ("„".to_owned(), "“".to_owned()));
        assert_eq!(Lang::En.words(), Words::default());
    }
}
