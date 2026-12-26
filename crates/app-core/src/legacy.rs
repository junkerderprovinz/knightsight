//! What 1.x kept for the person in the registry under HKCU\Software\KnightSight, read where the
//! panel has no setting of its own yet, so an update starts the way the person left 1.x.

use crate::state::{PEN_MAX, PEN_MIN};

/// The values as 1.x wrote them, each `None` where it wrote nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Legacy {
    /// The `BarColour` value: one of 1.x's seven colour names.
    pub bar_colour: Option<String>,
    /// The `PenWidth` value, a number written with a dot.
    pub pen_width: Option<String>,
    /// The `Author` value, the name on new notes.
    pub author: Option<String>,
}

impl Legacy {
    /// 1.x's bar colour as the GlimStone hue closest to it, `""` for its plain grey bar.
    pub fn hue(&self) -> Option<&'static str> {
        Some(match self.bar_colour.as_deref()?.trim() {
            "blue" => "blue",
            "orange" => "orange",
            "yellow" => "sunflower",
            "green" => "green",
            "pink" => "magenta",
            "violet" => "purple",
            "grey" => "",
            _ => return None,
        })
    }

    /// 1.x's pen width where it is one the pen offers.
    pub fn pen_width(&self) -> Option<u32> {
        let width: f64 = self.pen_width.as_deref()?.trim().parse().ok()?;
        (f64::from(PEN_MIN)..=f64::from(PEN_MAX)).contains(&width).then(|| width.round() as u32)
    }

    pub fn author(&self) -> Option<&str> {
        self.author.as_deref().map(str::trim).filter(|name| !name.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colour(name: &str) -> Option<&'static str> {
        Legacy { bar_colour: Some(name.into()), ..Legacy::default() }.hue()
    }

    fn width(text: &str) -> Option<u32> {
        Legacy { pen_width: Some(text.into()), ..Legacy::default() }.pen_width()
    }

    #[test]
    fn each_of_the_seven_colours_finds_its_hue() {
        let found: Vec<_> = ["blue", "orange", "yellow", "green", "pink", "violet", "grey"].into_iter().map(colour).collect();
        assert_eq!(found, [Some("blue"), Some("orange"), Some("sunflower"), Some("green"), Some("magenta"), Some("purple"), Some("")]);
    }

    #[test]
    fn an_unknown_or_missing_colour_carries_nothing_over() {
        assert_eq!(colour("teal"), None);
        assert_eq!(Legacy::default().hue(), None);
    }

    #[test]
    fn a_pen_width_reads_within_the_pens_range() {
        assert_eq!(width("12"), Some(12));
        assert_eq!(width("7.5"), Some(8));
        assert_eq!(width("0"), None);
        assert_eq!(width("30"), None);
        assert_eq!(width("wide"), None);
    }

    #[test]
    fn a_blank_name_is_no_name() {
        assert_eq!(Legacy { author: Some("  Sam ".into()), ..Legacy::default() }.author(), Some("Sam"));
        assert_eq!(Legacy { author: Some("   ".into()), ..Legacy::default() }.author(), None);
    }
}
