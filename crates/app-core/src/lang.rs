//! The words the core says itself, outside the page: the label over the frame, the pinboard's
//! hints, the tray menu, the own desk's password prompt, the names of a region or a screen and
//! the saved notes page. They follow the language picked in the panel, the system's until then,
//! and match the page's own strings.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use knightsight_overlay::Words;

use crate::keys::Hotkey;
use crate::snapshot::Action;

type Table = HashMap<String, String>;

macro_rules! languages {
    ($($name:ident $code:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Lang {
            $($name),+
        }

        impl Lang {
            pub const ALL: &[Lang] = &[$(Lang::$name),+];
            const CODES: &[&str] = &[$($code),+];
            const SOURCES: &[&str] = &[$(include_str!(concat!("../locales/", $code, ".json"))),+];
        }

        static TABLES: [OnceLock<Table>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    };
}

languages! {
    En "en", De "de", Fr "fr", Es "es", It "it", Pt "pt", Nl "nl", Pl "pl", Ru "ru", Uk "uk", Cs "cs",
    Sv "sv", Da "da", Fi "fi", No "no", Tr "tr", El "el", Hu "hu", Ro "ro", Ja "ja", Ko "ko", Zh "zh",
    Ar "ar", He "he", Th "th", Vi "vi", Bg "bg", Sk "sk", Sl "sl", Hr "hr", Sr "sr", Lt "lt", Lv "lv",
    Et "et", Is "is", Ca "ca", Gl "gl", Eu "eu", Id "id", Ms "ms", Hi "hi", Fa "fa",
}

/// The place in `Lang::ALL` of the language everything is said in.
static SPOKEN: AtomicUsize = AtomicUsize::new(0);

impl Lang {
    /// The language for a tag such as de-AT or pt_BR.UTF-8, English for one without a table.
    pub fn of(tag: &str) -> Lang {
        let code = tag.split(['-', '_', '.', '@']).next().unwrap_or_default().to_ascii_lowercase();
        let code = match code.as_str() {
            "nb" | "nn" => "no",
            "iw" => "he",
            "in" => "id",
            other => other,
        };
        Lang::CODES.iter().position(|known| *known == code).map_or(Lang::En, |at| Lang::ALL[at])
    }

    /// The language the app speaks, English until `speak` is called.
    pub fn spoken() -> Lang {
        Lang::ALL[SPOKEN.load(Ordering::Relaxed)]
    }

    pub fn speak(self) {
        SPOKEN.store(self as usize, Ordering::Relaxed);
    }

    pub fn code(self) -> &'static str {
        Lang::CODES[self as usize]
    }

    pub fn right_to_left(self) -> bool {
        matches!(self, Lang::Ar | Lang::He | Lang::Fa)
    }

    pub(crate) fn word(self, key: &str) -> &'static str {
        let table = TABLES[self as usize].get_or_init(|| {
            serde_json::from_str(Lang::SOURCES[self as usize]).expect("a locale is a flat table of strings")
        });
        &table[key]
    }

    /// A text with its `{placeholders}` filled in.
    pub(crate) fn fill(self, key: &str, values: &[(&str, &str)]) -> String {
        values.iter().fold(self.word(key).to_owned(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
    }

    /// The name the save dialog suggests for the notes page.
    pub fn file_name(self) -> &'static str {
        self.word("file.name")
    }

    /// What the save dialog calls the notes page.
    pub fn file_kind(self) -> &'static str {
        self.word("file.kind")
    }

    pub fn region(self, width: i32, height: i32) -> String {
        self.fill("pick.regionTitle", &[("width", &width.to_string()), ("height", &height.to_string())])
    }

    pub fn screen(self, number: usize, width: i32, height: i32) -> String {
        self.fill(
            "pick.screenTitle",
            &[("number", &number.to_string()), ("width", &width.to_string()), ("height", &height.to_string())],
        )
    }

    /// What each screen shows while the person picks one.
    pub fn screen_hint(self) -> &'static str {
        self.word("pick.screenHint")
    }

    /// The label over the frame while the assistant works.
    pub fn doing(self, action: &Action) -> String {
        let key = match action {
            Action::Look => "action.look",
            Action::Click => "action.click",
            Action::RightClick => "action.rightClick",
            Action::DoubleClick => "action.doubleClick",
            Action::Scroll => "action.scroll",
            Action::Type => "action.type",
            Action::Key { keys } if keys.is_empty() => "action.key",
            Action::Key { keys } => {
                let keys: Vec<String> = keys.iter().map(|key| self.key(key)).collect();
                return self.fill("action.keys", &[("keys", &keys.join("+"))]);
            }
        };
        self.word(key).to_owned()
    }

    fn key(self, key: &str) -> String {
        let key = key.trim().to_lowercase();
        let known = match key.as_str() {
            "escape" => return "Esc".to_owned(),
            "ctrl" | "control" | "strg" => "key.ctrl",
            "shift" => "key.shift",
            "enter" => "key.enter",
            "space" => "key.space",
            "pageup" => "key.pageup",
            "pagedown" => "key.pagedown",
            "backspace" => "key.backspace",
            "delete" | "del" => "key.delete",
            _ => {
                let mut chars = key.chars();
                return chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default();
            }
        };
        self.word(known).to_owned()
    }

    /// The pinboard surface's hints.
    pub fn words(self) -> Words {
        Words {
            walk_up: self.word("pinboard.walkUp").to_owned(),
            no_parts: self.word("pinboard.noParts").to_owned(),
            quotes: (self.word("pinboard.openQuote").to_owned(), self.word("pinboard.closeQuote").to_owned()),
            window: self.word("pinboard.title").to_owned(),
        }
    }

    pub fn tray_show(self) -> &'static str {
        self.word("tray.show")
    }

    pub fn tray_stop(self) -> &'static str {
        self.word("share.stop")
    }

    /// What the desktop lists a global shortcut as, where it asks the person to allow it.
    pub fn shortcut(self, key: Hotkey) -> &'static str {
        match key {
            Hotkey::StopShare => self.tray_stop(),
            Hotkey::Pinboard => self.word("pinboard.title"),
        }
    }

    pub fn tray_quit(self) -> &'static str {
        self.word("tray.quit")
    }

    /// Heads the password prompt of the own desk and its window.
    pub fn desk_title(self) -> &'static str {
        self.word("desk.windowTitle")
    }

    /// Asked in the Windows prompt that opens the own desk.
    pub fn desk_password(self) -> &'static str {
        self.word("desk.password")
    }

    /// Asked when Windows lacks the runtime the panel's window is drawn with.
    pub fn no_webview(self) -> &'static str {
        self.word("start.noWebView")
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
        assert_eq!(Lang::of("pt_BR.UTF-8"), Lang::Pt);
        assert_eq!(Lang::of("zh-Hans-CN"), Lang::Zh);
        for tag in ["", "C.UTF-8", "POSIX", "xx-YY", "\u{e4}"] {
            assert_eq!(Lang::of(tag), Lang::En);
        }
    }

    #[test]
    fn a_language_is_found_under_its_other_tags() {
        assert_eq!(Lang::of("nb-NO"), Lang::No);
        assert_eq!(Lang::of("nn"), Lang::No);
        assert_eq!(Lang::of("iw-IL"), Lang::He);
        assert_eq!(Lang::of("in"), Lang::Id);
    }

    #[test]
    fn every_language_is_found_by_its_own_code() {
        assert_eq!(Lang::ALL.len(), 42);
        for &lang in Lang::ALL {
            assert_eq!(Lang::of(lang.code()), lang);
        }
    }

    #[test]
    fn every_language_has_every_text_with_its_placeholders() {
        let table = |lang: Lang| serde_json::from_str::<Table>(Lang::SOURCES[lang as usize]).unwrap();
        let english = table(Lang::En);
        for &lang in Lang::ALL {
            let words = table(lang);
            assert_eq!(words.len(), english.len(), "{lang:?}");
            for (key, text) in &english {
                let translated = words.get(key).unwrap_or_else(|| panic!("{lang:?} lacks {key}"));
                for part in text.split('{').skip(1) {
                    let name = part.split('}').next().unwrap();
                    assert!(translated.contains(&format!("{{{name}}}")), "{lang:?} {key}");
                }
            }
        }
    }

    #[test]
    fn the_saved_page_gets_a_name_every_file_system_takes() {
        for &lang in Lang::ALL {
            let name = lang.file_name().strip_suffix(".html").unwrap();
            assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{lang:?} {name}");
        }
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
    fn the_password_prompt_rules_out_the_pin_in_every_language() {
        for &lang in Lang::ALL {
            assert!(lang.desk_password().contains("PIN"), "{lang:?}");
            assert!(lang.desk_password().contains("Windows"), "{lang:?}");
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
