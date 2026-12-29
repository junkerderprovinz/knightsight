//! The notes on the pinboard, kept in notes.json in the same shape as KnightSight 1.x, so the
//! notes of an older version come back after an update. Every change is on disk before the
//! person does the next thing, and a note left from the last run waits for the first share.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::RgbImage;
use serde::{Deserialize, Serialize};

use crate::picture;
use crate::snapshot::{self, SpotKind};

/// A picture of the share at its full size.
pub type Shot = Arc<RgbImage>;

/// The most marks one note holds, one letter each.
pub const MOST_MARKS: usize = 26;

/// A box in the share's own units from its top left corner: a window's pixels at 96 DPI, so a
/// mark stays on its spot when the window moves to a denser screen, and screen pixels in a
/// region.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Area { x, y, width, height }
    }
}

/// One line drawn with the pen, in the share's units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub width: f32,
    pub points: Vec<[f32; 2]>,
}

/// The element a mark was made on: its path in English for the assistant, and in the words of
/// the person's Windows for the saved page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Element {
    #[serde(rename = "type")]
    pub role: String,
    pub name: String,
    pub path: String,
    pub shown: String,
    pub own: String,
}

/// A box, which is a pin when it has no size, or a drawing whose strokes the box wraps.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Box { area: Area, element: Option<Element> },
    Drawing(Vec<Stroke>),
}

impl Mark {
    pub fn pin(x: f32, y: f32) -> Self {
        Mark::Box { area: Area::new(x, y, 0.0, 0.0), element: None }
    }

    pub fn is_pin(&self) -> bool {
        matches!(self, Mark::Box { area, .. } if area.width == 0.0 && area.height == 0.0)
    }

    pub fn kind(&self) -> SpotKind {
        match self {
            Mark::Drawing(_) => SpotKind::Drawing,
            Mark::Box { element: Some(_), .. } => SpotKind::Mark,
            _ if self.is_pin() => SpotKind::Pin,
            Mark::Box { .. } => SpotKind::Area,
        }
    }

    /// Where the mark lies. A drawing's box reaches out by half its widest stroke.
    pub fn area(&self) -> Area {
        let strokes = match self {
            Mark::Box { area, .. } => return *area,
            Mark::Drawing(strokes) => strokes,
        };
        let points = strokes.iter().flat_map(|s| &s.points);
        let Some(first) = points.clone().next() else { return Area::default() };
        let (mut left, mut top, mut right, mut bottom) = (first[0], first[1], first[0], first[1]);
        for [x, y] in points {
            (left, top, right, bottom) = (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y));
        }
        let reach = strokes.iter().map(|s| s.width / 2.0).fold(0.0, f32::max);
        Area::new(left - reach, top - reach, right - left + 2.0 * reach, bottom - top + 2.0 * reach)
    }

    pub fn strokes(&self) -> &[Stroke] {
        match self {
            Mark::Drawing(strokes) => strokes,
            Mark::Box { .. } => &[],
        }
    }

    pub fn element(&self) -> Option<&Element> {
        match self {
            Mark::Box { element, .. } => element.as_ref(),
            Mark::Drawing(_) => None,
        }
    }
}

/// The marks of one note tell apart by a letter, 3a and 3b.
pub fn label(number: u32, mark: usize, count: usize) -> String {
    if count == 1 { number.to_string() } else { format!("{number}{}", char::from(b'a' + mark as u8)) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub number: u32,
    pub text: String,
    pub author: String,
    pub marks: Vec<Mark>,
    /// The share as it looked when the note was begun, since it may show another screen by
    /// the time the notes go out.
    pub shot: Option<Shot>,
}

impl Note {
    pub fn label(&self, mark: usize) -> String {
        label(self.number, mark, self.marks.len())
    }

    /// How the page lists a note with these marks.
    pub fn view(id: u32, text: &str, author: &str, marks: &[Mark]) -> snapshot::Note {
        let kind = marks.first().map_or(SpotKind::Pin, Mark::kind);
        let strokes = (kind == SpotKind::Drawing).then(|| marks.iter().map(|m| m.strokes().len() as u32).sum());
        let spots = marks.iter().map(|mark| snapshot::Spot { kind: mark.kind(), name: mark.element().map(|e| e.shown.clone()).filter(|name| !name.is_empty()) }).collect();
        snapshot::Note { id, text: text.into(), author: author.into(), spots, kind, strokes }
    }
}

/// The notes on the pinboard and the folder they live in.
#[derive(Debug, Default)]
pub struct Notes {
    notes: Vec<Note>,
    next: u32,
    restored: bool,
    file: Option<PathBuf>,
}

impl Notes {
    /// Notes that live only in memory.
    pub fn new() -> Self {
        Notes { next: 1, ..Notes::default() }
    }

    /// The notes saved in `folder`. A file that does not read leaves the pinboard empty.
    pub fn open(folder: &Path) -> Self {
        let file = folder.join("notes.json");
        let notes = fs::read_to_string(&file).ok().and_then(|text| restore(&text)).unwrap_or_default();
        let next = notes.iter().map(|n| n.number + 1).max().unwrap_or(1);
        Notes { restored: !notes.is_empty(), notes, next, file: Some(file) }
    }

    pub fn all(&self) -> &[Note] {
        &self.notes
    }

    pub fn get(&self, number: u32) -> Option<&Note> {
        self.notes.iter().find(|n| n.number == number)
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// The number the next note gets.
    pub fn next(&self) -> u32 {
        self.next
    }

    /// Notes from the last run that no share has taken over yet.
    pub fn restored(&self) -> bool {
        self.restored
    }

    /// A new share starts without notes, except the first one after a start, which takes over
    /// those left from last time: most likely they were pinned to it.
    pub fn forget(&mut self) {
        if self.restored {
            self.restored = false;
            return;
        }
        self.notes.clear();
        self.store();
    }

    /// Notes begun on the same screen share one picture.
    pub fn add(&mut self, marks: Vec<Mark>, text: &str, author: &str, shot: Option<Shot>) -> u32 {
        let shot = shot.map(|shot| self.notes.iter().filter_map(|n| n.shot.clone()).find(|kept| **kept == *shot).unwrap_or(shot));
        let number = self.next;
        self.next += 1;
        self.notes.push(Note { number, text: text.into(), author: author.into(), marks, shot });
        self.store();
        number
    }

    pub fn update(&mut self, number: u32, marks: Vec<Mark>, text: &str, author: &str) -> bool {
        let Some(note) = self.notes.iter_mut().find(|n| n.number == number) else { return false };
        note.marks = marks;
        note.text = text.into();
        note.author = author.into();
        self.store();
        true
    }

    pub fn remove(&mut self, number: u32) -> bool {
        let before = self.notes.len();
        self.notes.retain(|n| n.number != number);
        let removed = self.notes.len() != before;
        if removed {
            self.store();
        }
        removed
    }

    pub fn clear(&mut self) {
        self.notes.clear();
        self.restored = false;
        self.store();
    }

    pub fn views(&self) -> Vec<snapshot::Note> {
        self.notes.iter().map(|n| Note::view(n.number, &n.text, &n.author, &n.marks)).collect()
    }

    // Should the disk refuse, the notes still wait in memory.
    fn store(&self) {
        if let Some(file) = &self.file {
            let _ = write(file, &save(&self.notes));
        }
    }
}

/// Written beside the file and then swapped in, so a crash in between leaves the old content or
/// the new one, never half of it.
pub(crate) fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut part = file.as_os_str().to_owned();
    part.push(".part");
    fs::write(&part, text)?;
    fs::rename(&part, file)
}

#[derive(Serialize, Deserialize)]
struct Saved {
    notes: Vec<SavedNote>,
    #[serde(default)]
    shots: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct SavedNote {
    number: u32,
    text: String,
    author: String,
    marks: Vec<SavedMark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shot: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum SavedMark {
    Drawing {
        strokes: Vec<Stroke>,
    },
    Box {
        #[serde(flatten)]
        area: Area,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        element: Option<Element>,
    },
}

fn save(notes: &[Note]) -> String {
    let mut shots: Vec<&Shot> = Vec::new();
    let notes = notes
        .iter()
        .map(|note| {
            let shot = note.shot.as_ref().map(|shot| match shots.iter().position(|kept| Arc::ptr_eq(kept, shot)) {
                Some(at) => at,
                None => {
                    shots.push(shot);
                    shots.len() - 1
                }
            });
            let marks = note
                .marks
                .iter()
                .map(|mark| match mark {
                    Mark::Drawing(strokes) => SavedMark::Drawing { strokes: strokes.clone() },
                    Mark::Box { area, element } => SavedMark::Box { area: *area, element: element.clone() },
                })
                .collect();
            SavedNote { number: note.number, text: note.text.clone(), author: note.author.clone(), marks, shot }
        })
        .collect();
    let shots = shots.iter().map(|shot| STANDARD.encode(picture::png(shot))).collect();
    serde_json::to_string(&Saved { notes, shots }).expect("notes always serialize")
}

fn restore(text: &str) -> Option<Vec<Note>> {
    let saved: Saved = serde_json::from_str(text).ok()?;
    let shots: Vec<Shot> = saved.shots.iter().map(|png| STANDARD.decode(png).ok().and_then(|png| picture::read(&png)).map(Arc::new)).collect::<Option<_>>()?;
    saved
        .notes
        .into_iter()
        .map(|note| {
            let shot = match note.shot {
                Some(at) => Some(shots.get(at)?.clone()),
                None => None,
            };
            let marks = note
                .marks
                .into_iter()
                .map(|mark| match mark {
                    SavedMark::Drawing { strokes } => Mark::Drawing(strokes),
                    SavedMark::Box { area, element } => Mark::Box { area, element },
                })
                .collect();
            Some(Note { number: note.number, text: note.text, author: note.author, marks, shot })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use image::Rgb;
    use serde_json::{Value, json};

    fn area(x: f32, y: f32, width: f32, height: f32) -> Mark {
        Mark::Box { area: Area::new(x, y, width, height), element: None }
    }

    fn drawing(widths: &[f32]) -> Mark {
        Mark::Drawing(widths.iter().map(|&width| Stroke { width, points: vec![[10.0, 20.0], [30.0, 25.0]] }).collect())
    }

    fn shot(shade: u8) -> Shot {
        Arc::new(RgbImage::from_pixel(4, 3, Rgb([shade, shade, shade])))
    }

    fn button() -> Element {
        Element { role: "button".into(), name: "Save".into(), path: "window \"Editor\" > button \"Save\"".into(), shown: "Schaltfläche „Save“".into(), own: "Schaltfläche „Save“".into() }
    }

    #[test]
    fn marks_tell_their_kind() {
        assert_eq!(Mark::pin(3.0, 4.0).kind(), SpotKind::Pin);
        assert_eq!(area(1.0, 2.0, 30.0, 40.0).kind(), SpotKind::Area);
        assert_eq!(Mark::Box { area: Area::new(1.0, 2.0, 30.0, 40.0), element: Some(button()) }.kind(), SpotKind::Mark);
        assert_eq!(drawing(&[4.0]).kind(), SpotKind::Drawing);
    }

    #[test]
    fn a_drawing_wraps_its_strokes_and_half_the_widest_pen() {
        assert_eq!(drawing(&[2.0, 6.0]).area(), Area::new(7.0, 17.0, 26.0, 11.0));
        assert_eq!(Mark::Drawing(Vec::new()).area(), Area::default());
    }

    #[test]
    fn several_marks_of_a_note_get_a_letter_each() {
        assert_eq!(label(3, 0, 1), "3");
        assert_eq!(label(3, 0, 2), "3a");
        assert_eq!(label(12, 1, 2), "12b");
    }

    #[test]
    fn the_page_names_a_note_by_its_first_mark_and_counts_the_strokes_of_a_drawing() {
        let note = Note::view(7, "Here", "Sam", &[drawing(&[1.0, 2.0]), Mark::pin(1.0, 1.0)]);
        assert_eq!((note.kind, note.spots.len(), note.strokes), (SpotKind::Drawing, 2, Some(2)));
        assert_eq!(Note::view(8, "", "", &[Mark::pin(1.0, 1.0)]).strokes, None);
    }

    #[test]
    fn notes_are_numbered_on_from_the_highest() {
        let mut notes = Notes::new();
        assert_eq!(notes.add(vec![Mark::pin(1.0, 1.0)], "a", "", None), 1);
        assert_eq!(notes.add(vec![Mark::pin(1.0, 1.0)], "b", "", None), 2);
        notes.remove(1);
        assert_eq!(notes.add(vec![Mark::pin(1.0, 1.0)], "c", "", None), 3);
    }

    #[test]
    fn notes_begun_on_the_same_picture_share_it() {
        let mut notes = Notes::new();
        notes.add(vec![Mark::pin(1.0, 1.0)], "a", "", Some(shot(9)));
        notes.add(vec![Mark::pin(2.0, 2.0)], "b", "", Some(shot(9)));
        notes.add(vec![Mark::pin(3.0, 3.0)], "c", "", Some(shot(200)));
        let shots: Vec<&Shot> = notes.all().iter().map(|n| n.shot.as_ref().unwrap()).collect();
        assert!(Arc::ptr_eq(shots[0], shots[1]));
        assert!(!Arc::ptr_eq(shots[0], shots[2]));
    }

    #[test]
    fn notes_come_back_from_the_folder_as_they_were() {
        let folder = Folder::new();
        let mut notes = Notes::open(folder.path());
        notes.add(vec![area(1.5, 2.0, 30.0, 40.0), Mark::Box { area: Area::new(5.0, 6.0, 7.0, 8.0), element: Some(button()) }], "Too wide", "Sam", Some(shot(9)));
        notes.add(vec![drawing(&[5.0])], "Circle", "", Some(shot(9)));
        notes.add(vec![Mark::pin(3.0, 4.0)], "Here", "", None);
        let back = Notes::open(folder.path());
        assert!(back.restored());
        assert_eq!(back.all(), notes.all());
        assert_eq!(back.next(), 4);
        assert!(Arc::ptr_eq(back.all()[0].shot.as_ref().unwrap(), back.all()[1].shot.as_ref().unwrap()));
    }

    #[test]
    fn the_file_keeps_the_shape_of_the_older_version() {
        let folder = Folder::new();
        let mut notes = Notes::open(folder.path());
        notes.add(vec![Mark::pin(3.0, 4.0)], "Here", "Sam", Some(shot(9)));
        notes.add(vec![drawing(&[5.0])], "Circle", "", None);
        let saved: Value = serde_json::from_str(&fs::read_to_string(folder.path().join("notes.json")).unwrap()).unwrap();
        assert_eq!(saved["notes"][0], json!({"number": 1, "text": "Here", "author": "Sam", "marks": [{"x": 3.0, "y": 4.0, "width": 0.0, "height": 0.0}], "shot": 0}));
        assert_eq!(saved["notes"][1], json!({"number": 2, "text": "Circle", "author": "", "marks": [{"strokes": [{"width": 5.0, "points": [[10.0, 20.0], [30.0, 25.0]]}]}]}));
        assert_eq!(saved["shots"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_file_the_older_version_wrote_is_read() {
        let folder = Folder::new();
        let png = STANDARD.encode(picture::png(&shot(40)));
        let text = format!(
            r#"{{"notes":[{{"number":4,"text":"Move","author":"Kim","marks":[{{"x":1,"y":2,"width":3,"height":4,"element":{{"type":"button","name":"Save","path":"p","shown":"s","own":"o"}}}}],"shot":0}}],"shots":["{png}"]}}"#
        );
        fs::write(folder.path().join("notes.json"), text).unwrap();
        let notes = Notes::open(folder.path());
        let note = &notes.all()[0];
        assert_eq!((note.number, note.text.as_str(), note.author.as_str()), (4, "Move", "Kim"));
        assert_eq!(note.marks[0].element().unwrap().role, "button");
        assert_eq!(note.shot.as_ref().unwrap().dimensions(), (4, 3));
        assert_eq!(notes.next(), 5);
    }

    #[test]
    fn an_unreadable_file_leaves_the_pinboard_empty() {
        let folder = Folder::new();
        fs::write(folder.path().join("notes.json"), "{\"notes\": [").unwrap();
        let notes = Notes::open(folder.path());
        assert!(notes.is_empty());
        assert!(!notes.restored());
    }

    #[test]
    fn the_first_share_takes_over_the_notes_from_last_time_and_the_next_starts_empty() {
        let folder = Folder::new();
        Notes::open(folder.path()).add(vec![Mark::pin(1.0, 1.0)], "Left over", "", None);
        let mut notes = Notes::open(folder.path());
        notes.forget();
        assert_eq!(notes.len(), 1);
        assert!(!notes.restored());
        notes.forget();
        assert!(notes.is_empty());
        assert!(Notes::open(folder.path()).is_empty());
    }

    #[test]
    fn an_update_changes_text_author_and_marks() {
        let mut notes = Notes::new();
        let number = notes.add(vec![Mark::pin(1.0, 1.0)], "a", "", None);
        assert!(notes.update(number, vec![area(1.0, 1.0, 5.0, 5.0)], "b", "Sam"));
        let note = notes.get(number).unwrap();
        assert_eq!((note.text.as_str(), note.author.as_str(), note.marks[0].kind()), ("b", "Sam", SpotKind::Area));
        assert!(!notes.update(99, Vec::new(), "", ""));
    }
}
