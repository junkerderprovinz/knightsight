//! The GlimStone colours the overlay draws in, the same in both themes except for the surfaces.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub const ACCENT: Rgb = Rgb(252, 196, 25);
pub const ACCENT_INK: Rgb = Rgb(22, 22, 22);
pub const WARNING: Rgb = Rgb(255, 131, 43);
pub const NEUTRAL: Rgb = Rgb(141, 136, 128);
pub const WHITE: Rgb = Rgb(255, 255, 255);
pub const BLACK: Rgb = Rgb(0, 0, 0);

/// The marks take the colours of the web pinboard: an element blue, a pin orange, an area violet
/// and a drawing in the pen's pink.
pub const MARK: Rgb = Rgb(29, 153, 243);
pub const PIN: Rgb = WARNING;
pub const AREA: Rgb = Rgb(165, 110, 255);
pub const INK: Rgb = Rgb(238, 83, 150);

impl Rgb {
    /// Part of the way from this colour to `other`, truncated the way the panel always mixed.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
        Rgb(channel(self.0, other.0), channel(self.1, other.1), channel(self.2, other.2))
    }

    /// As a GDI+ colour with this opacity.
    pub fn argb(self, alpha: u8) -> u32 {
        u32::from(alpha) << 24 | u32::from(self.0) << 16 | u32::from(self.1) << 8 | u32::from(self.2)
    }

    /// As a GDI COLORREF.
    pub fn bgr(self) -> u32 {
        u32::from(self.2) << 16 | u32::from(self.1) << 8 | u32::from(self.0)
    }
}

/// The surfaces that follow the person's light or dark theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub surface: Rgb,
    pub edge: Rgb,
    pub text: Rgb,
    pub secondary: Rgb,
    pub board: Board,
}

/// The web pinboard's surfaces, which its badges and bubbles stand on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Board {
    pub surface: Rgb,
    pub edge: Rgb,
    pub text: Rgb,
    pub secondary: Rgb,
    /// The blue as text on the surface.
    pub blue: Rgb,
    /// The thin line around a bubble.
    pub ring: u32,
    /// The opacity of the shadow close under a bubble, and of the one it casts further down.
    pub contact: f32,
    pub cast: f32,
}

impl Theme {
    pub fn new(dark: bool) -> Theme {
        if dark {
            let board = Board { surface: Rgb(38, 38, 38), edge: Rgb(57, 57, 57), text: Rgb(244, 244, 244), secondary: Rgb(198, 198, 198), blue: MARK, ring: WHITE.argb(15), contact: 0.4, cast: 0.9 };
            Theme { surface: Rgb(28, 26, 23), edge: Rgb(78, 73, 66), text: Rgb(240, 236, 228), secondary: Rgb(190, 184, 173), board }
        } else {
            let board = Board { surface: WHITE, edge: Rgb(209, 209, 209), text: Rgb(22, 22, 22), secondary: Rgb(82, 82, 82), blue: MARK.mix(BLACK, 0.45), ring: BLACK.argb(20), contact: 0.08, cast: 0.45 };
            Theme { surface: WHITE, edge: Rgb(210, 205, 197), text: Rgb(24, 22, 19), secondary: Rgb(86, 81, 73), board }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_runs_from_one_colour_to_the_other() {
        assert_eq!(NEUTRAL.mix(ACCENT, 0.0), NEUTRAL);
        assert_eq!(NEUTRAL.mix(ACCENT, 1.0), ACCENT);
        assert_eq!(ACCENT.mix(WARNING, 0.5), Rgb(253, 163, 34));
    }

    #[test]
    fn colours_pack_for_gdi_plus_and_gdi() {
        assert_eq!(ACCENT.argb(0xff), 0xfffc_c419);
        assert_eq!(ACCENT.bgr(), 0x0019_c4fc);
    }
}
