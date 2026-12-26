//! Turns the notes on the pinboard into a round for the assistant: a picture of the share with
//! the marks on it, or one per screen the notes were begun on, and a crop of every spot.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::RgbImage;
use image::imageops;
use knightsight_desk::geometry::scale;
use serde_json::{Map, Value, json};

use crate::notes::{Area, Mark, Note, Shot};
use crate::{paint, picture};

/// The room around a marked box in a crop, and the size of the crop around a pin, in share units.
const MARGIN: f32 = 24.0;
const PIN_BOX: f32 = 240.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Sealed {
    pub fields: Map<String, Value>,
    /// The elements under the marks by label, in the person's words, for the saved page.
    pub places: BTreeMap<String, String>,
}

/// What the round says besides its notes.
pub struct Cover<'a> {
    pub number: u64,
    pub title: &'a str,
    pub sent: SystemTime,
    pub approved: bool,
}

/// `shot` is the share at its full size and `density` how many of its pixels make one share
/// unit, so a mark at density 1.5 sits at one and a half times its place in it.
pub fn seal(notes: &[Note], shot: &Shot, density: f32, cover: Cover) -> Sealed {
    let of = |note: &Note| note.shot.clone().unwrap_or_else(|| shot.clone());
    let mut shots: Vec<Shot> = Vec::new();
    for note in notes {
        let picture = of(note);
        if !shots.iter().any(|kept| Arc::ptr_eq(kept, &picture)) {
            shots.push(picture);
        }
    }
    if shots.is_empty() {
        shots.push(shot.clone());
    }
    let index = |note: &Note| shots.iter().position(|kept| Arc::ptr_eq(kept, &of(note))).unwrap_or(0);
    let pictures: Vec<Value> = shots
        .iter()
        .enumerate()
        .map(|(i, picture)| {
            let on: Vec<&Note> = notes.iter().filter(|note| index(note) == i).collect();
            overview(picture, &on, density)
        })
        .collect();
    let described: Vec<Value> = notes
        .iter()
        .map(|note| {
            let mut fields = describe(note, &of(note), density);
            if shots.len() > 1 {
                fields.insert("picture".into(), json!(index(note) + 1));
            }
            Value::Object(fields)
        })
        .collect();

    let first = &pictures[0];
    let mut fields = Map::new();
    fields.insert("round".into(), json!(cover.number));
    fields.insert("sent".into(), json!(utc(cover.sent)));
    fields.insert("title".into(), json!(cover.title));
    fields.insert("width".into(), first["width"].clone());
    fields.insert("height".into(), first["height"].clone());
    fields.insert("image".into(), first["image"].clone());
    fields.insert("notes".into(), Value::Array(described));
    if shots.len() > 1 {
        fields.insert("pictures".into(), Value::Array(pictures));
    }
    if cover.approved {
        fields.insert("approved".into(), json!(true));
    }

    let mut places = BTreeMap::new();
    for note in notes {
        for (i, mark) in note.marks.iter().enumerate() {
            if let Some(element) = mark.element() {
                places.insert(note.label(i), element.shown.clone());
            }
        }
    }
    Sealed { fields, places }
}

/// One picture of the share with the marks of the notes begun on it.
fn overview(shot: &RgbImage, on: &[&Note], density: f32) -> Value {
    let fit = fit(shot.width(), shot.height());
    let (width, height) = (side(shot.width(), fit), side(shot.height(), fit));
    let mut frame = picture::resized(shot, width, height);
    let k = (fit * density).max(1.0);
    for note in on {
        for (i, mark) in note.marks.iter().enumerate() {
            paint::mark(&mut frame, mark, &note.label(i), (0.0, 0.0), density * fit, k);
        }
    }
    json!({"image": base64(&frame), "width": width, "height": height, "notes": on.iter().map(|note| note.number).collect::<Vec<_>>()})
}

fn describe(note: &Note, shot: &RgbImage, density: f32) -> Map<String, Value> {
    let f = density * fit(shot.width(), shot.height());
    let marks: Vec<Value> = (0..note.marks.len()).map(|i| Value::Object(place(note, i, shot, density, f))).collect();
    let mut fields = Map::new();
    fields.insert("number".into(), json!(note.number));
    fields.insert("text".into(), json!(note.text));
    fields.insert("author".into(), json!(note.author));
    fields.insert("marks".into(), Value::Array(marks));
    fields
}

/// Where a mark lies in the overview, which is `f` times its share units, and its crop.
fn place(note: &Note, index: usize, shot: &RgbImage, density: f32, f: f32) -> Map<String, Value> {
    let mark = &note.marks[index];
    let area = mark.area();
    let round = |v: f32| (v * f).round() as i64;
    let mut fields = Map::new();
    fields.insert("label".into(), json!(note.label(index)));
    fields.insert("x".into(), json!(round(area.x)));
    fields.insert("y".into(), json!(round(area.y)));
    if mark.is_pin() {
        fields.insert("pin".into(), json!(true));
    } else {
        fields.insert("width".into(), json!(round(area.width)));
        fields.insert("height".into(), json!(round(area.height)));
    }
    if let Mark::Drawing(strokes) = mark {
        fields.insert("drawing".into(), json!(true));
        let strokes: Vec<Value> = strokes
            .iter()
            .map(|stroke| {
                let points: Vec<[i64; 2]> = stroke.points.iter().map(|[x, y]| [round(*x), round(*y)]).collect();
                json!({"width": (f64::from(stroke.width * f) * 10.0).round() / 10.0, "points": points})
            })
            .collect();
        fields.insert("strokes".into(), Value::Array(strokes));
    }
    if let Some(element) = mark.element() {
        fields.insert("element".into(), json!({"type": element.role, "name": element.name, "path": element.path}));
    }

    let crop = crop(area, mark.is_pin(), shot.width(), shot.height(), density);
    let fit = fit(crop.2, crop.3);
    let (width, height) = (side(crop.2, fit), side(crop.3, fit));
    let piece = imageops::crop_imm(shot, crop.0, crop.1, crop.2, crop.3).to_image();
    let mut piece = picture::resized(&piece, width, height);
    let origin = (-(crop.0 as f32 * fit).round(), -(crop.1 as f32 * fit).round());
    paint::mark(&mut piece, mark, &note.label(index), origin, density * fit, (fit * density).max(1.0));
    fields.insert("image".into(), json!(base64(&piece)));
    fields
}

/// The part of the shot that shows a mark with some of its surroundings, as x, y, width and
/// height, never empty.
fn crop(area: Area, pin: bool, width: u32, height: u32, density: f32) -> (u32, u32, u32, u32) {
    let (x, y, w, h) = (area.x * density, area.y * density, area.width * density, area.height * density);
    let (x, y, w, h) = if pin {
        let side = PIN_BOX * density;
        (x - side / 2.0, y - side / 2.0, side, side)
    } else {
        let margin = MARGIN * density;
        (x - margin, y - margin, w + 2.0 * margin, h + 2.0 * margin)
    };
    let (left, top) = (x.round().max(0.0) as u32, y.round().max(0.0) as u32);
    let right = ((x.round() + w.round()) as i64).clamp(0, i64::from(width)) as u32;
    let bottom = ((y.round() + h.round()) as i64).clamp(0, i64::from(height)) as u32;
    let left = left.min(width.saturating_sub(1));
    let top = top.min(height.saturating_sub(1));
    (left, top, right.saturating_sub(left).max(1), bottom.saturating_sub(top).max(1))
}

fn fit(width: u32, height: u32) -> f32 {
    scale(width as i32, height as i32) as f32
}

fn side(length: u32, fit: f32) -> u32 {
    ((length as f32 * fit).round() as u32).max(1)
}

fn base64(picture: &RgbImage) -> String {
    STANDARD.encode(picture::png(picture))
}

/// The time as the rounds have always carried it, in UTC to the second.
pub fn utc(time: SystemTime) -> String {
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

// Howard Hinnant's days_from_civil, run backwards.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::{Element, Stroke};
    use image::Rgb;
    use std::time::Duration;

    fn shot(width: u32, height: u32, shade: u8) -> Shot {
        Arc::new(RgbImage::from_pixel(width, height, Rgb([shade, shade, shade])))
    }

    fn note(number: u32, marks: Vec<Mark>, shot: Option<Shot>) -> Note {
        Note { number, text: format!("Note {number}"), author: "Sam".into(), marks, shot }
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Mark {
        Mark::Box { area: Area::new(x, y, width, height), element: None }
    }

    fn cover(approved: bool) -> Cover<'static> {
        Cover { number: 3, title: "Checkout", sent: UNIX_EPOCH + Duration::from_secs(1_798_243_200), approved }
    }

    fn size(png: &Value) -> (u32, u32) {
        picture::read(&STANDARD.decode(png.as_str().unwrap()).unwrap()).unwrap().dimensions()
    }

    #[test]
    fn times_are_written_in_utc_to_the_second() {
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(utc(UNIX_EPOCH + Duration::from_secs(1_798_243_200 + 3723)), "2026-12-26T01:02:03Z");
        assert_eq!(utc(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn a_round_carries_its_number_time_title_and_picture() {
        let sealed = seal(&[note(1, vec![Mark::pin(10.0, 10.0)], None)], &shot(800, 600, 50), 1.0, cover(false));
        let f = &sealed.fields;
        assert_eq!((f["round"].clone(), f["sent"].clone(), f["title"].clone()), (json!(3), json!("2026-12-26T00:00:00Z"), json!("Checkout")));
        assert_eq!((f["width"].clone(), f["height"].clone()), (json!(800), json!(600)));
        assert_eq!(size(&f["image"]), (800, 600));
        assert!(!f.contains_key("approved") && !f.contains_key("pictures"));
    }

    #[test]
    fn a_big_share_shrinks_to_the_longest_edge_and_the_marks_with_it() {
        let marked = note(1, vec![area(100.0, 50.0, 200.0, 100.0)], None);
        let sealed = seal(&[marked], &shot(3136, 1568, 50), 1.0, cover(false));
        assert_eq!((sealed.fields["width"].clone(), sealed.fields["height"].clone()), (json!(1568), json!(784)));
        let mark = &sealed.fields["notes"][0]["marks"][0];
        assert_eq!((mark["x"].clone(), mark["y"].clone(), mark["width"].clone(), mark["height"].clone()), (json!(50), json!(25), json!(100), json!(50)));
    }

    #[test]
    fn a_dense_window_places_its_marks_at_its_density() {
        let sealed = seal(&[note(2, vec![Mark::pin(100.0, 40.0)], None)], &shot(900, 600, 50), 1.5, cover(false));
        let mark = &sealed.fields["notes"][0]["marks"][0];
        assert_eq!((mark["label"].clone(), mark["x"].clone(), mark["y"].clone(), mark["pin"].clone()), (json!("2"), json!(150), json!(60), json!(true)));
        assert!(mark.get("width").is_none());
    }

    #[test]
    fn a_note_lists_its_text_author_and_lettered_marks() {
        let sealed = seal(&[note(4, vec![Mark::pin(5.0, 5.0), area(20.0, 20.0, 10.0, 10.0)], None)], &shot(400, 300, 50), 1.0, cover(false));
        let described = &sealed.fields["notes"][0];
        assert_eq!((described["number"].clone(), described["text"].clone(), described["author"].clone()), (json!(4), json!("Note 4"), json!("Sam")));
        let labels: Vec<&str> = described["marks"].as_array().unwrap().iter().map(|m| m["label"].as_str().unwrap()).collect();
        assert_eq!(labels, ["4a", "4b"]);
    }

    #[test]
    fn a_drawing_brings_its_strokes_in_picture_pixels() {
        let drawing = Mark::Drawing(vec![Stroke { width: 5.0, points: vec![[10.0, 10.0], [20.4, 30.0]] }]);
        let sealed = seal(&[note(1, vec![drawing], None)], &shot(400, 300, 50), 2.0, cover(false));
        let mark = &sealed.fields["notes"][0]["marks"][0];
        assert_eq!(mark["drawing"], json!(true));
        assert_eq!(mark["strokes"], json!([{"width": 10.0, "points": [[20, 20], [41, 60]]}]));
    }

    #[test]
    fn a_mark_on_an_element_names_it_and_the_page_keeps_the_persons_words() {
        let element = Element { role: "button".into(), name: "Pay".into(), path: "window \"Shop\" > button \"Pay\"".into(), shown: "Fenster „Shop“ > Schaltfläche „Pay“".into(), own: "Schaltfläche „Pay“".into() };
        let marked = note(1, vec![Mark::Box { area: Area::new(10.0, 10.0, 50.0, 20.0), element: Some(element) }], None);
        let sealed = seal(&[marked], &shot(400, 300, 50), 1.0, cover(false));
        assert_eq!(sealed.fields["notes"][0]["marks"][0]["element"], json!({"type": "button", "name": "Pay", "path": "window \"Shop\" > button \"Pay\""}));
        assert_eq!(sealed.places["1"], "Fenster „Shop“ > Schaltfläche „Pay“");
    }

    #[test]
    fn a_crop_shows_the_spot_with_its_margin_and_stays_inside_the_shot() {
        let sealed = seal(&[note(1, vec![area(100.0, 100.0, 50.0, 30.0), Mark::pin(5.0, 5.0)], None)], &shot(400, 300, 50), 1.0, cover(false));
        let marks = &sealed.fields["notes"][0]["marks"];
        assert_eq!(size(&marks[0]["image"]), (98, 78));
        assert_eq!(size(&marks[1]["image"]), (125, 125));
    }

    #[test]
    fn notes_begun_on_other_screens_come_with_a_picture_each() {
        let earlier = shot(400, 300, 10);
        let notes = [note(1, vec![Mark::pin(5.0, 5.0)], Some(earlier.clone())), note(2, vec![Mark::pin(6.0, 6.0)], None), note(3, vec![Mark::pin(7.0, 7.0)], Some(earlier))];
        let sealed = seal(&notes, &shot(400, 300, 200), 1.0, cover(false));
        let pictures = sealed.fields["pictures"].as_array().unwrap();
        assert_eq!(pictures.len(), 2);
        assert_eq!(pictures[0]["notes"], json!([1, 3]));
        assert_eq!(pictures[1]["notes"], json!([2]));
        let on: Vec<Value> = sealed.fields["notes"].as_array().unwrap().iter().map(|n| n["picture"].clone()).collect();
        assert_eq!(on, [json!(1), json!(2), json!(1)]);
    }

    #[test]
    fn an_approval_without_notes_still_brings_the_picture() {
        let sealed = seal(&[], &shot(320, 200, 50), 1.0, cover(true));
        assert_eq!(sealed.fields["approved"], json!(true));
        assert_eq!(sealed.fields["notes"], json!([]));
        assert_eq!(size(&sealed.fields["image"]), (320, 200));
    }

    #[test]
    fn the_round_reads_back_as_the_protocol_describes_it() {
        let sealed = seal(&[note(1, vec![area(10.0, 10.0, 40.0, 40.0)], None)], &shot(400, 300, 50), 1.0, cover(true));
        let round: knightsight_protocol::Round = serde_json::from_value(Value::Object(sealed.fields)).unwrap();
        assert_eq!((round.round, round.approved, round.notes.len()), (3, true, 1));
        assert_eq!(round.notes[0].marks[0].label, "1");
    }
}
