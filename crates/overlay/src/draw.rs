//! How the overlay's pictures look: the label over the frame, the assistant's arrow, the
//! pinboard with its marks and the hint of the screen picker.

use crate::canvas::{Align, Area, Weight};
use crate::engine::paint::{Canvas, Font};
use crate::colour::{ACCENT, ACCENT_INK, AREA, BLACK, Board, INK, MARK, Rgb, Theme, WARNING};
use crate::glow;
use crate::pointer::{REACH, SHAPE, Sprite};
use crate::spot;
use crate::surface::{Chip, Drawn, Scene, chip_spot};
use crate::{Mark, Rect, Stroke};

/// The web pinboard's corners, .3125rem.
const RADIUS: f32 = 5.0;

/// The faces at one screen scale.
pub struct Fonts {
    pub k: f32,
    strong: Font,
    quiet: Font,
    badge: Font,
    bubble: Font,
    hint: Font,
}

impl Fonts {
    pub fn new(k: f32) -> Option<Fonts> {
        Some(Fonts {
            k,
            strong: Font::new(13.0 * k, Weight::SemiBold)?,
            quiet: Font::new(12.0 * k, Weight::Regular)?,
            badge: Font::new(12.0 * k, Weight::Bold)?,
            bubble: Font::new(12.0 * k, Weight::Regular)?,
            hint: Font::new(15.0 * k, Weight::SemiBold)?,
        })
    }
}

/// The pill that says what the assistant is doing, with a dot the pulse lights.
pub fn label(text: &str, fonts: &Fonts, theme: Theme, pulse: f32) -> Option<Canvas> {
    let k = fonts.k;
    let probe = Canvas::new(1, 1)?;
    let (w, h) = glow::badge_size(probe.measure(text, &fonts.strong).0, k);
    let mut canvas = Canvas::new(w, h)?;
    let m = glow::badge_shadow(k);
    let pill = Area::new(m, m, w as f32 - 2.0 * m, h as f32 - 2.0 * m);
    for i in (1..=4).rev() {
        let i = i as f32;
        let soft = Area::new(pill.x - i * 1.5 * k, pill.y - i * 1.5 * k + 2.0 * k, pill.width + i * 3.0 * k, pill.height + i * 3.0 * k);
        canvas.fill_round(soft, pill.height / 2.0 + i * 1.5 * k, BLACK.argb(14));
    }
    canvas.fill_round(pill, pill.height / 2.0, theme.surface.argb(255));
    let (d, centre) = (8.0 * k, (pill.x + 14.0 * k, pill.y + pill.height / 2.0));
    canvas.fill_circle(centre, d * 0.9, WARNING.argb((90.0 * pulse) as u8));
    canvas.fill_circle(centre, d / 2.0, ACCENT.mix(WARNING, pulse).argb(255));
    canvas.text(text, &fonts.strong, theme.text.argb(255), Area::new(pill.x + 26.0 * k, pill.y, pill.width - 40.0 * k + 2.0, pill.height), Align::Start);
    Some(canvas)
}

/// The side of the arrow's square window.
pub fn arrow_side(k: f32) -> i32 {
    (2.0 * REACH * k).ceil() as i32
}

/// The arrow with its tip in the middle of the picture, and the rings of its clicks around it.
pub fn arrow(sprite: &Sprite, k: f32) -> Option<Canvas> {
    let side = arrow_side(k);
    let mut canvas = Canvas::new(side, side)?;
    let c = side as f32 / 2.0;
    for &(radius, alpha) in &sprite.rings {
        canvas.stroke_circle((c, c), radius * k, ACCENT.argb((255.0 * alpha) as u8), 2.0 * k);
    }
    let shape: Vec<(f32, f32)> = SHAPE.iter().map(|&(x, y)| (c + x * k, c + y * k)).collect();
    let shadow: Vec<(f32, f32)> = shape.iter().map(|&(x, y)| (x + k, y + 2.0 * k)).collect();
    for i in (1..=3).rev() {
        canvas.stroke_polygon(&shadow, BLACK.argb(16), 2.0 * i as f32 * k);
    }
    canvas.fill_polygon(&shape, ACCENT.argb(255));
    canvas.stroke_polygon(&shape, ACCENT_INK.argb(255), 1.5 * k);
    Some(canvas)
}

/// The pinboard over the share, drawn in screen pixels.
pub fn pinboard(scene: &Scene, area: Rect, density: f32, fonts: &Fonts, theme: Theme) -> Option<Canvas> {
    let k = fonts.k;
    let mut canvas = Canvas::new(area.width, area.height)?;
    canvas.clear(if scene.veil { BLACK.argb(1) } else { 0 });
    canvas.shift(-area.x as f32, -area.y as f32);
    for drawn in &scene.marks {
        mark(&mut canvas, drawn, area, density, k);
    }
    for drawn in &scene.marks {
        badge(&mut canvas, drawn, fonts, theme.board);
    }
    for drawn in &scene.marks {
        if let Some(text) = &drawn.bubble {
            bubble(&mut canvas, text, drawn.badge, area, fonts, theme.board);
        }
    }
    if let Some(stroke) = &scene.ink {
        strokes(&mut canvas, std::slice::from_ref(stroke), area, density, INK);
    }
    if let Some(draft) = scene.draft {
        frame(&mut canvas, draft.into(), AREA, 36, true, k);
    }
    if let Some(hover) = scene.hover {
        let r = Area::from(hover);
        canvas.fill_round(r, RADIUS * k, MARK.argb(46));
        canvas.stroke_round(r.grown(3.0 * k), (RADIUS + 3.0) * k, MARK.argb(46), 6.0 * k, false);
        canvas.stroke_round(r.grown(k), (RADIUS + 1.0) * k, MARK.argb(255), 2.0 * k, false);
    }
    if let Some(chip) = &scene.chip {
        self::chip(&mut canvas, chip, area, fonts, theme.board);
    }
    Some(canvas)
}

fn frame(canvas: &mut Canvas, r: Area, colour: Rgb, fill: u8, dashed: bool, k: f32) {
    if fill > 0 {
        canvas.fill_round(r, RADIUS * k, colour.argb(fill));
    }
    canvas.stroke_round(r.grown(-k), (RADIUS - 1.0) * k, colour.argb(255), 2.0 * k, dashed);
}

// A pin is its badge alone. A hollow box lets clicks through to the window under the pinboard,
// as a layered window passes them on where it is clear.
fn mark(canvas: &mut Canvas, drawn: &Drawn, area: Rect, density: f32, k: f32) {
    let r = Area::from(spot::to_screen(drawn.mark.bounds(), area, density));
    let fill = |alpha: u8| if drawn.hollow { 0 } else { alpha };
    match &drawn.mark {
        Mark::Pin { .. } => {}
        Mark::Drawing(those) => strokes(canvas, those, area, density, INK),
        Mark::Area(_) => frame(canvas, r, AREA, fill(if drawn.open { 41 } else { 20 }), !drawn.open, k),
        Mark::Element(..) => frame(canvas, r.grown(3.0 * k), MARK, if drawn.open { fill(46) } else { 0 }, !drawn.open, k),
    }
}

// The pen keeps its width in share units, so a stroke grows with the window like its box.
fn strokes(canvas: &mut Canvas, those: &[Stroke], area: Rect, density: f32, colour: Rgb) {
    for stroke in those {
        let points: Vec<(f32, f32)> = stroke.points.iter().map(|&(x, y)| (area.x as f32 + x * density, area.y as f32 + y * density)).collect();
        canvas.line(&points, colour.argb(255), (stroke.width * density).max(1.0));
    }
}

// A rounded box whose lower corner on one side is sharp, towards what it belongs to.
fn flag(canvas: &mut Canvas, r: Area, radius: f32, argb: u32, right: bool) {
    canvas.fill_round(r, radius, argb);
    let x = if right { r.x + r.width - radius } else { r.x };
    canvas.fill_rect(Area::new(x, r.y + r.height - radius, radius, radius), argb);
}

/// A box-shadow of CSS: how far down it falls, its blur, how much smaller than its box it is and
/// its opacity.
struct Shadow(f32, f32, f32, f32);

fn shadow(canvas: &mut Canvas, r: Area, k: f32, Shadow(down, blur, inset, opacity): Shadow) {
    canvas.shade(r.grown(-inset * k).moved(0.0, down * k), blur / 2.0 * k, opacity);
}

fn badge(canvas: &mut Canvas, drawn: &Drawn, fonts: &Fonts, board: Board) {
    let k = fonts.k;
    let colour = drawn.mark.colour();
    let (ring, body, ink) = if drawn.open { (MARK, board.surface, board.blue) } else { (board.surface, colour, ACCENT_INK) };
    let rest = Area::from(drawn.badge);
    let (dx, dy) = (rest.width * (drawn.swell - 1.0) / 2.0, rest.height * (drawn.swell - 1.0) / 2.0);
    let r = Area::new(rest.x - dx, rest.y - dy, rest.width + 2.0 * dx, rest.height + 2.0 * dy);
    let (radius, edge) = (RADIUS * k * drawn.swell, 2.0 * k * drawn.swell);
    shadow(canvas, r, k, Shadow(6.0, 16.0, 0.0, 0.4));
    flag(canvas, r.grown(edge), radius + edge, ring.argb(255), false);
    flag(canvas, r, radius, body.argb(255), false);
    let swollen = (drawn.swell > 1.0).then(|| Font::new(12.0 * k * drawn.swell, Weight::Bold)).flatten();
    canvas.text(&drawn.label, swollen.as_ref().unwrap_or(&fonts.badge), ink.argb(255), r, Align::Centre);
}

const BUBBLE_WIDTH: f32 = 260.0;
const BUBBLE_LINES: usize = 8;

// The note's words beside its badge, on the left where the share leaves no room on the right.
fn bubble(canvas: &mut Canvas, text: &str, badge: Rect, room: Rect, fonts: &Fonts, board: Board) {
    let k = fonts.k;
    let (pad_x, pad_y, line, gap) = (11.0 * k, 8.0 * k, 17.4 * k, 8.0 * k);
    let lines = wrap(text, BUBBLE_WIDTH * k - 2.0 * pad_x, BUBBLE_LINES, |s| canvas.measure(s, &fonts.bubble).0);
    let width = lines.iter().map(|s| canvas.measure(s, &fonts.bubble).0).fold(0.0, f32::max) + 2.0 * pad_x + 1.0;
    let height = lines.len() as f32 * line + 2.0 * pad_y;
    let left = badge.x as f32 > room.right() as f32 - 300.0 * k;
    let x = if left { badge.x as f32 - gap - width } else { badge.right() as f32 + gap };
    let card = Area::new(x, (badge.bottom() as f32 - height).max(room.y as f32), width, height);
    shadow(canvas, card, k, Shadow(18.0, 40.0, 18.0, board.cast));
    shadow(canvas, card, k, Shadow(1.0, 2.0, 0.0, board.contact));
    flag(canvas, card.grown(k), (RADIUS + 1.0) * k, board.ring, left);
    flag(canvas, card, RADIUS * k, board.surface.argb(255), left);
    for (i, words) in lines.iter().enumerate() {
        let row = Area::new(card.x + pad_x, card.y + pad_y + i as f32 * line, width - 2.0 * pad_x + 1.0, line);
        canvas.text(words, &fonts.bubble, board.text.argb(255), row, Align::Start);
    }
}

/// Breaks a text into at most `most` lines no wider than `width`, inside a word only where the
/// word alone is wider. What does not fit ends in an ellipsis.
fn wrap(text: &str, width: f32, most: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_inclusive(' ') {
            if !line.is_empty() && measure(&format!("{line}{}", word.trim_end())) > width {
                lines.push(std::mem::take(&mut line));
            }
            for c in word.chars() {
                if !line.is_empty() && c != ' ' && measure(&format!("{line}{c}")) > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        lines.push(line);
    }
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            while !last.is_empty() && measure(&format!("{last}…")) > width {
                last.pop();
            }
            last.push('…');
        }
    }
    lines
}

fn chip(canvas: &mut Canvas, chip: &Chip, room: Rect, fonts: &Fonts, board: Board) {
    let k = fonts.k;
    let (pad, line) = (10.0 * k, 18.0 * k);
    let most = (120.0 * k).max(room.width as f32 - 16.0 * k);
    let mut w = canvas.measure(&chip.first, &fonts.strong).0;
    if !chip.second.is_empty() {
        w = w.max(canvas.measure(&chip.second, &fonts.quiet).0);
    }
    let w = (w + 2.0 * pad + 2.0).min(most);
    let lines = if chip.second.is_empty() { 1.0 } else { 2.0 };
    let h = lines * line + 2.0 * pad - 4.0 * k;
    let (x, y) = chip_spot((w, h), chip.near, room, k);
    let card = Area::new(x, y, w, h);
    canvas.fill_round(card, RADIUS * k, board.surface.argb(255));
    canvas.stroke_round(card, RADIUS * k, board.edge.argb(255), k, false);
    let text = Area::new(x + pad, y + pad - 2.0 * k, w - 2.0 * pad, line);
    canvas.text(&chip.first, &fonts.strong, board.text.argb(255), text, Align::Start);
    if !chip.second.is_empty() {
        canvas.text(&chip.second, &fonts.quiet, board.secondary.argb(255), text.moved(0.0, line), Align::Start);
    }
}

/// One screen dimmed, with a hint in its middle, outlined in the accent while the pointer is on it.
pub fn screen(screen: Rect, hint: &str, lit: bool, fonts: &Fonts, theme: Theme) -> Option<Canvas> {
    let k = fonts.k;
    let mut canvas = Canvas::new(screen.width, screen.height)?;
    canvas.clear(BLACK.argb(102));
    let edge = 4.0 * k;
    if lit {
        canvas.stroke_rect(Area::new(edge / 2.0, edge / 2.0, screen.width as f32 - edge, screen.height as f32 - edge), ACCENT.argb(255), edge);
    }
    let text = canvas.measure(hint, &fonts.hint).0;
    let (w, h) = (text + 40.0 * k, 44.0 * k);
    let pill = Area::new((screen.width as f32 - w) / 2.0, (screen.height as f32 - h) / 2.0, w, h);
    canvas.fill_round(pill, h / 2.0, theme.surface.argb(255));
    if lit {
        canvas.stroke_round(pill, h / 2.0, ACCENT.argb(255), 2.0 * k, false);
    }
    canvas.text(hint, &fonts.hint, theme.text.argb(255), Area::new(pill.x + 20.0 * k, pill.y, text + 2.0, h), Align::Start);
    Some(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bounds, Words};

    fn fonts() -> Fonts {
        Fonts::new(1.0).unwrap()
    }

    fn opaque(canvas: &mut Canvas, x: i32, y: i32) -> bool {
        canvas.pixel(x, y) >> 24 == 0xff
    }

    #[test]
    fn the_label_grows_with_its_text() {
        let theme = Theme::new(false);
        let short = label("Typing", &fonts(), theme, 1.0).unwrap();
        let long = label("Pressing Ctrl+Shift+Enter", &fonts(), theme, 1.0).unwrap();
        assert!(long.width > short.width);
        assert_eq!(short.height, 46);
    }

    #[test]
    fn the_labels_dot_turns_orange_at_the_height_of_the_pulse() {
        let mut lit = label("Clicking", &fonts(), Theme::new(false), 1.0).unwrap();
        assert_eq!(lit.pixel(22, 23), WARNING.argb(255));
        let mut calm = label("Clicking", &fonts(), Theme::new(false), 0.0).unwrap();
        assert_eq!(calm.pixel(22, 23), ACCENT.argb(255));
    }

    #[test]
    fn the_arrow_points_from_the_middle_of_its_picture() {
        let sprite = Sprite { over: 1, spot: (0.0, 0.0), alpha: 1.0, rings: Vec::new(), moving: false };
        let mut canvas = arrow(&sprite, 1.0).unwrap();
        assert_eq!(canvas.width, 52);
        assert_eq!(canvas.pixel(28, 36), ACCENT.argb(255));
        assert_eq!(canvas.pixel(20, 20), 0);
    }

    #[test]
    fn a_veiled_pinboard_takes_clicks_everywhere_and_a_plain_one_lets_them_through() {
        let area = Rect::new(500, 500, 100, 80);
        let mut veiled = pinboard(&Scene { veil: true, ..Scene::default() }, area, 1.0, &fonts(), Theme::new(true)).unwrap();
        assert_eq!(veiled.pixel(50, 40) >> 24, 1);
        let mut plain = pinboard(&Scene::default(), area, 1.0, &fonts(), Theme::new(true)).unwrap();
        assert_eq!(plain.pixel(50, 40), 0);
    }

    fn drawn(mark: Mark, badge: Rect) -> Drawn {
        Drawn { mark, label: "1".into(), badge, open: false, hollow: false, swell: 1.0, bubble: None }
    }

    #[test]
    fn an_area_is_drawn_where_its_share_units_land() {
        let area = Rect::new(1000, 1000, 300, 200);
        let mark = Drawn { open: true, ..drawn(Mark::Area(Bounds { x: 50.0, y: 50.0, width: 50.0, height: 25.0 }), Rect::new(1194, 1082, 24, 24)) };
        let mut canvas = pinboard(&Scene { marks: vec![mark], ..Scene::default() }, area, 2.0, &fonts(), Theme::new(false)).unwrap();
        assert!(opaque(&mut canvas, 101, 125));
        assert!(opaque(&mut canvas, 150, 101));
        assert_eq!(canvas.pixel(150, 125) >> 24, 41);
        assert_eq!(canvas.pixel(250, 180), 0);
    }

    #[test]
    fn a_hollow_box_leaves_its_inside_clear() {
        let area = Rect::new(0, 0, 300, 200);
        let mark = Drawn { hollow: true, ..drawn(Mark::Area(Bounds { x: 50.0, y: 50.0, width: 100.0, height: 100.0 }), Rect::new(144, 32, 24, 24)) };
        let mut canvas = pinboard(&Scene { marks: vec![mark], ..Scene::default() }, area, 1.0, &fonts(), Theme::new(false)).unwrap();
        assert_eq!(canvas.pixel(100, 100), 0);
    }

    #[test]
    fn a_saved_badge_takes_its_marks_colour_and_an_open_one_the_surface() {
        let theme = Theme::new(true);
        let pin = drawn(Mark::Pin { x: 50.0, y: 74.0 }, Rect::new(50, 50, 24, 24));
        let corner = |open: bool| {
            let scene = Scene { marks: vec![Drawn { open, ..pin.clone() }], ..Scene::default() };
            pinboard(&scene, Rect::new(0, 0, 200, 200), 1.0, &fonts(), theme).unwrap().pixel(52, 71)
        };
        assert_eq!(corner(false), crate::colour::PIN.argb(255));
        assert_eq!(corner(true), theme.board.surface.argb(255));
    }

    #[test]
    fn a_bubble_stands_right_of_its_badge_and_left_near_the_shares_right_edge() {
        let theme = Theme::new(true);
        let shows = |badge: Rect, x: i32| {
            let pin = Drawn { bubble: Some("Here".into()), ..drawn(Mark::Pin { x: badge.x as f32, y: badge.bottom() as f32 }, badge) };
            let scene = Scene { marks: vec![pin], ..Scene::default() };
            pinboard(&scene, Rect::new(0, 0, 600, 200), 1.0, &fonts(), theme).unwrap().pixel(x, 121) == theme.board.surface.argb(255)
        };
        assert!(shows(Rect::new(100, 100, 24, 24), 136));
        assert!(shows(Rect::new(500, 100, 24, 24), 488));
    }

    #[test]
    fn a_long_text_wraps_at_its_words_and_ends_in_an_ellipsis() {
        let measure = |s: &str| s.chars().count() as f32;
        assert_eq!(wrap("one two three", 7.0, 8, measure), ["one two ", "three"]);
        assert_eq!(wrap("abcdefgh", 3.0, 8, measure), ["abc", "def", "gh"]);
        assert_eq!(wrap("a\nb\nc", 9.0, 2, measure), ["a", "b…"]);
    }

    #[test]
    fn a_chip_stays_inside_the_share() {
        let area = Rect::new(0, 0, 400, 300);
        let chip = Chip { first: Words::default().no_parts, second: String::new(), near: Rect::new(16, 0, 0, 0) };
        let mut canvas = pinboard(&Scene { chip: Some(chip), ..Scene::default() }, area, 1.0, &fonts(), Theme::new(false)).unwrap();
        assert!(opaque(&mut canvas, 20, 15));
        assert!(opaque(&mut canvas, 380, 15));
    }

    #[test]
    fn the_screen_under_the_pointer_is_outlined() {
        let mut lit = screen(Rect::new(-1920, 0, 640, 360), "Click to share this screen", true, &fonts(), Theme::new(false)).unwrap();
        assert_eq!(lit.pixel(1, 100), ACCENT.argb(255));
        let mut dim = screen(Rect::new(0, 0, 640, 360), "Click to share this screen", false, &fonts(), Theme::new(false)).unwrap();
        assert_eq!(dim.pixel(1, 100) >> 24, 102);
    }
}
