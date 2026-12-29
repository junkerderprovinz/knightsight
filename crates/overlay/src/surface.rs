//! The pinboard's surface over the share: what the person's presses, drags and keys on it mean,
//! and what it shows. It keeps no notes of its own. It draws the pinboard the shell sent last
//! and hands every change back as an [`Event`].

use knightsight_desk::marking::{self, Part};

use crate::motion;
use crate::spot::{self, MOST_MARKS};
use crate::{Event, Key, Mark, Pinboard, Rect, Stroke, Tool};

/// How far the pointer travels before a press becomes a drag, at 96 DPI.
const DRAG_START: f32 = 6.0;
/// How long a reading of the elements stays fresh, since the window may change under the pinboard.
const PARTS_AGE: f64 = 2000.0;
/// One swell of a note's badges, in milliseconds, and how long they swell when the shell asks to
/// find the note.
const SWELL: f64 = 600.0;
const FLASH_SPAN: f64 = 3.0 * SWELL;

/// The keys the surface knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Tool(Tool),
    Up,
    Down,
    Escape,
}

/// What an input led to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outcome {
    pub event: Option<Event>,
    pub redraw: bool,
    /// A mark could not be added or taken away.
    pub beep: bool,
    /// The input meant nothing here, so a key may go on to whoever wants it.
    pub ignored: bool,
}

impl Outcome {
    fn event(event: Event) -> Outcome {
        Outcome { event: Some(event), redraw: true, ..Outcome::default() }
    }

    fn redraw(redraw: bool) -> Outcome {
        Outcome { redraw, ..Outcome::default() }
    }

    fn beep() -> Outcome {
        Outcome { beep: true, ..Outcome::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Cross,
    Hand,
}

/// Where the stroke being drawn goes once the button comes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goes {
    NewNote,
    NewDrawing,
    LastDrawing,
}

/// One mark as it is drawn, in screen pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub mark: Mark,
    pub label: String,
    pub badge: Rect,
    /// Belongs to the note that is open.
    pub open: bool,
    /// Without a tool in hand a box lets clicks through to the window under the pinboard.
    pub hollow: bool,
    /// How large a flash makes the badge, 1 at rest.
    pub swell: f32,
    /// The note's words, which stand beside the badge.
    pub bubble: Option<String>,
}

/// A card with a line or two beside the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    pub first: String,
    pub second: String,
    pub near: Rect,
}

/// Everything the surface shows, in screen pixels.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// A veil too faint to see over the whole share while a tool is in hand, so it takes every
    /// click.
    pub veil: bool,
    pub marks: Vec<Drawn>,
    pub draft: Option<Rect>,
    /// The element a click would mark.
    pub hover: Option<Rect>,
    pub chip: Option<Chip>,
    /// The stroke being drawn.
    pub ink: Option<Stroke>,
}

#[derive(Debug, Default)]
pub struct Surface {
    board: Option<Pinboard>,
    pub area: Rect,
    pub density: f32,
    /// The screen's scale against 96 DPI, for the badges and how far a drag must go.
    pub k: f32,
    parts: Option<Vec<Part>>,
    parts_read: f64,
    reading: bool,
    /// The smallest element under the pointer, and the one a click marks, which the wheel and
    /// the arrow keys move out from it and back.
    hit: Option<usize>,
    part: Option<usize>,
    pointer: (i32, i32),
    down: Option<(i32, i32)>,
    draft: Option<Rect>,
    ink: Option<(Stroke, Goes)>,
    adding: bool,
    /// The saved mark under the pointer, by its note's number and its place in the note.
    hover: Option<(u32, usize)>,
    flash: Option<(u32, f64)>,
}

impl Surface {
    pub fn board(&self) -> Option<&Pinboard> {
        self.board.as_ref()
    }

    fn tool(&self) -> Option<Tool> {
        self.board.as_ref().and_then(|b| b.tool)
    }

    /// Takes the pinboard the shell sent. A new tool starts afresh from where the pointer is.
    pub fn show(&mut self, board: Option<Pinboard>) {
        let tool = board.as_ref().and_then(|b| b.tool);
        if board.is_none() || tool != self.tool() {
            self.hit = None;
            self.part = None;
            self.down = None;
            self.ink = None;
            self.draft = None;
        }
        if board.is_none() {
            self.parts = None;
            self.hover = None;
            self.flash = None;
        }
        self.board = board;
        self.aim(self.pointer);
    }

    /// Follows the share. The elements are read in screen pixels, so a share that moved has
    /// left them behind.
    pub fn place(&mut self, area: Rect, density: f32, k: f32) {
        if area != self.area && self.parts.is_some() {
            self.parts = None;
            self.hit = None;
            self.part = None;
        }
        (self.area, self.density, self.k) = (area, density, k);
    }

    /// The area to read the elements of, when a reading is due. `moved` says the pointer moved,
    /// which renews a reading that has aged.
    pub fn read_parts(&mut self, now: f64, moved: bool) -> Option<Rect> {
        let due = self.parts.is_none() || moved && now - self.parts_read > PARTS_AGE;
        if self.tool() != Some(Tool::Mark) || self.reading || !due || self.area.is_empty() {
            return None;
        }
        self.reading = true;
        Some(self.area)
    }

    /// A reading taken before the share moved is off by the move, so it is dropped and taken again.
    pub fn took_parts(&mut self, parts: Vec<Part>, at: Rect, now: f64) -> bool {
        self.reading = false;
        if at != self.area {
            return false;
        }
        self.parts = Some(parts);
        self.parts_read = now;
        self.hit = None;
        self.aim(self.pointer);
        true
    }

    pub fn flash(&mut self, note: u32, now: f64) {
        self.flash = Some((note, now));
    }

    /// Whether the scene changes on its own, so it has to be drawn again on the next tick.
    pub fn animating(&self) -> bool {
        self.flash.is_some()
    }

    fn open_marks(&self) -> Option<&[Mark]> {
        self.board.as_ref()?.open.as_ref().map(|o| o.marks.as_slice())
    }

    fn badge(&self, mark: &Mark, label: &str) -> Rect {
        spot::badge(spot::to_screen(mark.bounds(), self.area, self.density), mark.is_pin(), label, self.area, self.k)
    }

    fn mark_at(&self, number: u32, marks: &[Mark], p: (i32, i32), boxes: bool) -> Option<usize> {
        (0..marks.len()).rev().find(|&m| {
            let badge = self.badge(&marks[m], &spot::label(number, m, marks.len()));
            marks[m].shows(self.area, self.density) && spot::hits(spot::to_screen(marks[m].bounds(), self.area, self.density), badge, p, self.k, boxes)
        })
    }

    /// The mark under the point, by its note's number and its place in the note. While marking
    /// elements, or with no tool, only a badge counts, so what lies inside a box stays free.
    fn note_at(&self, p: (i32, i32)) -> Option<(u32, usize)> {
        let board = self.board.as_ref()?;
        let boxes = matches!(board.tool, Some(Tool::Pin | Tool::Area));
        let open = board.open.as_ref();
        board.notes.iter().rev().find_map(|note| {
            let marks = open.filter(|o| o.number == note.number).map_or(&note.marks, |o| &o.marks);
            self.mark_at(note.number, marks, p, boxes).map(|mark| (note.number, mark))
        })
    }

    /// A window that gives UI Automation nothing to mark, such as a game or a remote desktop, is
    /// marked with a box instead.
    fn bare(&self) -> bool {
        self.tool() == Some(Tool::Mark) && self.parts.as_ref().is_some_and(|parts| parts.iter().all(|p| p.parent.is_none()))
    }

    fn drags(&self) -> bool {
        self.tool() == Some(Tool::Area) || self.bare()
    }

    fn aim(&mut self, p: (i32, i32)) -> bool {
        let under = match (&self.parts, self.tool()) {
            (Some(parts), Some(Tool::Mark)) if self.area.contains(p.0, p.1) => marking::at(parts, p.0, p.1),
            _ => None,
        };
        if under == self.hit {
            return false;
        }
        self.hit = under;
        self.part = under;
        true
    }

    pub fn press(&mut self, p: (i32, i32), shift: bool) -> Outcome {
        let Some(board) = &self.board else { return Outcome::default() };
        let open = board.open.as_ref();
        self.adding = open.is_some() && shift;
        if board.tool == Some(Tool::Pen) {
            return self.ink(p);
        }
        if let Some(open) = open.filter(|_| self.adding) {
            let Some(own) = self.mark_at(open.number, &open.marks, p, true) else {
                self.down = Some(p);
                return Outcome::default();
            };
            if open.marks.len() < 2 {
                return Outcome::beep();
            }
            return Outcome::event(Event::Removed(own));
        }
        if open.is_some_and(|o| o.unsaved) {
            return Outcome::event(Event::FocusNote);
        }
        match self.note_at(p) {
            Some((note, _)) => Outcome::event(Event::Opened(note)),
            None => {
                self.down = Some(p);
                Outcome::default()
            }
        }
    }

    // The pen draws into the open note's drawing, with Shift into a new one beside its other
    // marks, or else starts a note of its own. A press on a mark still opens that note.
    fn ink(&mut self, p: (i32, i32)) -> Outcome {
        let Some(board) = &self.board else { return Outcome::default() };
        let open = board.open.as_ref();
        let drawing = open.is_some_and(|o| o.marks.iter().any(|m| matches!(m, Mark::Drawing(_))));
        let into = match open {
            Some(_) if drawing => Goes::LastDrawing,
            Some(o) if self.adding => {
                if o.marks.len() >= MOST_MARKS {
                    return Outcome::beep();
                }
                Goes::NewDrawing
            }
            _ => {
                if open.is_some_and(|o| o.unsaved) {
                    return Outcome::event(Event::FocusNote);
                }
                if let Some((note, _)) = self.note_at(p) {
                    return Outcome::event(Event::Opened(note));
                }
                Goes::NewNote
            }
        };
        let stroke = Stroke { width: board.pen_width, points: vec![spot::to_share(p, self.area, self.density)] };
        self.ink = Some((stroke, into));
        Outcome::redraw(true)
    }

    pub fn moved(&mut self, p: (i32, i32)) -> Outcome {
        self.pointer = p;
        let (area, density, k) = (self.area, self.density, self.k);
        if let Some((stroke, _)) = &mut self.ink {
            let at = spot::to_share(clamp(area, p), area, density);
            let last = stroke.points[stroke.points.len() - 1];
            let (dx, dy) = ((at.0 - last.0) * density, (at.1 - last.1) * density);
            if dx * dx + dy * dy < 2.0 * k * k {
                return Outcome::default();
            }
            stroke.points.push(at);
            return Outcome::redraw(true);
        }
        if let Some(d) = self.down {
            if !self.drags() {
                return Outcome::default();
            }
            let reach = DRAG_START * self.k;
            if self.draft.is_none() && ((p.0 - d.0).abs() as f32) < reach && ((p.1 - d.1).abs() as f32) < reach {
                return Outcome::default();
            }
            let p = clamp(self.area, p);
            self.draft = Some(Rect::from_edges(d.0.min(p.0), d.1.min(p.1), d.0.max(p.0), d.1.max(p.1)));
            return Outcome::redraw(true);
        }
        let mut redraw = self.aim(p);
        let over = self.note_at(p);
        if over != self.hover {
            self.hover = over;
            redraw = true;
        }
        Outcome::redraw(redraw)
    }

    pub fn released(&mut self, _p: (i32, i32)) -> Outcome {
        if let Some((stroke, into)) = self.ink.take() {
            return Outcome::event(match into {
                Goes::NewNote => Event::Began(Mark::Drawing(vec![stroke])),
                Goes::NewDrawing => Event::Added(Mark::Drawing(vec![stroke])),
                Goes::LastDrawing => Event::Drew(stroke),
            });
        }
        let Some(start) = self.down.take() else { return Outcome::default() };
        let mark = match self.draft.take() {
            Some(draft) => Some(Mark::Area(spot::in_share(draft, self.area, self.density))),
            None => self.click(start),
        };
        let Some(mark) = mark else { return Outcome::redraw(true) };
        if !self.adding {
            return Outcome::event(Event::Began(mark));
        }
        if self.open_marks().is_some_and(|m| m.len() >= MOST_MARKS) {
            return Outcome { beep: true, redraw: true, ..Outcome::default() };
        }
        Outcome::event(Event::Added(mark))
    }

    // What a click without a drag makes with the tool at hand: a pin, the element it points at,
    // or nothing for an area, which wants a drag.
    fn click(&self, at: (i32, i32)) -> Option<Mark> {
        let board = self.board.as_ref()?;
        match board.tool? {
            Tool::Pin => {
                let (x, y) = spot::to_share(at, self.area, self.density);
                Some(Mark::Pin { x, y })
            }
            Tool::Mark => {
                let (parts, part) = (self.parts.as_ref()?, self.part?);
                let shown = parts[part].bounds.intersect(self.area);
                let (open, close) = &board.words.quotes;
                let target = marking::describe(parts, part, |name| format!("{open}{name}{close}"));
                Some(Mark::Element(spot::in_share(shown, self.area, self.density), target))
            }
            Tool::Area | Tool::Pen => None,
        }
    }

    pub fn wheel(&mut self, up: bool) -> Outcome {
        self.climb(up)
    }

    // From an element out to the one around it and back towards the one first found.
    fn climb(&mut self, up: bool) -> Outcome {
        let (Some(parts), Some(part), Some(Tool::Mark)) = (&self.parts, self.part, self.tool()) else {
            return Outcome { ignored: true, ..Outcome::default() };
        };
        let next = if up { marking::up(parts, part) } else { self.hit.map(|hit| marking::down(parts, hit, part)) };
        let moved = next.is_some_and(|n| n != part);
        if moved {
            self.part = next;
        }
        Outcome::redraw(moved)
    }

    /// N, P, B and S pick the tool or put it down, Escape closes the note or puts the tool down,
    /// and the arrows walk out from an element and back. The shell makes the first two happen.
    pub fn key(&mut self, press: Press) -> Outcome {
        let Some(board) = &self.board else { return Outcome { ignored: true, ..Outcome::default() } };
        match press {
            Press::Tool(tool) => Outcome::event(Event::Key(Key::Tool(tool))),
            Press::Up => self.climb(true),
            Press::Down => self.climb(false),
            Press::Escape if board.open.is_some() || board.tool.is_some() => Outcome::event(Event::Key(Key::Escape)),
            Press::Escape => Outcome { ignored: true, ..Outcome::default() },
        }
    }

    pub fn cursor(&self, p: (i32, i32)) -> Cursor {
        if self.note_at(p).is_some() {
            Cursor::Hand
        } else if self.tool().is_none() {
            Cursor::Arrow
        } else {
            Cursor::Cross
        }
    }

    pub fn scene(&mut self, now: f64) -> Scene {
        if self.flash.is_some_and(|(_, start)| now - start > FLASH_SPAN) {
            self.flash = None;
        }
        let Some(board) = &self.board else { return Scene::default() };
        let swell = |number: u32| self.flash.filter(|&(n, _)| n == number).map_or(1.0, |(_, start)| swell((now - start) % SWELL / SWELL));
        let hollow = board.tool.is_none();
        let shown = |mark: &&Mark| mark.shows(self.area, self.density);
        let mut marks = Vec::new();
        let open = board.open.as_ref();
        for note in board.notes.iter().filter(|n| open.is_none_or(|o| o.number != n.number)) {
            let first_pin = note.marks.iter().position(Mark::is_pin);
            for (i, mark) in note.marks.iter().enumerate().filter(|(_, mark)| shown(mark)) {
                let label = spot::label(note.number, i, note.marks.len());
                let hovered = self.hover == Some((note.number, i));
                let bubble = (hovered || first_pin == Some(i)).then(|| note.text.clone()).filter(|text| !text.is_empty());
                marks.push(Drawn { mark: mark.clone(), badge: self.badge(mark, &label), label, open: false, hollow, swell: swell(note.number), bubble });
            }
        }
        if let Some(open) = open {
            for (i, mark) in open.marks.iter().enumerate().filter(|(_, mark)| shown(mark)) {
                let label = if open.fresh { "+".to_owned() } else { spot::label(open.number, i, open.marks.len()) };
                marks.push(Drawn { mark: mark.clone(), badge: self.badge(mark, &label), label, open: true, hollow, swell: swell(open.number), bubble: None });
            }
        }
        let mut scene = Scene { veil: board.tool.is_some(), marks, draft: self.draft, ink: self.ink.as_ref().map(|(s, _)| s.clone()), ..Scene::default() };
        match (&self.parts, self.part) {
            (Some(parts), Some(part)) if board.tool == Some(Tool::Mark) && self.down.is_none() => {
                let r = parts[part].bounds.intersect(self.area);
                let (open, close) = &board.words.quotes;
                let walk_up = if marking::up(parts, part).is_some() { board.words.walk_up.clone() } else { String::new() };
                scene.hover = Some(r);
                scene.chip = Some(Chip { first: marking::shown(&parts[part], |name| format!("{open}{name}{close}")), second: walk_up, near: r });
            }
            _ if self.bare() && self.draft.is_none() => {
                let near = Rect::new(self.area.x + (16.0 * self.k) as i32, self.area.y, 0, 0);
                scene.chip = Some(Chip { first: board.words.no_parts.clone(), second: String::new(), near });
            }
            _ => {}
        }
        scene
    }
}

// Up to half again as large at the middle of a swell and back.
fn swell(t: f64) -> f32 {
    let t = t as f32;
    1.0 + 0.5 * if t < 0.5 { motion::ease(2.0 * t) } else { 1.0 - motion::ease(2.0 * t - 1.0) }
}

fn clamp(area: Rect, (x, y): (i32, i32)) -> (i32, i32) {
    (x.clamp(area.x, area.right() - 1), y.clamp(area.y, area.bottom() - 1))
}

/// Where a chip of this size goes: above the element it names, or below it when the share's top
/// leaves no room, and always inside the share.
pub fn chip_spot((w, h): (f32, f32), near: Rect, room: Rect, k: f32) -> (f32, f32) {
    let margin = 8.0 * k;
    let x = (room.x as f32 + margin).max((near.x as f32).min(room.right() as f32 - margin - w));
    let mut y = near.y as f32 - margin - h;
    if y < room.y as f32 + margin {
        y = (near.bottom() as f32 + margin).min(room.bottom() as f32 - margin - h);
    }
    (x, y)
}

#[cfg(test)]
mod tests {
    use knightsight_desk::marking::MarkedElement;

    use super::*;
    use crate::{Bounds, Note, OpenNote, Target, Words};

    const AREA: Rect = Rect { x: 100, y: 100, width: 800, height: 600 };

    fn part(kind: &str, name: &str, parent: Option<usize>, [x, y, width, height]: [i32; 4]) -> Part {
        Part { kind: kind.into(), local: String::new(), name: name.into(), bounds: Rect::new(x, y, width, height), parent, layer: 0 }
    }

    // A window with a toolbar holding a Save button.
    fn parts() -> Vec<Part> {
        vec![
            part("window", "Editor", None, [100, 100, 800, 600]),
            part("tool bar", "Tools", Some(0), [100, 100, 800, 40]),
            part("button", "Save", Some(1), [110, 105, 60, 30]),
        ]
    }

    fn board(tool: Option<Tool>) -> Pinboard {
        Pinboard { tool, pen_width: 5.0, notes: Vec::new(), open: None, words: Words::default() }
    }

    fn surface(board: Pinboard) -> Surface {
        let mut s = Surface::default();
        s.place(AREA, 1.0, 1.0);
        s.show(Some(board));
        s
    }

    fn marking() -> Surface {
        let mut s = surface(self::board(Some(Tool::Mark)));
        assert_eq!(s.read_parts(0.0, false), Some(AREA));
        assert!(s.took_parts(parts(), AREA, 0.0));
        s
    }

    fn note(number: u32, marks: Vec<Mark>) -> Note {
        Note { number, text: format!("Note {number}"), marks }
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Mark {
        Mark::Area(Bounds { x, y, width, height })
    }

    fn click(s: &mut Surface, p: (i32, i32), shift: bool) -> Outcome {
        s.moved(p);
        let pressed = s.press(p, shift);
        if pressed.event.is_some() || pressed.beep {
            return pressed;
        }
        s.released(p)
    }

    #[test]
    fn marking_an_element_begins_a_note_with_its_path() {
        let mut s = marking();
        let made = click(&mut s, (120, 110), false);
        let Some(Event::Began(Mark::Element(bounds, target))) = made.event else { panic!("{made:?}") };
        assert_eq!(bounds, Bounds { x: 10.0, y: 5.0, width: 60.0, height: 30.0 });
        assert_eq!(target.element, MarkedElement { role: "button".into(), name: "Save".into(), path: "window \"Editor\" > tool bar \"Tools\" > button \"Save\"".into() });
    }

    #[test]
    fn the_element_under_the_pointer_shows_with_its_name() {
        let mut s = marking();
        assert!(s.moved((120, 110)).redraw);
        let scene = s.scene(0.0);
        assert_eq!(scene.hover, Some(Rect::new(110, 105, 60, 30)));
        let chip = scene.chip.unwrap();
        assert_eq!((chip.first.as_str(), chip.second.as_str()), ("button \"Save\"", "Scroll up or press ↑ for the part around it"));
        assert!(!s.moved((121, 110)).redraw);
    }

    #[test]
    fn the_wheel_grows_the_mark_out_and_back() {
        let mut s = marking();
        s.moved((120, 110));
        assert!(s.wheel(true).redraw);
        assert_eq!(s.scene(0.0).hover, Some(Rect::new(100, 100, 800, 40)));
        assert!(s.key(Press::Up).redraw);
        assert!(!s.key(Press::Up).redraw);
        assert_eq!(s.scene(0.0).chip.unwrap().second, "");
        s.key(Press::Down);
        s.key(Press::Down);
        assert_eq!(s.scene(0.0).hover, Some(Rect::new(110, 105, 60, 30)));
        let Some(Event::Began(Mark::Element(_, target))) = click(&mut s, (120, 110), false).event else { panic!() };
        assert_eq!(target.element.name, "Save");
    }

    #[test]
    fn a_share_that_moved_reads_its_elements_again() {
        let mut s = marking();
        s.place(Rect::new(150, 100, 800, 600), 1.0, 1.0);
        assert_eq!(s.scene(0.0).hover, None);
        assert_eq!(s.read_parts(10.0, false), Some(Rect::new(150, 100, 800, 600)));
        assert!(!s.took_parts(parts(), AREA, 10.0));
    }

    #[test]
    fn an_aged_reading_is_renewed_when_the_pointer_moves() {
        let mut s = marking();
        assert_eq!(s.read_parts(1000.0, true), None);
        assert_eq!(s.read_parts(2500.0, false), None);
        assert_eq!(s.read_parts(2500.0, true), Some(AREA));
        assert_eq!(s.read_parts(2600.0, true), None);
    }

    #[test]
    fn only_the_mark_tool_reads_elements() {
        let mut s = surface(board(Some(Tool::Pin)));
        assert_eq!(s.read_parts(0.0, false), None);
    }

    #[test]
    fn a_window_without_elements_is_marked_by_dragging_a_box() {
        let mut s = surface(board(Some(Tool::Mark)));
        s.read_parts(0.0, false);
        s.took_parts(vec![part("window", "Game", None, [100, 100, 800, 600])], AREA, 0.0);
        assert_eq!(s.scene(0.0).chip.unwrap().first, Words::default().no_parts);
        s.press((200, 200), false);
        s.moved((300, 260));
        let Some(Event::Began(mark)) = s.released((300, 260)).event else { panic!() };
        assert_eq!(mark, area(100.0, 100.0, 100.0, 60.0));
    }

    #[test]
    fn a_pin_lands_where_the_click_went_in_share_units() {
        let mut s = surface(board(Some(Tool::Pin)));
        s.place(AREA, 2.0, 2.0);
        assert_eq!(click(&mut s, (300, 200), false).event, Some(Event::Began(Mark::Pin { x: 100.0, y: 50.0 })));
    }

    #[test]
    fn an_area_needs_a_drag_beyond_a_few_pixels() {
        let mut s = surface(board(Some(Tool::Area)));
        s.press((200, 200), false);
        assert!(!s.moved((204, 204)).redraw);
        let nothing = s.released((204, 204));
        assert_eq!(nothing.event, None);
        s.press((200, 200), false);
        assert!(s.moved((260, 190)).redraw);
        assert_eq!(s.scene(0.0).draft, Some(Rect::new(200, 190, 60, 10)));
        assert_eq!(s.released((260, 190)).event, Some(Event::Began(area(100.0, 90.0, 60.0, 10.0))));
    }

    #[test]
    fn a_drag_stops_at_the_edge_of_the_share() {
        let mut s = surface(board(Some(Tool::Area)));
        s.press((800, 600), false);
        s.moved((2000, 2000));
        assert_eq!(s.scene(0.0).draft, Some(Rect::from_edges(800, 600, 899, 699)));
    }

    #[test]
    fn the_pen_begins_a_note_with_a_drawing_of_its_stroke() {
        let mut s = surface(Pinboard { pen_width: 8.0, ..board(Some(Tool::Pen)) });
        s.press((200, 200), false);
        assert!(!s.moved((200, 201)).redraw);
        assert!(s.moved((210, 205)).redraw);
        assert_eq!(s.scene(0.0).ink.unwrap().points.len(), 2);
        let stroke = Stroke { width: 8.0, points: vec![(100.0, 100.0), (110.0, 105.0)] };
        assert_eq!(s.released((210, 205)).event, Some(Event::Began(Mark::Drawing(vec![stroke]))));
    }

    #[test]
    fn the_pen_draws_on_into_the_open_notes_drawing() {
        let drawing = Mark::Drawing(vec![Stroke { width: 5.0, points: vec![(1.0, 1.0)] }]);
        let open = OpenNote { number: 1, marks: vec![drawing], unsaved: true, fresh: false };
        let mut s = surface(Pinboard { open: Some(open), ..board(Some(Tool::Pen)) });
        s.press((200, 200), false);
        assert!(matches!(s.released((200, 200)).event, Some(Event::Drew(_))));
    }

    #[test]
    fn the_pen_with_shift_adds_a_drawing_beside_the_other_marks() {
        let open = OpenNote { number: 1, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }], unsaved: false, fresh: false };
        let mut s = surface(Pinboard { open: Some(open), ..board(Some(Tool::Pen)) });
        s.press((300, 300), true);
        assert!(matches!(s.released((300, 300)).event, Some(Event::Added(Mark::Drawing(_)))));
    }

    #[test]
    fn a_stroke_is_clamped_to_the_share() {
        let mut s = surface(board(Some(Tool::Pen)));
        s.press((850, 650), false);
        s.moved((5000, 5000));
        assert_eq!(s.scene(0.0).ink.unwrap().points[1], (799.0, 599.0));
    }

    #[test]
    fn a_click_on_a_notes_badge_opens_it() {
        let mut s = surface(Pinboard { notes: vec![note(4, vec![area(100.0, 100.0, 200.0, 100.0)])], ..board(Some(Tool::Mark)) });
        assert_eq!(click(&mut s, (400, 190), false).event, Some(Event::Opened(4)));
        assert_eq!(s.cursor((400, 190)), Cursor::Hand);
        assert_eq!(s.cursor((300, 250)), Cursor::Cross);
    }

    #[test]
    fn inside_a_box_the_mark_tool_marks_what_lies_there() {
        let mut s = surface(Pinboard { notes: vec![note(4, vec![area(100.0, 100.0, 200.0, 100.0)])], ..board(Some(Tool::Mark)) });
        s.press((300, 250), false);
        assert_eq!(s.down, Some((300, 250)));
    }

    #[test]
    fn the_area_tool_opens_a_note_from_anywhere_in_its_box() {
        let mut s = surface(Pinboard { notes: vec![note(4, vec![area(100.0, 100.0, 200.0, 100.0)])], ..board(Some(Tool::Area)) });
        assert_eq!(s.press((300, 250), false).event, Some(Event::Opened(4)));
    }

    #[test]
    fn unsaved_words_send_a_stray_click_back_to_the_card() {
        let open = OpenNote { number: 2, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }], unsaved: true, fresh: false };
        let mut s = surface(Pinboard { open: Some(open), ..board(Some(Tool::Pin)) });
        assert_eq!(s.press((500, 500), false).event, Some(Event::FocusNote));
    }

    #[test]
    fn shift_adds_a_mark_to_the_open_note() {
        let open = OpenNote { number: 2, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }], unsaved: true, fresh: false };
        let mut s = surface(Pinboard { open: Some(open), ..board(Some(Tool::Pin)) });
        assert_eq!(click(&mut s, (500, 500), true).event, Some(Event::Added(Mark::Pin { x: 400.0, y: 400.0 })));
    }

    #[test]
    fn shift_on_one_of_its_marks_takes_it_away_but_never_the_last() {
        let two = OpenNote { number: 2, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }, Mark::Pin { x: 300.0, y: 300.0 }], unsaved: false, fresh: false };
        let mut s = surface(Pinboard { open: Some(two), ..board(Some(Tool::Pin)) });
        assert_eq!(s.press((405, 390), true).event, Some(Event::Removed(1)));
        let one = OpenNote { number: 2, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }], unsaved: false, fresh: false };
        s.show(Some(Pinboard { open: Some(one), ..board(Some(Tool::Pin)) }));
        assert!(s.press((110, 110), true).beep);
    }

    #[test]
    fn a_note_holds_no_more_than_one_mark_per_letter() {
        let full = OpenNote { number: 2, marks: vec![Mark::Pin { x: 700.0, y: 500.0 }; MOST_MARKS], unsaved: false, fresh: false };
        let mut s = surface(Pinboard { open: Some(full), ..board(Some(Tool::Pin)) });
        let refused = click(&mut s, (150, 150), true);
        assert!(refused.beep);
        assert_eq!(refused.event, None);
    }

    #[test]
    fn the_open_notes_marks_show_in_place_of_the_saved_ones() {
        let saved = note(2, vec![Mark::Pin { x: 5.0, y: 5.0 }]);
        let open = OpenNote { number: 2, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }, Mark::Pin { x: 50.0, y: 50.0 }], unsaved: true, fresh: false };
        let mut s = surface(Pinboard { notes: vec![saved, note(3, vec![Mark::Pin { x: 90.0, y: 90.0 }])], open: Some(open), ..board(None) });
        let labels: Vec<(String, bool)> = s.scene(0.0).marks.into_iter().map(|d| (d.label, d.open)).collect();
        assert_eq!(labels, [("3".to_owned(), false), ("2a".to_owned(), true), ("2b".to_owned(), true)]);
    }

    #[test]
    fn without_a_tool_the_boxes_are_hollow_and_nothing_is_veiled() {
        let mut s = surface(Pinboard { notes: vec![note(1, vec![area(10.0, 10.0, 50.0, 50.0)])], ..board(None) });
        let scene = s.scene(0.0);
        assert!(!scene.veil);
        assert!(scene.marks[0].hollow);
        assert_eq!(s.cursor((400, 400)), Cursor::Arrow);
        assert!(surface(board(Some(Tool::Pin))).scene(0.0).veil);
    }

    #[test]
    fn marks_left_outside_the_share_are_not_drawn() {
        let mut s = surface(Pinboard { notes: vec![note(1, vec![Mark::Pin { x: 5000.0, y: 5.0 }])], ..board(None) });
        assert!(s.scene(0.0).marks.is_empty());
    }

    #[test]
    fn a_notes_words_stand_beside_its_first_pin_and_the_badge_under_the_pointer() {
        let marks = vec![area(10.0, 50.0, 50.0, 50.0), Mark::Pin { x: 100.0, y: 100.0 }, Mark::Pin { x: 300.0, y: 300.0 }];
        let mut s = surface(Pinboard { notes: vec![note(1, marks)], ..board(None) });
        let bubbles = |s: &mut Surface| s.scene(0.0).marks.into_iter().map(|d| d.bubble.is_some()).collect::<Vec<_>>();
        assert_eq!(bubbles(&mut s), [false, true, false]);
        assert!(s.moved((410, 390)).redraw);
        assert_eq!(bubbles(&mut s), [false, true, true]);
    }

    #[test]
    fn a_note_not_saved_yet_wears_a_plus() {
        let open = OpenNote { number: 2, marks: vec![Mark::Pin { x: 5.0, y: 5.0 }], unsaved: true, fresh: true };
        let mut s = surface(Pinboard { open: Some(open), ..board(None) });
        let drawn = s.scene(0.0).marks.remove(0);
        assert_eq!((drawn.label.as_str(), drawn.open, drawn.bubble), ("+", true, None));
    }

    #[test]
    fn a_flash_swells_the_notes_badges_and_runs_out() {
        let mut s = surface(Pinboard { notes: vec![note(1, vec![Mark::Pin { x: 100.0, y: 100.0 }])], ..board(None) });
        s.flash(1, 1000.0);
        assert!(s.animating());
        assert_eq!(s.scene(1300.0).marks[0].swell, 1.5);
        assert_eq!(s.scene(1600.0).marks[0].swell, 1.0);
        assert_eq!(s.scene(2900.0).marks[0].swell, 1.0);
        assert!(!s.animating());
    }

    #[test]
    fn tool_keys_and_escape_go_to_the_shell() {
        let mut s = surface(board(Some(Tool::Mark)));
        assert_eq!(s.key(Press::Tool(Tool::Pen)).event, Some(Event::Key(Key::Tool(Tool::Pen))));
        assert_eq!(s.key(Press::Escape).event, Some(Event::Key(Key::Escape)));
        assert!(surface(board(None)).key(Press::Escape).ignored);
    }

    #[test]
    fn a_new_tool_drops_a_drag_half_done() {
        let mut s = surface(board(Some(Tool::Area)));
        s.press((200, 200), false);
        s.moved((300, 300));
        s.show(Some(board(Some(Tool::Pin))));
        assert_eq!(s.scene(0.0).draft, None);
        assert_eq!(s.released((300, 300)).event, None);
    }

    #[test]
    fn a_chip_sits_above_its_element_inside_the_share() {
        assert_eq!(chip_spot((100.0, 40.0), Rect::new(300, 300, 50, 20), AREA, 1.0), (300.0, 252.0));
        assert_eq!(chip_spot((100.0, 40.0), Rect::new(860, 300, 30, 20), AREA, 1.0), (792.0, 252.0));
    }

    #[test]
    fn a_chip_drops_below_an_element_at_the_top_of_the_share() {
        assert_eq!(chip_spot((100.0, 40.0), Rect::new(300, 110, 50, 20), AREA, 1.0), (300.0, 138.0));
    }

    #[test]
    fn element_names_take_the_persons_quotation_marks() {
        let mut s = surface(Pinboard { words: Words { quotes: ("„".into(), "“".into()), ..Words::default() }, ..board(Some(Tool::Mark)) });
        s.read_parts(0.0, false);
        s.took_parts(parts(), AREA, 0.0);
        let Some(Event::Began(Mark::Element(_, Target { shown, .. }))) = click(&mut s, (120, 110), false).event else { panic!() };
        assert_eq!(shown, "window „Editor“ > tool bar „Tools“ > button „Save“");
    }
}
