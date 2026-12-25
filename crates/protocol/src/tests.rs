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
