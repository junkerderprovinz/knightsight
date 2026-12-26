use super::*;
use serde_json::json;

#[test]
fn a_click_on_an_element_reads_as_the_panel_expects_it() {
    let request: Request = serde_json::from_value(json!({"cmd": "click", "ref": "e12", "double": true})).unwrap();
    assert_eq!(request, Request::Click(Point { at: Target::Element("e12".into()), right: false, double: true, foreground: false }));
}

#[test]
fn a_click_at_a_point_keeps_its_coordinates() {
    let request: Request = serde_json::from_value(json!({"cmd": "click", "x": 10.5, "y": 20})).unwrap();
    assert_eq!(request, Request::Click(Point { at: Target::Spot { x: 10.5, y: 20.0 }, right: false, double: false, foreground: false }));
}

#[test]
fn every_request_writes_the_fields_the_old_panel_reads() {
    let lines = [
        (Request::Look, json!({"cmd": "look"})),
        (Request::Scroll { at: Target::Spot { x: 1.0, y: 2.0 }, amount: 3.0 }, json!({"cmd": "scroll", "x": 1.0, "y": 2.0, "amount": 3.0})),
        (Request::Type { text: "hi".into() }, json!({"cmd": "type", "text": "hi"})),
        (Request::Key { keys: "ctrl+l".into() }, json!({"cmd": "key", "keys": "ctrl+l"})),
        (Request::Notes(Notes::Confirm { read: 4 }), json!({"cmd": "notes", "read": 4})),
        (Request::Notes(Notes::Fetch { unread: true, confirm: true }), json!({"cmd": "notes", "unread": true, "confirm": true})),
    ];
    for (request, wire) in lines {
        assert_eq!(serde_json::to_value(&request).unwrap(), wire);
        assert_eq!(serde_json::from_value::<Request>(wire).unwrap(), request);
    }
}

#[test]
fn a_refusal_says_whether_input_may_have_arrived() {
    let reply: Reply = serde_json::from_value(json!({"ok": false, "error": "Nothing is shared right now.", "delivered": "maybe"})).unwrap();
    assert!(!reply.ok);
    assert_eq!(reply.delivered, Some(Delivered::Maybe));
}

#[test]
fn a_look_brings_its_picture_and_controls() {
    let reply: Reply = serde_json::from_value(json!({
        "ok": true, "title": "Notes", "width": 800, "height": 600, "image": "iVBOR",
        "elements": [{"ref": "e1", "role": "button", "name": "Save", "x": 1, "y": 2, "width": 30, "height": 20}]
    }))
    .unwrap();
    assert_eq!(reply.elements[0], Element { r#ref: "e1".into(), role: "button".into(), name: "Save".into(), x: 1, y: 2, width: 30, height: 20 });
    assert_eq!(reply.width, Some(800));
}

#[test]
fn pinboard_fields_pass_through_untouched() {
    let wire = json!({"ok": true, "round": 3, "notes": [{"text": "move this"}]});
    let reply: Reply = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&reply).unwrap(), wire);
}

#[test]
fn one_line_holds_one_message() {
    let line = encode(&Request::Look);
    assert!(line.ends_with('\n') && !line[..line.len() - 1].contains('\n'));
    assert_eq!(decode::<Request>(&line).unwrap(), Request::Look);
}

#[test]
fn a_reply_with_only_a_round_number_brings_no_notes() {
    let reply: Reply = serde_json::from_value(json!({"ok": true, "round": 1})).unwrap();
    assert_eq!(reply.round().unwrap(), None);
}

#[test]
fn a_round_reads_boxes_pins_drawings_and_marked_elements() {
    let reply: Reply = serde_json::from_value(json!({
        "ok": true, "round": 2, "sent": "2026-11-15T13:03:12Z", "title": "Notepad", "width": 1180, "height": 720, "image": "iVBOR",
        "notes": [
            {"number": 3, "text": "Cut off.", "author": "Junker", "marks": [
                {"label": "3a", "x": 120, "y": 80, "width": 160, "height": 40, "image": "A"},
                {"label": "3b", "x": 400, "y": 300, "pin": true, "image": "B"},
                {"label": "3c", "x": 50, "y": 30, "width": 40, "height": 24, "image": "C",
                 "element": {"type": "menu item", "name": "Edit", "path": "window \"Notepad\" > menu item \"Edit\""}},
                {"label": "3d", "x": 144, "y": 69, "width": 72, "height": 57, "drawing": true, "image": "D",
                 "strokes": [{"width": 12.5, "points": [[150, 75], [180, 100]]}]}
            ]}
        ]
    }))
    .unwrap();
    let round = reply.round().unwrap().unwrap();
    assert_eq!((round.round, round.sent.as_str(), round.title.as_str(), round.width, round.height), (2, "2026-11-15T13:03:12Z", "Notepad", 1180, 720));
    assert!(!round.approved && round.pictures.is_none());
    let marks = &round.notes[0].marks;
    assert_eq!((marks[0].x, marks[0].width), (120.0, 160.0));
    assert!(marks[1].pin && !marks[1].drawing);
    assert_eq!(marks[2].element.as_ref().unwrap().path, "window \"Notepad\" > menu item \"Edit\"");
    assert_eq!(marks[3].strokes, vec![Stroke { width: 12.5, points: vec![[150.0, 75.0], [180.0, 100.0]] }]);
}

#[test]
fn a_round_from_several_screens_says_which_notes_sit_on_which_picture() {
    let reply: Reply = serde_json::from_value(json!({
        "ok": true, "round": 4, "sent": "2026-11-15T13:09:40Z", "title": "Preview", "approved": true,
        "pictures": [{"image": "A", "width": 800, "height": 600, "notes": [1]}, {"image": "B", "width": 800, "height": 580, "notes": [2]}],
        "notes": [{"number": 1, "text": "Here.", "picture": 1, "marks": []}, {"number": 2, "text": "There.", "picture": 2, "marks": []}]
    }))
    .unwrap();
    let round = reply.round().unwrap().unwrap();
    assert!(round.approved);
    assert_eq!(round.pictures.unwrap()[1], Picture { image: "B".into(), width: 800, height: 580, notes: vec![2] });
    assert_eq!(round.notes[1].picture, Some(2));
    assert_eq!(round.notes[0].author, "");
}

#[test]
fn a_note_still_reads_when_an_older_panel_adds_its_kind() {
    let reply: Reply = serde_json::from_value(json!({
        "ok": true, "round": 1, "sent": "s", "title": "t", "width": 1, "height": 1, "image": "A",
        "notes": [{"number": 1, "text": "Hm.", "kind": "bug", "marks": []}]
    }))
    .unwrap();
    assert_eq!(reply.round().unwrap().unwrap().notes[0].text, "Hm.");
}

#[test]
fn a_round_without_its_time_title_or_crops_still_reads() {
    let reply: Reply = serde_json::from_value(json!({
        "ok": true, "round": 3, "width": 10, "height": 10, "image": "A",
        "notes": [{"number": 1, "text": "Here.", "marks": [{"label": "1a", "x": 1, "y": 2}]}]
    }))
    .unwrap();
    let round = reply.round().unwrap().unwrap();
    assert_eq!((round.sent.as_str(), round.title.as_str()), ("", ""));
    assert_eq!(round.notes[0].marks[0].image, "");
}

#[test]
fn a_start_brings_a_program_with_its_arguments_or_a_page() {
    let lines = [
        (Request::Start(Launch::Program { program: "notepad.exe".into(), args: vec!["a b.txt".into()] }), json!({"cmd": "start", "program": "notepad.exe", "args": ["a b.txt"]})),
        (Request::Start(Launch::Program { program: "calc.exe".into(), args: vec![] }), json!({"cmd": "start", "program": "calc.exe"})),
        (Request::Start(Launch::Page { url: "https://example.org".into() }), json!({"cmd": "start", "url": "https://example.org"})),
    ];
    for (request, wire) in lines {
        assert_eq!(serde_json::to_value(&request).unwrap(), wire);
        assert_eq!(serde_json::from_value::<Request>(wire).unwrap(), request);
    }
}

#[test]
fn a_start_takes_a_program_or_a_page_but_not_both() {
    for wire in [
        json!({"cmd": "start"}),
        json!({"cmd": "start", "args": ["x"]}),
        json!({"cmd": "start", "program": "notepad.exe", "url": "https://example.org"}),
        json!({"cmd": "start", "url": "https://example.org", "args": ["x"]}),
    ] {
        assert!(serde_json::from_value::<Request>(wire.clone()).is_err(), "{wire}");
    }
}
