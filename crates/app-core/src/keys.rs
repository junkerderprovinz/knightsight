//! The global shortcuts, registered as 1.x registers them so the keys people learned keep
//! working: Ctrl+Alt+Shift+X ends the share from anywhere, and Ctrl+Shift+A opens and closes
//! the pinboard, held only while sharing so other programs keep it the rest of the time.

pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
/// Holding the keys down fires the shortcut once.
pub const MOD_NOREPEAT: u32 = 0x4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    StopShare,
    Pinboard,
}

impl Hotkey {
    pub fn id(self) -> i32 {
        match self {
            Hotkey::StopShare => 1,
            Hotkey::Pinboard => 2,
        }
    }

    pub fn of(id: i32) -> Option<Hotkey> {
        [Hotkey::StopShare, Hotkey::Pinboard].into_iter().find(|key| key.id() == id)
    }

    pub fn modifiers(self) -> u32 {
        MOD_NOREPEAT
            | match self {
                Hotkey::StopShare => MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                Hotkey::Pinboard => MOD_CONTROL | MOD_SHIFT,
            }
    }

    /// The virtual key code, which for a letter is its capital.
    pub fn key(self) -> u32 {
        u32::from(match self {
            Hotkey::StopShare => b'X',
            Hotkey::Pinboard => b'A',
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortcuts_keep_the_ids_keys_and_modifiers_of_1x() {
        assert_eq!((Hotkey::StopShare.id(), Hotkey::StopShare.modifiers(), Hotkey::StopShare.key()), (1, 0x4007, 0x58));
        assert_eq!((Hotkey::Pinboard.id(), Hotkey::Pinboard.modifiers(), Hotkey::Pinboard.key()), (2, 0x4006, 0x41));
    }

    #[test]
    fn a_hotkey_message_names_its_shortcut_by_id() {
        assert_eq!(Hotkey::of(1), Some(Hotkey::StopShare));
        assert_eq!(Hotkey::of(2), Some(Hotkey::Pinboard));
        assert_eq!(Hotkey::of(3), None);
    }
}
