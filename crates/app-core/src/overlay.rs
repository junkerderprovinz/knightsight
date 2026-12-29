//! Between the core and the overlay: the notes as the pinboard surface draws them, the marks it
//! hands back, and what a picker's answer makes of the target.

use knightsight_desk::geometry::Rect;
use knightsight_desk::marking::{MarkedElement, Target as Marked};
use knightsight_overlay as overlay;

use crate::App;
use crate::lang::Lang;
use crate::notes::{Area, Element, Mark, Stroke};
use crate::snapshot::{Target, TargetKind, Tool};

impl From<overlay::Bounds> for Area {
    fn from(b: overlay::Bounds) -> Self {
        Area::new(b.x, b.y, b.width, b.height)
    }
}

impl From<Area> for overlay::Bounds {
    fn from(a: Area) -> Self {
        overlay::Bounds { x: a.x, y: a.y, width: a.width, height: a.height }
    }
}

impl From<overlay::Stroke> for Stroke {
    fn from(s: overlay::Stroke) -> Self {
        Stroke { width: s.width, points: s.points.into_iter().map(|(x, y)| [x, y]).collect() }
    }
}

impl From<&Stroke> for overlay::Stroke {
    fn from(s: &Stroke) -> Self {
        overlay::Stroke { width: s.width, points: s.points.iter().map(|&[x, y]| (x, y)).collect() }
    }
}

impl From<overlay::Mark> for Mark {
    fn from(mark: overlay::Mark) -> Self {
        match mark {
            overlay::Mark::Pin { x, y } => Mark::pin(x, y),
            overlay::Mark::Area(bounds) => Mark::Box { area: bounds.into(), element: None },
            overlay::Mark::Element(bounds, target) => Mark::Box {
                area: bounds.into(),
                element: Some(Element { role: target.element.role, name: target.element.name, path: target.element.path, shown: target.shown, own: target.own }),
            },
            overlay::Mark::Drawing(strokes) => Mark::Drawing(strokes.into_iter().map(Stroke::from).collect()),
        }
    }
}

impl From<&Mark> for overlay::Mark {
    fn from(mark: &Mark) -> Self {
        match mark {
            Mark::Drawing(strokes) => overlay::Mark::Drawing(strokes.iter().map(overlay::Stroke::from).collect()),
            Mark::Box { area, element: Some(e) } => overlay::Mark::Element(
                (*area).into(),
                Marked { element: MarkedElement { role: e.role.clone(), name: e.name.clone(), path: e.path.clone() }, shown: e.shown.clone(), own: e.own.clone() },
            ),
            Mark::Box { area, .. } if mark.is_pin() => overlay::Mark::Pin { x: area.x, y: area.y },
            Mark::Box { area, .. } => overlay::Mark::Area((*area).into()),
        }
    }
}

impl From<overlay::Tool> for Tool {
    fn from(tool: overlay::Tool) -> Self {
        match tool {
            overlay::Tool::Mark => Tool::Mark,
            overlay::Tool::Pin => Tool::Pin,
            overlay::Tool::Area => Tool::Area,
            overlay::Tool::Pen => Tool::Pen,
        }
    }
}

impl From<Tool> for overlay::Tool {
    fn from(tool: Tool) -> Self {
        match tool {
            Tool::Mark => overlay::Tool::Mark,
            Tool::Pin => overlay::Tool::Pin,
            Tool::Area => overlay::Tool::Area,
            Tool::Pen => overlay::Tool::Pen,
        }
    }
}

fn marks(marks: &[Mark]) -> Vec<overlay::Mark> {
    marks.iter().map(overlay::Mark::from).collect()
}

/// How far a pin's badge reaches around its point, in the share's units.
const PIN_REACH: f32 = 16.0;

impl App {
    /// The box on the screen the open note's card stands beside: its first mark, with a pin's
    /// badge around it. `area` is where the share lies and `density` how many of its pixels
    /// make one unit.
    pub fn card_spot(&self, area: Rect, density: f32) -> Option<Rect> {
        let mark = self.draft()?.marks.first()?;
        let mut spot = mark.area();
        if mark.is_pin() {
            spot = Area::new(spot.x - PIN_REACH, spot.y - PIN_REACH, 2.0 * PIN_REACH, 2.0 * PIN_REACH);
        }
        let round = |v: f32| v.round() as i32;
        Some(Rect::new(round(area.x as f32 + spot.x * density), round(area.y as f32 + spot.y * density), round(spot.width * density), round(spot.height * density)))
    }

    /// The pinboard as the overlay draws it, `None` while it is closed.
    pub fn surface(&self, lang: Lang) -> Option<overlay::Pinboard> {
        if !self.is_shared() || !self.pinboard_open() {
            return None;
        }
        let open = self.draft().map(|draft| {
            let saved = draft.note.and_then(|number| self.notes().iter().find(|n| n.number == number));
            overlay::OpenNote {
                number: draft.note.unwrap_or_else(|| self.next_note()),
                marks: marks(&draft.marks),
                unsaved: saved.is_none_or(|note| note.marks != draft.marks),
                fresh: draft.note.is_none(),
            }
        });
        Some(overlay::Pinboard {
            tool: self.tool_in_hand().map(Into::into),
            pen_width: self.pen_width() as f32,
            notes: if self.marks_hidden() { Vec::new() } else { self.notes().iter().map(|note| overlay::Note { number: note.number, text: note.text.clone(), marks: marks(&note.marks) }).collect() },
            open,
            words: lang.words(),
        })
    }
}

/// What a picker's answer makes of the target, with the share the frame goes around.
/// `window` brings a window's title and place, `None` once it has closed.
pub fn target(picked: overlay::Picked, window: impl FnOnce(isize) -> Option<(String, Rect)>, lang: Lang) -> Option<(Target, overlay::Share)> {
    let size = |r: Rect| (r.width.max(0) as u32, r.height.max(0) as u32);
    Some(match picked {
        overlay::Picked::Window(handle) => {
            let (title, bounds) = window(handle)?;
            let (width, height) = size(bounds);
            (Target { kind: TargetKind::Window, title, width, height, screen: None }, overlay::Share::Window(handle))
        }
        overlay::Picked::Region(area) => {
            let (width, height) = size(area);
            (Target { kind: TargetKind::Region, title: lang.region(area.width, area.height), width, height, screen: None }, overlay::Share::Region(area))
        }
        overlay::Picked::Screen { number, area } => {
            let (width, height) = size(area);
            let title = lang.screen(number, area.width, area.height);
            (Target { kind: TargetKind::Screen, title, width, height, screen: Some(number as u32) }, overlay::Share::Region(area))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Desk;
    use knightsight_overlay::{Event, Key};

    fn element() -> Marked {
        Marked { element: MarkedElement { role: "button".into(), name: "Pay".into(), path: "window \"Shop\" > button \"Pay\"".into() }, shown: "Schaltfläche „Pay“".into(), own: "„Pay“".into() }
    }

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> overlay::Bounds {
        overlay::Bounds { x, y, width, height }
    }

    fn board() -> App {
        let mut app = App::new("1.2.0", Desk::Absent);
        app.picked(Some(Target { kind: TargetKind::Window, title: "Shop".into(), width: 800, height: 600, screen: None }));
        app.start_share();
        app.toggle_pinboard();
        app
    }

    #[test]
    fn every_kind_of_mark_survives_the_way_there_and_back() {
        let marks = [
            overlay::Mark::Pin { x: 3.0, y: 4.0 },
            overlay::Mark::Area(bounds(1.0, 2.0, 30.0, 40.0)),
            overlay::Mark::Element(bounds(5.0, 6.0, 70.0, 20.0), element()),
            overlay::Mark::Drawing(vec![overlay::Stroke { width: 5.0, points: vec![(1.0, 2.0), (3.0, 4.0)] }]),
        ];
        for mark in marks {
            assert_eq!(overlay::Mark::from(&Mark::from(mark.clone())), mark);
        }
    }

    #[test]
    fn an_element_mark_keeps_the_persons_words_for_the_page() {
        let Mark::Box { element: Some(e), .. } = Mark::from(overlay::Mark::Element(bounds(5.0, 6.0, 70.0, 20.0), element())) else { panic!("not an element mark") };
        assert_eq!((e.role.as_str(), e.shown.as_str(), e.own.as_str()), ("button", "Schaltfläche „Pay“", "„Pay“"));
    }

    #[test]
    fn tools_map_both_ways() {
        for tool in [Tool::Mark, Tool::Pin, Tool::Area, Tool::Pen] {
            assert_eq!(Tool::from(overlay::Tool::from(tool)), tool);
        }
    }

    #[test]
    fn a_closed_pinboard_shows_no_surface() {
        let mut app = App::new("1.2.0", Desk::Absent);
        assert_eq!(app.surface(Lang::En), None);
        app.picked(Some(Target { kind: TargetKind::Region, title: "Region".into(), width: 10, height: 10, screen: None }));
        app.start_share();
        assert_eq!(app.surface(Lang::En), None);
    }

    #[test]
    fn the_surface_carries_tool_pen_saved_notes_and_the_open_one() {
        let mut app = board();
        app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 1.0, y: 2.0 }), || None);
        app.save_note(1, "Saved", "");
        app.set_tool(Tool::Pen);
        app.set_pen_width(9.0);
        app.on_pinboard(Event::Began(overlay::Mark::Area(bounds(1.0, 1.0, 9.0, 9.0))), || None);
        let surface = app.surface(Lang::De).unwrap();
        assert_eq!((surface.tool, surface.pen_width), (Some(overlay::Tool::Pen), 9.0));
        assert_eq!(surface.notes, [overlay::Note { number: 1, text: "Saved".into(), marks: vec![overlay::Mark::Pin { x: 1.0, y: 2.0 }] }]);
        assert_eq!(surface.open, Some(overlay::OpenNote { number: 2, marks: vec![overlay::Mark::Area(bounds(1.0, 1.0, 9.0, 9.0))], unsaved: true, fresh: true }));
        assert_eq!(surface.words, Lang::De.words());
    }

    #[test]
    fn hidden_marks_leave_the_surface_to_the_open_note() {
        let mut app = board();
        app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 5.0, y: 6.0 }), || None);
        app.save_note(1, "Saved", "");
        app.toggle_marks();
        assert!(app.surface(Lang::En).unwrap().notes.is_empty());
        app.go_to_note(1);
        assert_eq!(app.surface(Lang::En).unwrap().open.unwrap().number, 1);
        app.toggle_marks();
        assert_eq!(app.surface(Lang::En).unwrap().notes.len(), 1);
    }

    #[test]
    fn a_saved_note_opened_again_is_unsaved_only_once_its_marks_change() {
        let mut app = board();
        app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 1.0, y: 2.0 }), || None);
        app.save_note(1, "Saved", "");
        app.on_pinboard(Event::Opened(1), || None);
        assert!(!app.surface(Lang::En).unwrap().open.unwrap().unsaved);
        app.on_pinboard(Event::Added(overlay::Mark::Pin { x: 5.0, y: 5.0 }), || None);
        assert!(app.surface(Lang::En).unwrap().open.unwrap().unsaved);
        app.on_pinboard(Event::Removed(1), || None);
        assert!(!app.surface(Lang::En).unwrap().open.unwrap().unsaved);
    }

    #[test]
    fn a_tool_key_takes_that_tool_and_puts_it_down_when_it_is_already_in_hand() {
        let mut app = board();
        app.on_pinboard(Event::Key(Key::Tool(overlay::Tool::Area)), || None);
        assert_eq!(app.surface(Lang::En).unwrap().tool, Some(overlay::Tool::Area));
        app.on_pinboard(Event::Key(Key::Tool(overlay::Tool::Area)), || None);
        assert_eq!(app.surface(Lang::En).unwrap().tool, None);
        assert_eq!(app.snapshot().pinboard.tool, None);
        app.on_pinboard(Event::Key(Key::Tool(overlay::Tool::Pin)), || None);
        assert_eq!(app.surface(Lang::En).unwrap().tool, Some(overlay::Tool::Pin));
    }

    #[test]
    fn escape_closes_the_note_then_puts_the_tool_down_and_leaves_the_pinboard_open() {
        let mut app = board();
        app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 1.0, y: 2.0 }), || None);
        app.on_pinboard(Event::Key(Key::Escape), || None);
        assert!(app.snapshot().pinboard.editing.is_none());
        assert_eq!(app.surface(Lang::En).unwrap().tool, Some(overlay::Tool::Mark));
        app.on_pinboard(Event::Key(Key::Escape), || None);
        assert_eq!(app.surface(Lang::En).unwrap().tool, None);
        app.on_pinboard(Event::Key(Key::Escape), || None);
        assert!(app.snapshot().pinboard.open);
    }

    #[test]
    fn a_changed_mark_hands_the_keyboard_to_its_note_card() {
        let mut app = board();
        assert!(app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 1.0, y: 2.0 }), || None));
        assert!(app.on_pinboard(Event::Added(overlay::Mark::Pin { x: 5.0, y: 5.0 }), || None));
        assert!(app.on_pinboard(Event::Removed(1), || None));
        app.save_note(1, "Saved", "");
        assert!(app.on_pinboard(Event::Opened(1), || None));
    }

    #[test]
    fn the_card_keeps_beside_the_first_mark_of_its_note() {
        let mut app = board();
        let window = Rect::new(100, 50, 800, 600);
        assert_eq!(app.card_spot(window, 1.5), None);
        app.on_pinboard(Event::Began(overlay::Mark::Area(bounds(10.0, 20.0, 100.0, 40.0))), || None);
        app.on_pinboard(Event::Added(overlay::Mark::Pin { x: 300.0, y: 300.0 }), || None);
        assert_eq!(app.card_spot(window, 1.5), Some(Rect::new(115, 80, 150, 60)));
    }

    #[test]
    fn a_pins_card_keeps_clear_of_its_badge() {
        let mut app = board();
        app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 40.0, y: 30.0 }), || None);
        assert_eq!(app.card_spot(Rect::new(100, 50, 800, 600), 2.0), Some(Rect::new(148, 78, 64, 64)));
    }

    #[test]
    fn a_tool_key_leaves_the_keyboard_with_the_pinboard() {
        let mut app = board();
        assert!(!app.on_pinboard(Event::Key(Key::Tool(overlay::Tool::Pin)), || None));
        app.on_pinboard(Event::Began(overlay::Mark::Pin { x: 1.0, y: 2.0 }), || None);
        assert!(!app.on_pinboard(Event::Key(Key::Tool(overlay::Tool::Area)), || None));
        assert!(!app.on_pinboard(Event::Key(Key::Escape), || None));
    }

    #[test]
    fn closing_the_pinboards_own_window_closes_the_pinboard() {
        let mut app = board();
        app.on_pinboard(Event::Dismissed, || None);
        assert!(!app.snapshot().pinboard.open);
        assert!(app.surface(Lang::En).is_none());
    }

    #[test]
    fn picking_the_tool_in_hand_on_the_bar_puts_it_down() {
        let mut app = board();
        app.set_tool(Tool::Pin);
        app.set_tool(Tool::Pin);
        assert_eq!(app.surface(Lang::En).unwrap().tool, None);
        assert_eq!(app.snapshot().pinboard.tool, None);
    }

    #[test]
    fn a_tool_picked_on_the_bar_is_in_hand_even_after_it_was_put_down() {
        let mut app = board();
        app.on_pinboard(Event::Key(Key::Escape), || None);
        app.set_tool(Tool::Mark);
        assert_eq!(app.surface(Lang::En).unwrap().tool, Some(overlay::Tool::Mark));
    }

    #[test]
    fn the_pinboard_opens_with_the_marker_when_every_tool_was_put_down() {
        let mut app = board();
        app.set_tool(Tool::Pen);
        app.on_pinboard(Event::Key(Key::Escape), || None);
        app.toggle_pinboard();
        app.toggle_pinboard();
        assert_eq!(app.surface(Lang::En).unwrap().tool, Some(overlay::Tool::Mark));
        assert_eq!(app.snapshot().pinboard.tool, Some(Tool::Mark));
    }

    #[test]
    fn the_window_going_away_ends_the_share_even_with_the_pinboard_closed() {
        let mut app = board();
        app.toggle_pinboard();
        app.on_pinboard(Event::Gone, || None);
        let s = app.snapshot();
        assert!(!s.shared);
        assert_eq!(s.error, Some(crate::snapshot::ErrorCode::WindowClosed));
    }

    #[test]
    fn a_picked_window_takes_its_title_and_size() {
        let (target, share) = target(overlay::Picked::Window(42), |h| (h == 42).then(|| ("Notes".to_owned(), Rect::new(10, 10, 640, 480))), Lang::En).unwrap();
        assert_eq!(target, Target { kind: TargetKind::Window, title: "Notes".into(), width: 640, height: 480, screen: None });
        assert_eq!(share, overlay::Share::Window(42));
    }

    #[test]
    fn a_window_that_closed_before_it_was_read_picks_nothing() {
        assert_eq!(target(overlay::Picked::Window(42), |_| None, Lang::En), None);
    }

    #[test]
    fn regions_and_screens_are_named_in_the_persons_language() {
        let (region, share) = target(overlay::Picked::Region(Rect::new(5, 5, 960, 540)), |_| None, Lang::De).unwrap();
        assert_eq!((region.kind, region.title.as_str(), region.width, region.height), (TargetKind::Region, "Bereich 960 x 540", 960, 540));
        assert_eq!(share, overlay::Share::Region(Rect::new(5, 5, 960, 540)));
        let (screen, _) = target(overlay::Picked::Screen { number: 2, area: Rect::new(1920, 0, 2560, 1440) }, |_| None, Lang::En).unwrap();
        assert_eq!((screen.title.as_str(), screen.screen), ("Screen 2 (2560 x 1440)", Some(2)));
    }
}
