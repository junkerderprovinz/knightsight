use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use image::{Rgb, RgbImage};
use serde_json::{Value, json};

use knightsight_overlay::{self as overlay, Event};

use super::*;
use crate::snapshot::{SpotKind, TargetKind};
use crate::legacy::Legacy;
use crate::testing::Folder;

fn window() -> Target {
    Target { kind: TargetKind::Window, title: "Checkout, Firefox".into(), width: 1440, height: 900, screen: None }
}

fn shared() -> App {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.pick(TargetKind::Window);
    app.picked(Some(window()));
    app.start_share();
    app
}

fn pinboard() -> App {
    let mut app = shared();
    app.toggle_pinboard();
    app
}

fn shot() -> Shot {
    Arc::new(RgbImage::from_pixel(400, 300, Rgb([90, 90, 90])))
}

fn picture() -> Picture {
    Picture { shot: shot(), density: 1.0, title: "Checkout, Firefox".into() }
}

fn none() -> Option<Shot> {
    None
}

fn line(x: f32) -> overlay::Stroke {
    overlay::Stroke { width: 5.0, points: vec![(x, 10.0), (x + 20.0, 30.0)] }
}

fn began(mark: overlay::Mark) -> Event {
    Event::Began(mark)
}

fn pin_at(x: f32, y: f32) -> overlay::Mark {
    overlay::Mark::Pin { x, y }
}

fn drawing(x: f32) -> overlay::Mark {
    overlay::Mark::Drawing(vec![line(x)])
}

fn pin(app: &mut App, text: &str) -> u32 {
    app.on_pinboard(began(pin_at(10.0, 20.0)), none);
    let id = app.snapshot().pinboard.editing.unwrap().id;
    app.save_note(id, text, "Sam");
    id
}

fn fetch(app: &App) -> Value {
    Value::Object(app.rounds().lock().unwrap().answer(true, false))
}

#[test]
fn a_new_app_shows_the_idle_state() {
    let s = App::new("1.2.0", Desk::Unsupported).snapshot();
    assert_eq!((s.version.as_str(), s.picking, s.target, s.shared, s.working, s.error, s.preview), ("1.2.0", false, None, false, None, None, None));
    assert_eq!((s.pinboard.tool, s.pinboard.pen_width, s.pinboard.colour.as_str()), (Some(Tool::Mark), 5, "blue"));
    assert_eq!(s.desk, Desk::Unsupported);
}

#[test]
fn missing_permissions_show_until_all_are_granted() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.set_missing(Some(Missing { screen: false, input: true }));
    assert_eq!(app.snapshot().missing, Some(Missing { screen: false, input: true }));
    app.set_missing(Some(Missing { screen: false, input: false }));
    assert_eq!(app.snapshot().missing, None);
}

#[test]
fn picking_a_window_shows_until_a_window_is_clicked() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.fail(ErrorCode::Capture);
    assert!(app.pick(TargetKind::Window));
    assert!(app.snapshot().picking);
    assert_eq!(app.snapshot().error, None);
    app.picked(Some(window()));
    let s = app.snapshot();
    assert!(!s.picking);
    assert_eq!(s.target, Some(window()));
}

#[test]
fn a_region_or_screen_picker_does_not_show_the_window_hint() {
    let mut app = App::new("1.2.0", Desk::Absent);
    assert!(app.pick(TargetKind::Region));
    assert!(!app.snapshot().picking);
}

#[test]
fn a_cancelled_pick_keeps_the_target_there_was() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.pick(TargetKind::Window);
    app.picked(Some(window()));
    app.pick(TargetKind::Window);
    app.cancel_pick();
    assert!(!app.snapshot().picking);
    app.picked(None);
    assert_eq!(app.snapshot().target, Some(window()));
}

#[test]
fn nothing_is_picked_while_sharing() {
    let mut app = shared();
    assert!(!app.pick(TargetKind::Screen));
    let screen = Target { kind: TargetKind::Screen, title: "Screen 1 (1920 x 1080)".into(), width: 1920, height: 1080, screen: Some(1) };
    app.picked(Some(screen));
    assert_eq!(app.snapshot().target, Some(window()));
}

#[test]
fn a_chosen_window_follows_its_title_and_size_and_a_region_keeps_its_name() {
    let mut app = shared();
    app.retitle("Paid, Firefox".into(), 1200, 800);
    let target = app.snapshot().target.unwrap();
    assert_eq!((target.title.as_str(), target.width, target.height), ("Paid, Firefox", 1200, 800));
    let mut region = App::new("1.2.0", Desk::Absent);
    region.picked(Some(Target { kind: TargetKind::Region, title: "Region 10 x 10".into(), width: 10, height: 10, screen: None }));
    region.retitle("Other".into(), 5, 5);
    assert_eq!(region.snapshot().target.unwrap().title, "Region 10 x 10");
}

#[test]
fn sharing_needs_a_target() {
    let mut app = App::new("1.2.0", Desk::Absent);
    assert!(!app.start_share());
    assert!(!app.snapshot().shared);
    assert!(shared().snapshot().shared);
}

#[test]
fn stopping_closes_the_pinboard_and_forgets_what_went_out() {
    let mut app = pinboard();
    pin(&mut app, "One");
    app.send(&picture(), UNIX_EPOCH);
    app.toggle_pinboard();
    app.toggle_note_list();
    app.request(Action::Look, Instant::now());
    app.stop_share();
    let s = app.snapshot();
    assert!(!s.shared && !s.pinboard.open && !s.pinboard.list_open);
    assert_eq!((s.working, s.pinboard.sent), (None, None));
    assert_eq!(s.target, Some(window()));
}

#[test]
fn a_closed_window_ends_the_share_and_says_why() {
    let mut app = pinboard();
    app.set_preview(Some("data:image/png;base64,AA".into()));
    app.lose();
    let s = app.snapshot();
    assert!(!s.shared && !s.pinboard.open);
    assert_eq!((s.target, s.preview, s.error), (None, None, Some(ErrorCode::WindowClosed)));
    app.dismiss_error();
    assert_eq!(app.snapshot().error, None);
}

#[test]
fn work_shows_while_the_assistant_acts_and_fades_after_a_pause() {
    let mut app = shared();
    let start = Instant::now();
    app.request(Action::Key { keys: vec!["ctrl".into(), "s".into()] }, start);
    assert_eq!(app.snapshot().working, Some(Action::Key { keys: vec!["ctrl".into(), "s".into()] }));
    app.tick(start + Duration::from_secs(2));
    assert!(app.snapshot().working.is_some());
    app.tick(start + WORK_SPAN);
    assert_eq!(app.snapshot().working, None);
}

#[test]
fn each_click_of_the_assistant_shows_where_it_went_until_the_share_ends() {
    let mut app = shared();
    assert_eq!(app.snapshot().clicked, None);
    app.clicked(0.25, 0.5);
    let first = app.snapshot().clicked.unwrap();
    assert_eq!((first.x, first.y), (0.25, 0.5));
    app.clicked(0.25, 0.5);
    assert_ne!(app.snapshot().clicked.unwrap().n, first.n);
    app.stop_share();
    assert_eq!(app.snapshot().clicked, None);
}

#[test]
fn a_click_without_a_share_shows_nothing() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.clicked(0.5, 0.5);
    assert_eq!(app.snapshot().clicked, None);
}

#[test]
fn requests_without_a_share_show_no_work() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.request(Action::Look, Instant::now());
    assert_eq!(app.snapshot().working, None);
}

#[test]
fn the_pinboard_opens_only_while_sharing() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.toggle_pinboard();
    assert!(!app.snapshot().pinboard.open);
    let mut app = shared();
    app.toggle_pinboard();
    assert!(app.snapshot().pinboard.open);
    app.toggle_note_list();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.toggle_pinboard();
    let board = app.snapshot().pinboard;
    assert!(!board.open && !board.list_open && board.editing.is_none());
}

#[test]
fn the_pen_width_stays_whole_and_within_its_range() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.set_pen_width(7.6);
    assert_eq!(app.snapshot().pinboard.pen_width, 8);
    app.set_pen_width(0.2);
    assert_eq!(app.snapshot().pinboard.pen_width, PEN_MIN);
    app.set_pen_width(99.0);
    assert_eq!(app.snapshot().pinboard.pen_width, PEN_MAX);
}

#[test]
fn tool_colour_and_pen_width_are_kept_and_the_last_two_outlast_a_restart() {
    let folder = Folder::new();
    let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    app.set_tool(Tool::Pen);
    app.set_bar_colour("teal");
    app.set_pen_width(12.0);
    assert_eq!(app.snapshot().pinboard.tool, Some(Tool::Pen));
    let again = App::open("1.2.0", Desk::Absent, folder.path().to_owned()).snapshot().pinboard;
    assert_eq!((again.colour.as_str(), again.pen_width, again.tool), ("teal", 12, Some(Tool::Mark)));
}

#[test]
fn the_x_goes_to_the_tray_and_minimising_to_the_taskbar_until_set_otherwise() {
    let app = App::new("1.2.0", Desk::Absent);
    let window = app.snapshot().window;
    assert!(window.close_to_tray && !window.minimise_to_tray);
}

#[test]
fn where_the_window_goes_outlasts_a_restart() {
    let folder = Folder::new();
    let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    app.set_close_to_tray(false);
    app.set_minimise_to_tray(true);
    let mut again = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    again.set_tray(true);
    assert!(!again.closes_to_tray() && again.minimises_to_tray());
}

#[test]
fn the_picked_language_outlasts_a_restart() {
    let folder = Folder::new();
    let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    assert_eq!(app.language(), None);
    app.set_language("ja");
    assert_eq!(App::open("1.2.0", Desk::Absent, folder.path().to_owned()).language(), Some(Lang::Ja));
}

#[test]
fn without_a_tray_the_window_never_goes_there() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.set_minimise_to_tray(true);
    assert!(!app.closes_to_tray() && !app.minimises_to_tray());
    app.set_tray(true);
    assert!(app.closes_to_tray() && app.minimises_to_tray());
}

fn legacy(colour: &str, width: &str) -> Legacy {
    Legacy { bar_colour: Some(colour.into()), pen_width: Some(width.into()), author: None }
}

#[test]
fn the_bar_colour_and_pen_width_of_1x_carry_over_into_a_first_start() {
    let folder = Folder::new();
    let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    app.carry_over(&legacy("pink", "9"));
    let board = app.snapshot().pinboard;
    assert_eq!((board.colour.as_str(), board.pen_width), ("magenta", 9));
    let again = App::open("1.2.0", Desk::Absent, folder.path().to_owned()).snapshot().pinboard;
    assert_eq!((again.colour.as_str(), again.pen_width), ("magenta", 9));
}

#[test]
fn settings_of_its_own_win_over_those_of_1x() {
    let folder = Folder::new();
    let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    app.set_bar_colour("");
    app.set_pen_width(3.0);
    let mut again = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    again.carry_over(&legacy("violet", "20"));
    let board = again.snapshot().pinboard;
    assert_eq!((board.colour.as_str(), board.pen_width), ("", 3));
}

#[test]
fn what_1x_left_unreadable_keeps_the_defaults() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.carry_over(&legacy("chartreuse", "99"));
    let board = app.snapshot().pinboard;
    assert_eq!((board.colour.as_str(), board.pen_width), ("blue", 5));
}

#[test]
fn a_spot_begins_a_new_note_named_by_the_number_it_will_get() {
    let mut app = pinboard();
    app.on_pinboard(began(overlay::Mark::Area(overlay::Bounds { x: 1.0, y: 2.0, width: 30.0, height: 40.0 })), none);
    let editing = app.snapshot().pinboard.editing.unwrap();
    assert_eq!((editing.id, editing.kind, editing.spots.len(), editing.text.as_str()), (1, SpotKind::Area, 1, ""));
}

#[test]
fn spots_are_only_placed_on_an_open_pinboard() {
    let mut app = shared();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    assert_eq!(app.snapshot().pinboard.editing, None);
}

#[test]
fn shift_adds_spots_to_the_open_note_and_a_plain_spot_starts_over() {
    let mut app = pinboard();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.on_pinboard(Event::Added(overlay::Mark::Area(overlay::Bounds { x: 1.0, y: 2.0, width: 3.0, height: 4.0 })), none);
    assert_eq!(app.snapshot().pinboard.editing.unwrap().spots.len(), 2);
    app.on_pinboard(began(pin_at(5.0, 5.0)), none);
    assert_eq!(app.snapshot().pinboard.editing.unwrap().spots.len(), 1);
}

#[test]
fn a_note_holds_at_most_one_spot_per_letter() {
    let mut app = pinboard();
    for i in 0..40 {
        app.on_pinboard(Event::Added(pin_at(i as f32, 1.0)), none);
    }
    assert_eq!(app.snapshot().pinboard.editing.unwrap().spots.len(), MOST_MARKS);
}

#[test]
fn the_pen_goes_on_with_the_drawing_being_made() {
    let mut app = pinboard();
    app.on_pinboard(began(drawing(0.0)), none);
    app.on_pinboard(Event::Drew(line(40.0)), none);
    app.on_pinboard(Event::Drew(line(80.0)), none);
    let editing = app.snapshot().pinboard.editing.unwrap();
    assert_eq!((editing.kind, editing.spots.len(), editing.strokes), (SpotKind::Drawing, 1, Some(3)));
}

#[test]
fn a_drawing_added_with_shift_takes_the_strokes_that_follow() {
    let mut app = pinboard();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.on_pinboard(Event::Added(drawing(0.0)), none);
    app.on_pinboard(Event::Drew(line(40.0)), none);
    let editing = app.snapshot().pinboard.editing.unwrap();
    assert_eq!((editing.kind, editing.spots.len(), editing.strokes), (SpotKind::Pin, 2, None));
    assert_eq!(app.draft().unwrap().marks[1].strokes().len(), 2);
}

#[test]
fn a_stroke_with_no_drawing_to_go_on_with_begins_one() {
    let mut app = pinboard();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.save_note(1, "Pinned", "");
    app.on_pinboard(Event::Drew(line(0.0)), none);
    let editing = app.snapshot().pinboard.editing.unwrap();
    assert_eq!((editing.id, editing.kind, editing.strokes), (2, SpotKind::Drawing, Some(1)));
}

#[test]
fn a_mark_is_taken_out_of_the_open_note_while_one_is_left() {
    let mut app = pinboard();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.on_pinboard(Event::Added(pin_at(2.0, 2.0)), none);
    app.on_pinboard(Event::Removed(0), none);
    assert_eq!(app.draft().unwrap().marks, [Mark::pin(2.0, 2.0)]);
    app.on_pinboard(Event::Removed(0), none);
    assert_eq!(app.draft().unwrap().marks.len(), 1);
    app.on_pinboard(Event::Removed(7), none);
    assert_eq!(app.draft().unwrap().marks.len(), 1);
}

#[test]
fn a_click_on_a_saved_mark_opens_its_note() {
    let mut app = pinboard();
    let id = pin(&mut app, "One");
    app.on_pinboard(Event::Opened(id), none);
    assert_eq!(app.snapshot().pinboard.editing.unwrap().text, "One");
}

#[test]
fn a_new_note_keeps_the_share_as_it_looked_when_begun() {
    let mut app = pinboard();
    let first = shot();
    app.on_pinboard(began(pin_at(1.0, 1.0)), || Some(first.clone()));
    app.on_pinboard(Event::Added(pin_at(2.0, 2.0)), || panic!("a mark joining a note takes no new picture"));
    app.save_note(1, "Here", "Sam");
    assert!(Arc::ptr_eq(app.notes()[0].shot.as_ref().unwrap(), &first));
}

#[test]
fn saving_puts_the_note_on_the_list_with_its_text_and_author() {
    let mut app = pinboard();
    let id = pin(&mut app, "The button jumps");
    let board = app.snapshot().pinboard;
    assert_eq!(board.editing, None);
    assert_eq!(board.notes.len(), 1);
    assert_eq!((board.notes[0].id, board.notes[0].text.as_str(), board.notes[0].author.as_str()), (id, "The button jumps", "Sam"));
}

#[test]
fn saving_another_note_than_the_open_one_does_nothing() {
    let mut app = pinboard();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.save_note(42, "Elsewhere", "");
    assert!(app.snapshot().pinboard.notes.is_empty());
    assert!(app.snapshot().pinboard.editing.is_some());
}

#[test]
fn going_to_a_note_opens_it_and_saving_changes_it_in_place() {
    let mut app = pinboard();
    let first = pin(&mut app, "One");
    pin(&mut app, "Two");
    app.toggle_note_list();
    assert!(app.go_to_note(first));
    let board = app.snapshot().pinboard;
    assert!(!board.list_open);
    let editing = board.editing.unwrap();
    assert_eq!((editing.id, editing.text.as_str(), editing.author.as_str()), (first, "One", "Sam"));
    app.on_pinboard(Event::Added(pin_at(9.0, 9.0)), none);
    app.save_note(first, "One, changed", "Kim");
    let notes = app.snapshot().pinboard.notes;
    assert_eq!(notes.len(), 2);
    assert_eq!((notes[0].text.as_str(), notes[0].author.as_str(), notes[0].spots.len()), ("One, changed", "Kim", 2));
}

#[test]
fn going_to_a_note_that_is_gone_changes_nothing() {
    let mut app = pinboard();
    assert!(!app.go_to_note(3));
    assert_eq!(app.snapshot().pinboard.editing, None);
}

#[test]
fn deleting_the_open_note_closes_the_editor() {
    let mut app = pinboard();
    let id = pin(&mut app, "One");
    app.go_to_note(id);
    app.delete_note(id);
    let board = app.snapshot().pinboard;
    assert!(board.notes.is_empty() && board.editing.is_none());
}

#[test]
fn deleting_another_note_keeps_the_editor_open() {
    let mut app = pinboard();
    let id = pin(&mut app, "One");
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.delete_note(id);
    let board = app.snapshot().pinboard;
    assert!(board.notes.is_empty());
    assert!(board.editing.is_some());
}

#[test]
fn a_stroke_is_taken_back_until_one_is_left() {
    let mut app = pinboard();
    app.on_pinboard(began(drawing(0.0)), none);
    app.on_pinboard(Event::Drew(line(40.0)), none);
    let id = app.snapshot().pinboard.editing.unwrap().id;
    app.undo_stroke(id);
    assert_eq!(app.snapshot().pinboard.editing.unwrap().strokes, Some(1));
    app.undo_stroke(id);
    assert_eq!(app.snapshot().pinboard.editing.unwrap().strokes, Some(1));
}

#[test]
fn dropping_the_note_throws_the_unsaved_spots_away() {
    let mut app = pinboard();
    app.on_pinboard(began(pin_at(1.0, 1.0)), none);
    app.drop_note();
    let board = app.snapshot().pinboard;
    assert!(board.editing.is_none() && board.notes.is_empty());
}

#[test]
fn sending_hands_the_notes_over_and_empties_the_pinboard() {
    let mut app = pinboard();
    pin(&mut app, "One");
    pin(&mut app, "Two");
    app.toggle_note_list();
    app.send(&picture(), UNIX_EPOCH);
    let board = app.snapshot().pinboard;
    assert!(board.notes.is_empty() && !board.open && !board.list_open);
    assert_eq!(board.sent, Some(Sent { notes: 2, approved: false }));
    assert!(!board.fetched);
    let round = fetch(&app);
    assert_eq!(round["round"], json!(1));
    assert_eq!(round["title"], json!("Checkout, Firefox"));
    assert_eq!(round["notes"].as_array().unwrap().len(), 2);
    assert!(app.snapshot().pinboard.fetched);
}

#[test]
fn an_empty_pinboard_sends_nothing() {
    let mut app = pinboard();
    app.send(&picture(), UNIX_EPOCH);
    assert_eq!(app.snapshot().pinboard.sent, None);
    assert_eq!(fetch(&app), json!({"round": 0}));
}

#[test]
fn approving_alone_leaves_the_notes_on_the_pinboard() {
    let mut app = pinboard();
    pin(&mut app, "One");
    app.approve(false, &picture(), UNIX_EPOCH);
    let board = app.snapshot().pinboard;
    assert_eq!(board.sent, Some(Sent { notes: 0, approved: true }));
    assert_eq!(board.notes.len(), 1);
    let round = fetch(&app);
    assert_eq!((round["approved"].clone(), round["notes"].clone()), (json!(true), json!([])));
}

#[test]
fn approving_with_the_notes_sends_them_along() {
    let mut app = pinboard();
    pin(&mut app, "One");
    app.approve(true, &picture(), UNIX_EPOCH);
    let board = app.snapshot().pinboard;
    assert_eq!(board.sent, Some(Sent { notes: 1, approved: true }));
    assert!(board.notes.is_empty());
    assert_eq!(fetch(&app)["notes"].as_array().unwrap().len(), 1);
}

#[test]
fn reopening_the_pinboard_clears_what_was_sent() {
    let mut app = pinboard();
    pin(&mut app, "One");
    app.send(&picture(), UNIX_EPOCH);
    app.toggle_pinboard();
    assert_eq!(app.snapshot().pinboard.sent, None);
}

#[test]
fn the_page_of_notes_is_made_without_sending_them() {
    let mut app = pinboard();
    assert_eq!(app.notes_page(&picture(), UNIX_EPOCH, Lang::En), None);
    pin(&mut app, "Keep <this>");
    let page = app.notes_page(&picture(), UNIX_EPOCH, Lang::En).unwrap();
    assert!(page.contains("Keep &lt;this&gt;"));
    assert_eq!(app.snapshot().pinboard.notes.len(), 1);
    assert_eq!(fetch(&app), json!({"round": 0}));
}

#[test]
fn notes_from_last_time_wait_for_the_first_share_and_go_with_the_next() {
    let folder = Folder::new();
    {
        let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
        app.pick(TargetKind::Window);
        app.picked(Some(window()));
        app.start_share();
        app.toggle_pinboard();
        pin(&mut app, "Left over");
    }
    let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    assert_eq!(app.snapshot().pinboard.waiting, 1);
    app.picked(Some(window()));
    let board = app.snapshot().pinboard;
    assert_eq!((board.waiting, board.notes.len()), (0, 1));
    app.picked(Some(window()));
    assert!(app.snapshot().pinboard.notes.is_empty());
}

#[test]
fn a_round_sent_before_a_restart_still_reaches_the_assistant() {
    let folder = Folder::new();
    {
        let mut app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
        app.picked(Some(window()));
        app.start_share();
        app.toggle_pinboard();
        pin(&mut app, "Sent");
        app.send(&picture(), UNIX_EPOCH);
    }
    let app = App::open("1.2.0", Desk::Absent, folder.path().to_owned());
    assert_eq!(fetch(&app)["notes"][0]["text"], json!("Sent"));
}

#[test]
fn setting_up_the_desk_waits_for_the_prompt_and_says_how_it_went() {
    let mut app = App::new("1.2.0", Desk::Absent);
    assert!(app.set_up_desk());
    assert_eq!(app.snapshot().desk, Desk::SettingUp);
    assert!(!app.set_up_desk());
    app.desk_set_up(Err(DeskTrouble::Declined));
    assert_eq!(app.snapshot().desk, Desk::Failed { reason: DeskFailure::Declined });
    assert!(app.set_up_desk());
    app.desk_set_up(Err(DeskTrouble::Other));
    assert_eq!(app.snapshot().desk, Desk::Failed { reason: DeskFailure::Unknown });
    assert!(app.set_up_desk());
    app.desk_set_up(Ok(()));
    assert_eq!(app.snapshot().desk, Desk::Closed);
}

#[test]
fn the_desk_opens_closes_and_is_removed_from_closed_only() {
    let mut app = App::new("1.2.0", Desk::Closed);
    assert!(!app.close_desk());
    assert!(app.open_desk());
    assert_eq!(app.snapshot().desk, Desk::Opening);
    assert!(!app.remove_desk());
    app.on_desk(DeskEvent::Connected);
    assert_eq!(app.snapshot().desk, Desk::Open { shown: false });
    assert!(app.close_desk());
    assert_eq!(app.snapshot().desk, Desk::Closed);
    assert!(app.remove_desk());
    app.desk_removed(Err(DeskTrouble::Declined));
    assert_eq!(app.snapshot().desk, Desk::Closed);
    app.desk_removed(Ok(()));
    assert_eq!(app.snapshot().desk, Desk::Absent);
}

#[test]
fn the_desk_is_shown_and_put_away_only_while_it_is_open() {
    let mut app = App::new("1.2.0", Desk::Closed);
    app.on_desk(DeskEvent::Shown(true));
    assert_eq!(app.snapshot().desk, Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::Connected);
    app.on_desk(DeskEvent::Shown(true));
    assert_eq!(app.snapshot().desk, Desk::Open { shown: true });
    app.on_desk(DeskEvent::Shown(false));
    assert_eq!(app.snapshot().desk, Desk::Open { shown: false });
}

#[test]
fn a_shown_desk_closes_like_a_hidden_one_and_opens_hidden_again() {
    let mut app = App::new("1.2.0", Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::Connected);
    app.on_desk(DeskEvent::Shown(true));
    assert!(app.close_desk());
    app.on_desk(DeskEvent::Shown(false));
    assert_eq!(app.snapshot().desk, Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::Connected);
    assert_eq!(app.snapshot().desk, Desk::Open { shown: false });
}

#[test]
fn a_cancelled_password_prompt_leaves_the_desk_closed() {
    let mut app = App::new("1.2.0", Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::Ended);
    assert_eq!(app.snapshot().desk, Desk::Closed);
}

#[test]
fn a_wrong_password_is_named_and_the_desk_can_be_opened_again() {
    let mut app = App::new("1.2.0", Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::SignInFailed);
    assert_eq!(app.snapshot().desk, Desk::Failed { reason: DeskFailure::SignIn });
    assert!(!app.set_up_desk());
    assert!(app.open_desk());
    assert_eq!(app.snapshot().desk, Desk::Opening);
}

#[test]
fn a_desk_that_does_not_open_says_so_and_can_be_opened_again() {
    let mut app = App::new("1.2.0", Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::BrokeOff);
    assert_eq!(app.snapshot().desk, Desk::Failed { reason: DeskFailure::Opening });
    assert!(!app.set_up_desk());
    assert!(app.open_desk());
    app.on_desk(DeskEvent::Connected);
    app.on_desk(DeskEvent::BrokeOff);
    assert_eq!(app.snapshot().desk, Desk::Closed);
}

#[test]
fn a_desk_that_lacks_a_program_names_it_until_it_is_there() {
    let mut app = App::new("1.2.0", Desk::Missing { program: "Xvfb" });
    assert!(!app.set_up_desk());
    assert!(app.open_desk());
    app.on_desk(DeskEvent::Missing("dbus-daemon"));
    assert_eq!(app.snapshot().desk, Desk::Missing { program: "dbus-daemon" });
    assert!(app.open_desk());
    app.on_desk(DeskEvent::Connected);
    assert_eq!(app.snapshot().desk, Desk::Open { shown: false });
}

#[test]
fn a_desk_can_be_removed_after_a_wrong_password() {
    let mut app = App::new("1.2.0", Desk::Closed);
    app.open_desk();
    app.on_desk(DeskEvent::SignInFailed);
    assert!(app.remove_desk());
    app.desk_removed(Ok(()));
    assert_eq!(app.snapshot().desk, Desk::Absent);
}

#[test]
fn a_setup_that_failed_leaves_nothing_to_open_or_remove() {
    let mut app = App::new("1.2.0", Desk::Absent);
    app.set_up_desk();
    app.desk_set_up(Err(DeskTrouble::Declined));
    assert!(!app.open_desk());
    assert!(!app.remove_desk());
}

#[test]
fn a_desk_that_is_not_set_up_neither_opens_nor_reports_a_connection() {
    let mut app = App::new("1.2.0", Desk::Absent);
    assert!(!app.open_desk());
    app.on_desk(DeskEvent::Connected);
    assert_eq!(app.snapshot().desk, Desk::Absent);
    let mut unsupported = App::new("1.2.0", Desk::Unsupported);
    assert!(!unsupported.set_up_desk());
}

#[test]
fn a_pipe_another_program_holds_shows_the_core_unreachable_until_it_is_free() {
    let mut app = shared();
    app.set_reachable(false);
    assert_eq!(app.snapshot().error, Some(ErrorCode::Unreachable));
    app.dismiss_error();
    assert_eq!(app.snapshot().error, Some(ErrorCode::Unreachable));
    app.lose();
    assert_eq!(app.snapshot().error, Some(ErrorCode::Unreachable));
    app.set_reachable(true);
    assert_eq!(app.snapshot().error, Some(ErrorCode::WindowClosed));
}

#[test]
fn the_core_coming_back_leaves_no_error_behind() {
    let mut app = shared();
    app.set_reachable(false);
    app.set_reachable(true);
    assert_eq!(app.snapshot().error, None);
}

#[test]
fn saving_a_note_puts_the_tool_down() {
    let mut app = pinboard();
    pin(&mut app, "Here");
    assert_eq!(app.snapshot().pinboard.tool, None);
}
