//! How the overlay's pictures look: the label over the frame, the assistant's arrow, the
//! pinboard with its marks and the hint of the screen picker.

use crate::canvas::{Align, Area};
use crate::engine::paint::{Canvas, Font};
use crate::colour::{ACCENT, ACCENT_INK, BLACK, INK, Rgb, Theme, WARNING, WHITE};
use crate::glow;
use crate::motion;
use crate::pointer::{REACH, SHAPE, Sprite};
use crate::spot;
use crate::surface::{Chip, Drawn, Scene, chip_spot};
use crate::{Mark, Rect, Stroke};

/// The faces at one screen scale.
pub struct Fonts {
    pub k: f32,
    strong: Font,
    quiet: Font,
    badge: Font,
    small_badge: Font,
    hint: Font,
}

impl Fonts {
    pub fn new(k: f32) -> Option<Fonts> {
        Some(Fonts {
            k,
            strong: Font::new(13.0 * k, true)?,
            quiet: Font::new(12.0 * k, false)?,
            badge: Font::new(12.0 * k, true)?,
            small_badge: Font::new(11.0 * k, true)?,
            hint: Font::new(15.0 * k, true)?,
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
    canvas.text(text, &fonts.strong, theme.text.argb(255), Area::new(pill.x + 26.0 * k, pill.y, pill.width, pill.height), Align::Left);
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
    canvas.clear(if scene.veil { BLACK.argb(20) } else { 0 });
    canvas.shift(-area.x as f32, -area.y as f32);
    for drawn in &scene.marks {
        mark(&mut canvas, drawn, area, density, fonts);
    }
    if let Some(stroke) = &scene.ink {
        strokes(&mut canvas, std::slice::from_ref(stroke), area, density, INK);
    }
    if let Some(draft) = scene.draft {
        canvas.fill_rect(draft.into(), ACCENT.argb(26));
        canvas.stroke_rect(draft.into(), ACCENT.argb(255), 2.0 * k, true);
    }
    if let Some(hover) = scene.hover {
        let r = Area::from(hover);
        canvas.fill_rect(r, ACCENT.argb(46));
        canvas.stroke_rect(r.grown(2.0 * k), ACCENT.argb(70), 6.0 * k, false);
        canvas.stroke_rect(r, ACCENT.argb(255), 2.0 * k, false);
    }
    if let Some(chip) = &scene.chip {
        self::chip(&mut canvas, chip, area, fonts, theme);
    }
    Some(canvas)
}

// A pin is drawn as its badge alone. A hollow box lets clicks through to the window under the
// pinboard, as a layered window passes them on where it is clear.
fn mark(canvas: &mut Canvas, drawn: &Drawn, area: Rect, density: f32, fonts: &Fonts) {
    let k = fonts.k;
    let colour = drawn.mark.colour();
    let r = spot::to_screen(drawn.mark.bounds(), area, density);
    let corner = (r.x as f32, r.y as f32);
    if let Some(t) = drawn.halo {
        let grow = if drawn.mark.is_pin() { 16.0 } else { 6.0 } * k + 14.0 * k * motion::ease(t);
        let ring = colour.argb((200.0 * (1.0 - t)) as u8);
        if drawn.mark.is_pin() {
            canvas.stroke_circle(corner, grow, ring, 3.0 * k);
        } else {
            canvas.stroke_rect(Area::from(r).grown(grow), ring, 3.0 * k, false);
        }
    }
    match &drawn.mark {
        Mark::Pin { .. } => badge(canvas, &drawn.label, corner, 24.0 * k, colour, fonts, true),
        Mark::Drawing(those) => {
            strokes(canvas, those, area, density, colour);
            badge(canvas, &drawn.label, corner, 22.0 * k, colour, fonts, false);
        }
        Mark::Area(_) | Mark::Element(..) => {
            if !drawn.hollow {
                canvas.fill_rect(r.into(), colour.argb(36));
            }
            canvas.stroke_rect(r.into(), colour.argb(255), if drawn.lit { 3.0 } else { 2.0 } * k, false);
            badge(canvas, &drawn.label, corner, 22.0 * k, colour, fonts, false);
        }
    }
}

// The pen keeps its width in share units, so a stroke grows with the window like its box.
fn strokes(canvas: &mut Canvas, those: &[Stroke], area: Rect, density: f32, colour: Rgb) {
    for stroke in those {
        let points: Vec<(f32, f32)> = stroke.points.iter().map(|&(x, y)| (area.x as f32 + x * density, area.y as f32 + y * density)).collect();
        canvas.line(&points, colour.argb(255), (stroke.width * density).max(1.0));
    }
}

// A label wider than the disc, such as 12b, gets a pill of the same height.
fn badge(canvas: &mut Canvas, label: &str, (x, y): (f32, f32), d: f32, colour: Rgb, fonts: &Fonts, shadow: bool) {
    let k = fonts.k;
    let font = if label.chars().count() < 3 { &fonts.badge } else { &fonts.small_badge };
    let w = d.max(canvas.measure(label, font).0 + 2.0 * k);
    let body = Area::new(x - w / 2.0, y - d / 2.0, w, d);
    if shadow {
        for i in (1..=3).rev() {
            let soft = body.grown(i as f32 * k).moved(0.0, 2.0 * k);
            canvas.fill_round(soft, soft.height / 2.0, BLACK.argb(18));
        }
    }
    let edge = 2.0 * k;
    canvas.fill_round(body.grown(edge), d / 2.0 + edge, WHITE.argb(255));
    canvas.fill_round(body, d / 2.0, colour.argb(255));
    canvas.text(label, font, ACCENT_INK.argb(255), Area::new(body.x - d, body.y, body.width + 2.0 * d, d + k), Align::Centre);
}

fn chip(canvas: &mut Canvas, chip: &Chip, room: Rect, fonts: &Fonts, theme: Theme) {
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
    canvas.fill_round(card, 6.0 * k, theme.surface.argb(255));
    canvas.stroke_round(card, 6.0 * k, theme.edge.argb(255), k);
    let text = Area::new(x + pad, y + pad - 2.0 * k, w - 2.0 * pad, line);
    canvas.text(&chip.first, &fonts.strong, theme.text.argb(255), text, Align::Left);
    if !chip.second.is_empty() {
        canvas.text(&chip.second, &fonts.quiet, theme.secondary.argb(255), text.moved(0.0, line), Align::Left);
    }
}

/// One screen dimmed, with a hint in its middle, outlined in the accent while the pointer is on it.
pub fn screen(screen: Rect, hint: &str, lit: bool, fonts: &Fonts, theme: Theme) -> Option<Canvas> {
    let k = fonts.k;
    let mut canvas = Canvas::new(screen.width, screen.height)?;
    canvas.clear(BLACK.argb(102));
    let edge = 4.0 * k;
    if lit {
        canvas.stroke_rect(Area::new(edge / 2.0, edge / 2.0, screen.width as f32 - edge, screen.height as f32 - edge), ACCENT.argb(255), edge, false);
    }
    let text = canvas.measure(hint, &fonts.hint).0;
    let (w, h) = (text + 40.0 * k, 44.0 * k);
    let pill = Area::new((screen.width as f32 - w) / 2.0, (screen.height as f32 - h) / 2.0, w, h);
    canvas.fill_round(pill, h / 2.0, theme.surface.argb(255));
    if lit {
        canvas.stroke_round(pill, h / 2.0, ACCENT.argb(255), 2.0 * k);
    }
    canvas.text(hint, &fonts.hint, theme.text.argb(255), Area::new(pill.x + 20.0 * k, pill.y, text + 2.0, h), Align::Left);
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
        assert_eq!(veiled.pixel(50, 40) >> 24, 20);
        let mut plain = pinboard(&Scene::default(), area, 1.0, &fonts(), Theme::new(true)).unwrap();
        assert_eq!(plain.pixel(50, 40), 0);
    }

    #[test]
    fn an_area_is_drawn_where_its_share_units_land() {
        let area = Rect::new(1000, 1000, 300, 200);
        let mark = Drawn { mark: Mark::Area(Bounds { x: 50.0, y: 50.0, width: 50.0, height: 25.0 }), label: "1".into(), lit: false, hollow: false, halo: None };
        let mut canvas = pinboard(&Scene { marks: vec![mark], ..Scene::default() }, area, 2.0, &fonts(), Theme::new(false)).unwrap();
        assert!(opaque(&mut canvas, 150, 100));
        assert!(opaque(&mut canvas, 200, 125));
        assert_eq!(canvas.pixel(150, 125) >> 24, 36);
        assert_eq!(canvas.pixel(250, 180), 0);
    }

    #[test]
    fn a_hollow_box_leaves_its_inside_clear() {
        let area = Rect::new(0, 0, 300, 200);
        let mark = Drawn { mark: Mark::Area(Bounds { x: 50.0, y: 50.0, width: 100.0, height: 100.0 }), label: "1".into(), lit: false, hollow: true, halo: None };
        let mut canvas = pinboard(&Scene { marks: vec![mark], ..Scene::default() }, area, 1.0, &fonts(), Theme::new(false)).unwrap();
        assert_eq!(canvas.pixel(100, 100), 0);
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
