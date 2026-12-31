//! The request loop: one protocol line in, one reply line out, for whatever desk is shared.

use std::io::{self, BufRead, Write};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use knightsight_protocol::{Delivered, Notes, Point, Reply, Request, Target, encode};
use serde_json::{Map, Value};

use crate::geometry::centre;
use crate::{Action, Desk, Element, Refusal};

pub const NOTHING_SHARED: &str = "Nothing is shared right now. Choose a window or a region in the KnightSight window and start sharing.";
const NO_DESK: &str = "Programs start only on the own desk, and it is not open. Ask the person to open it in KnightSight under In the background.";

/// Answers the assistant's `notes` requests. The person sends notes on purpose, so they are
/// there whether or not anything is shared.
pub trait Pinboard {
    /// The fields the reply carries besides `ok`, empty for a confirmation.
    fn answer(&mut self, request: &Notes) -> Map<String, Value>;
}

impl<F: FnMut(&Notes) -> Map<String, Value>> Pinboard for F {
    fn answer(&mut self, request: &Notes) -> Map<String, Value> {
        self(request)
    }
}

/// A desk while it is shared, with the controls of its last look that refs point into. A new
/// share starts without them.
pub struct Share<D> {
    pub desk: D,
    elements: Vec<Element>,
    /// The size of the last look's picture, which points count in.
    seen: Option<(u32, u32)>,
    clicked: Option<(f64, f64)>,
}

impl<D: Desk> Share<D> {
    pub fn new(desk: D) -> Self {
        Share { desk, elements: Vec::new(), seen: None, clicked: None }
    }

    /// Where the last click went, as fractions of the share's width and height, told once.
    pub fn take_click(&mut self) -> Option<(f64, f64)> {
        self.clicked.take()
    }

    fn reply(&mut self, request: Request) -> Result<Reply, Refusal> {
        let action = match request {
            Request::Look => {
                let look = self.desk.look()?;
                self.elements = look.elements.clone();
                self.seen = Some((look.width, look.height));
                return Ok(Reply {
                    ok: true,
                    image: Some(STANDARD.encode(&look.png)),
                    title: Some(look.title),
                    width: Some(look.width),
                    height: Some(look.height),
                    note: look.note,
                    elements: look.elements,
                    ..Reply::default()
                });
            }
            Request::Click(Point { at, right, double, foreground }) => {
                let (x, y) = self.spot(&at)?;
                Action::Click { x, y, right, double, foreground }
            }
            Request::Scroll { at, amount } => {
                let (x, y) = self.spot(&at)?;
                Action::Scroll { x, y, amount }
            }
            Request::Type { text } => Action::Type(text),
            Request::Key { keys } => Action::Key(keys),
            Request::Start(launch) => return Ok(done(self.desk.start(&launch)?)),
            Request::Notes(_) => unreachable!("notes are answered before a share is asked"),
        };
        let message = self.desk.act(&action)?;
        if let (Action::Click { x, y, .. }, Some((width, height))) = (&action, self.seen) {
            self.clicked = Some(((x / f64::from(width.max(1))).clamp(0.0, 1.0), (y / f64::from(height.max(1))).clamp(0.0, 1.0)));
        }
        Ok(done(message))
    }

    // A ref stands for the centre of its control in the last look's picture.
    fn spot(&self, at: &Target) -> Result<(f64, f64), Refusal> {
        match at {
            Target::Spot { x, y } => Ok((*x, *y)),
            Target::Element(wanted) => self
                .elements
                .iter()
                .find(|e| e.r#ref == *wanted)
                .map(centre)
                .ok_or_else(|| Refusal::new(format!("There is no element {wanted} from the last look. Take a new look."))),
        }
    }
}

fn done(message: String) -> Reply {
    Reply { ok: true, message: Some(message), ..Reply::default() }
}

fn command(line: &str) -> Option<String> {
    let value: Value = serde_json::from_str(line.trim_end()).ok()?;
    value.get("cmd")?.as_str().map(str::to_owned)
}

/// Whether a request line goes to the open own desk, which answers it itself. A share on the
/// person's screen comes first, and the notes belong to the panel either way.
pub fn for_own_desk(line: &str, screen_shared: bool, desk_open: bool) -> bool {
    desk_open && !screen_shared && command(line).as_deref() != Some("notes")
}

/// The reply to one request line. `share` is `None` while nothing is shared.
pub fn answer<D: Desk>(line: &str, share: Option<&mut Share<D>>, pinboard: &mut dyn Pinboard) -> Reply {
    let value: Value = match serde_json::from_str(line.trim_end()) {
        Ok(value) => value,
        Err(e) => return refused(Refusal::new(format!("Unreadable request: {e}"))),
    };
    let cmd = value.get("cmd").and_then(Value::as_str);
    if cmd == Some("notes") {
        return match serde_json::from_value(value) {
            Ok(Request::Notes(notes)) => Reply { ok: true, extra: pinboard.answer(&notes), ..Reply::default() },
            Ok(_) => unreachable!("a request named notes reads as notes"),
            Err(e) => refused(Refusal::new(format!("Unreadable request: {e}"))),
        };
    }
    let Some(share) = share else {
        return refused(Refusal::new(if cmd == Some("start") { NO_DESK } else { NOTHING_SHARED }));
    };
    match read(value).and_then(|request| share.reply(request)) {
        Ok(reply) => reply,
        Err(refusal) => refused(refusal),
    }
}

fn refused(refusal: Refusal) -> Reply {
    Reply { ok: false, error: Some(refusal.message), delivered: refusal.delivered.then_some(Delivered::Maybe), ..Reply::default() }
}

// The protocol types say only that a request does not fit them. The assistant reads what is
// missing in the words the panel has always used.
fn read(value: Value) -> Result<Request, Refusal> {
    let cmd = value.get("cmd").and_then(Value::as_str).ok_or_else(|| Refusal::new("Missing cmd."))?.to_owned();
    let given = |key: &str| value.get(key).is_some_and(|v| !v.is_null());
    let text = |key: &str| value.get(key).is_some_and(Value::is_string);
    let missing = match cmd.as_str() {
        "look" => None,
        "click" | "scroll" if !given("ref") && !(given("x") && given("y")) => {
            let action = if cmd == "click" { "Click" } else { "Scroll" };
            Some(format!("{action} needs x and y or a ref from look."))
        }
        "click" => None,
        "scroll" => (!given("amount")).then(|| "Missing amount.".to_owned()),
        "type" => (!text("text")).then(|| "Missing text.".to_owned()),
        "key" => (!text("keys")).then(|| "Missing keys.".to_owned()),
        "start" if text("program") && text("url") => Some("Start takes a program or a url, not both.".to_owned()),
        "start" => (!text("program") && !text("url")).then(|| "Start needs a program or a url.".to_owned()),
        _ => Some(format!("Unknown command: {cmd}")),
    };
    if let Some(missing) = missing {
        return Err(Refusal::new(missing));
    }
    serde_json::from_value(value).map_err(|e| Refusal::new(format!("Unreadable request: {e}")))
}

/// Answers line after line until the other side hangs up. The first line that
/// is not JSON ends it, so that a web page posting to the port gets no further
/// than its HTTP request line and the commands in the body are never read.
pub fn serve(mut input: impl BufRead, mut output: impl Write, mut answer: impl FnMut(&str) -> Reply) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&line);
        let reply = answer(text.trim_end_matches(['\n', '\r']));
        output.write_all(encode(&reply).as_bytes())?;
        output.flush()?;
        if serde_json::from_str::<Value>(&text).is_err() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Look, Refusal};
    use knightsight_protocol::{Delivered, Launch, decode};
    use serde_json::json;

    #[derive(Default)]
    struct FakeDesk {
        elements: Vec<Element>,
        done: Vec<Action>,
        started: Vec<Launch>,
        refusal: Option<Refusal>,
    }

    impl Desk for FakeDesk {
        fn look(&mut self) -> Result<Look, Refusal> {
            Ok(Look { png: vec![1, 2, 3], width: 40, height: 30, title: "Notes".into(), note: Some("Covered.".into()), elements: self.elements.clone() })
        }

        fn act(&mut self, action: &Action) -> Result<String, Refusal> {
            self.done.push(action.clone());
            match self.refusal.clone() {
                Some(refusal) => Err(refusal),
                None => Ok("Done.".into()),
            }
        }

        fn start(&mut self, launch: &Launch) -> Result<String, Refusal> {
            self.started.push(launch.clone());
            Ok("Started.".into())
        }
    }

    /// A share of the person's screen, which starts nothing.
    struct Screen;

    impl Desk for Screen {
        fn look(&mut self) -> Result<Look, Refusal> {
            unreachable!("a start never looks")
        }

        fn act(&mut self, _: &Action) -> Result<String, Refusal> {
            unreachable!("a start is no action")
        }
    }

    fn button(r: &str, x: i32, y: i32, width: u32, height: u32) -> Element {
        Element { r#ref: r.into(), role: "button".into(), name: "Save".into(), x, y, width, height }
    }

    fn no_notes(_: &Notes) -> Map<String, Value> {
        panic!("the pinboard was asked")
    }

    fn ask(share: &mut Share<FakeDesk>, request: Value) -> Reply {
        answer(&request.to_string(), Some(share), &mut no_notes)
    }

    fn refusal(reply: &Reply) -> &str {
        assert!(!reply.ok, "the request went through: {reply:?}");
        reply.error.as_deref().unwrap()
    }

    #[test]
    fn nothing_shared_refuses_every_action() {
        for request in [json!({"cmd": "look"}), json!({"cmd": "click", "x": 1, "y": 2}), json!({"cmd": "frobnicate"})] {
            let reply = answer::<FakeDesk>(&request.to_string(), None, &mut no_notes);
            assert_eq!(refusal(&reply), NOTHING_SHARED);
            assert_eq!(reply.delivered, None);
        }
    }

    #[test]
    fn notes_are_answered_while_nothing_is_shared() {
        let mut asked = Vec::new();
        let mut pinboard = |request: &Notes| {
            asked.push(request.clone());
            let mut fields = Map::new();
            fields.insert("round".into(), json!(3));
            fields
        };
        let reply = answer::<FakeDesk>(r#"{"cmd":"notes","unread":true}"#, None, &mut pinboard);
        assert!(reply.ok);
        assert_eq!(reply.extra.get("round"), Some(&json!(3)));
        assert_eq!(asked, [Notes::Fetch { unread: true, confirm: false }]);
    }

    #[test]
    fn a_confirmation_reaches_the_pinboard_and_replies_ok_alone() {
        let mut asked = Vec::new();
        let mut pinboard = |request: &Notes| {
            asked.push(request.clone());
            Map::new()
        };
        let mut share = Share::new(FakeDesk::default());
        let reply = answer(r#"{"cmd":"notes","read":4}"#, Some(&mut share), &mut pinboard);
        assert_eq!(serde_json::to_value(&reply).unwrap(), json!({"ok": true}));
        assert_eq!(asked, [Notes::Confirm { read: 4 }]);
    }

    #[test]
    fn a_look_brings_the_picture_as_base64_and_its_controls() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 10, 20, 30, 10)], ..Default::default() });
        let reply = ask(&mut share, json!({"cmd": "look"}));
        assert!(reply.ok);
        assert_eq!(reply.image.as_deref(), Some("AQID"));
        assert_eq!((reply.width, reply.height), (Some(40), Some(30)));
        assert_eq!(reply.title.as_deref(), Some("Notes"));
        assert_eq!(reply.note.as_deref(), Some("Covered."));
        assert_eq!(reply.elements, [button("e1", 10, 20, 30, 10)]);
    }

    #[test]
    fn a_ref_from_the_last_look_clicks_the_centre_of_its_control() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 430, 40, 60, 31)], ..Default::default() });
        ask(&mut share, json!({"cmd": "look"}));
        let reply = ask(&mut share, json!({"cmd": "click", "ref": "e1", "double": true}));
        assert_eq!(reply.message.as_deref(), Some("Done."));
        assert_eq!(share.desk.done, [Action::Click { x: 460.0, y: 55.5, right: false, double: true, foreground: false }]);
    }

    #[test]
    fn a_ref_scrolls_at_the_centre_of_its_control() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 0, 0, 10, 10)], ..Default::default() });
        ask(&mut share, json!({"cmd": "look"}));
        ask(&mut share, json!({"cmd": "scroll", "ref": "e1", "amount": -2}));
        assert_eq!(share.desk.done, [Action::Scroll { x: 5.0, y: 5.0, amount: -2.0 }]);
    }

    #[test]
    fn a_point_passes_to_the_desk_as_it_is() {
        let mut share = Share::new(FakeDesk::default());
        ask(&mut share, json!({"cmd": "click", "x": 12, "y": 34.5, "right": true, "foreground": true}));
        assert_eq!(share.desk.done, [Action::Click { x: 12.0, y: 34.5, right: true, double: false, foreground: true }]);
    }

    #[test]
    fn typing_and_keys_pass_their_text() {
        let mut share = Share::new(FakeDesk::default());
        ask(&mut share, json!({"cmd": "type", "text": "hi\n"}));
        ask(&mut share, json!({"cmd": "key", "keys": "ctrl+l"}));
        assert_eq!(share.desk.done, [Action::Type("hi\n".into()), Action::Key("ctrl+l".into())]);
    }

    #[test]
    fn an_unknown_ref_is_refused_without_acting() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 0, 0, 10, 10)], ..Default::default() });
        ask(&mut share, json!({"cmd": "look"}));
        let reply = ask(&mut share, json!({"cmd": "click", "ref": "e12"}));
        assert_eq!(refusal(&reply), "There is no element e12 from the last look. Take a new look.");
        assert!(share.desk.done.is_empty());
    }

    #[test]
    fn a_ref_before_any_look_is_refused() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 0, 0, 10, 10)], ..Default::default() });
        let reply = ask(&mut share, json!({"cmd": "scroll", "ref": "e1", "amount": 1}));
        assert_eq!(refusal(&reply), "There is no element e1 from the last look. Take a new look.");
    }

    #[test]
    fn a_click_or_scroll_without_point_or_ref_is_refused() {
        let mut share = Share::new(FakeDesk::default());
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "click"}))), "Click needs x and y or a ref from look.");
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "scroll", "x": 5, "amount": 3}))), "Scroll needs x and y or a ref from look.");
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "click", "x": 5, "y": null}))), "Click needs x and y or a ref from look.");
    }

    #[test]
    fn missing_fields_are_named() {
        let mut share = Share::new(FakeDesk::default());
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "scroll", "x": 1, "y": 2}))), "Missing amount.");
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "type"}))), "Missing text.");
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "type", "text": 5}))), "Missing text.");
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "key"}))), "Missing keys.");
        assert_eq!(refusal(&ask(&mut share, json!({"text": "hi"}))), "Missing cmd.");
    }

    #[test]
    fn an_unknown_command_is_named() {
        let mut share = Share::new(FakeDesk::default());
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "drag", "x": 1}))), "Unknown command: drag");
    }

    #[test]
    fn an_unreadable_line_is_refused() {
        let mut share = Share::new(FakeDesk::default());
        let reply = answer(r#"{"cmd": "look""#, Some(&mut share), &mut no_notes);
        assert!(!reply.ok);
        assert!(reply.error.unwrap().starts_with("Unreadable request: "));
    }

    #[test]
    fn a_refusal_after_input_went_out_says_it_may_have_arrived() {
        let refused = Refusal { message: "The window takes no input right now.".into(), delivered: true };
        let mut share = Share::new(FakeDesk { refusal: Some(refused), ..Default::default() });
        let reply = ask(&mut share, json!({"cmd": "type", "text": "abc"}));
        assert_eq!(refusal(&reply), "The window takes no input right now.");
        assert_eq!(reply.delivered, Some(Delivered::Maybe));
    }

    #[test]
    fn a_refusal_before_any_input_says_nothing_about_delivery() {
        let mut share = Share::new(FakeDesk { refusal: Some(Refusal::new("The point lies outside the share.")), ..Default::default() });
        let reply = ask(&mut share, json!({"cmd": "click", "x": 1, "y": 1}));
        assert_eq!(serde_json::to_value(&reply).unwrap(), json!({"ok": false, "error": "The point lies outside the share."}));
    }

    #[test]
    fn a_click_tells_where_it_went_on_the_last_look_once() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 20, 0, 20, 6)], ..Default::default() });
        ask(&mut share, json!({"cmd": "look"}));
        ask(&mut share, json!({"cmd": "click", "x": 10, "y": 15}));
        assert_eq!(share.take_click(), Some((0.25, 0.5)));
        assert_eq!(share.take_click(), None);
        ask(&mut share, json!({"cmd": "click", "ref": "e1", "right": true}));
        assert_eq!(share.take_click(), Some((0.75, 0.1)));
    }

    #[test]
    fn no_click_is_told_without_a_look_or_after_a_refusal() {
        let mut share = Share::new(FakeDesk::default());
        ask(&mut share, json!({"cmd": "click", "x": 10, "y": 15}));
        assert_eq!(share.take_click(), None);
        ask(&mut share, json!({"cmd": "look"}));
        ask(&mut share, json!({"cmd": "click", "ref": "e9"}));
        ask(&mut share, json!({"cmd": "scroll", "x": 10, "y": 15, "amount": 1}));
        assert_eq!(share.take_click(), None);
        share.desk.refusal = Some(Refusal::new("The point lies outside the share."));
        ask(&mut share, json!({"cmd": "click", "x": 10, "y": 15}));
        assert_eq!(share.take_click(), None);
    }

    #[test]
    fn a_new_share_forgets_the_refs_of_the_last_one() {
        let desk = FakeDesk { elements: vec![button("e1", 0, 0, 10, 10)], ..Default::default() };
        let mut share = Share::new(desk);
        ask(&mut share, json!({"cmd": "look"}));
        let mut share = Share::new(share.desk);
        let reply = ask(&mut share, json!({"cmd": "click", "ref": "e1"}));
        assert_eq!(refusal(&reply), "There is no element e1 from the last look. Take a new look.");
    }

    #[test]
    fn every_line_gets_one_reply_line() {
        let mut output = Vec::new();
        let input = "{\"cmd\":\"look\"}\r\n{\"cmd\":\"key\",\"keys\":\"enter\"}\n";
        let mut lines = Vec::new();
        serve(input.as_bytes(), &mut output, |line| {
            lines.push(line.to_owned());
            Reply { ok: true, ..Default::default() }
        })
        .unwrap();
        assert_eq!(lines, ["{\"cmd\":\"look\"}", "{\"cmd\":\"key\",\"keys\":\"enter\"}"]);
        let output = String::from_utf8(output).unwrap();
        let replies: Vec<Reply> = output.lines().map(|line| decode(line).unwrap()).collect();
        assert_eq!(replies.len(), 2);
        assert!(replies.iter().all(|reply| reply.ok));
    }

    #[test]
    fn a_line_with_broken_utf8_is_still_answered() {
        let mut output = Vec::new();
        serve(&b"{\"cmd\":\"type\",\"text\":\"\xff\"}\n"[..], &mut output, |line| {
            assert!(line.contains('\u{fffd}'));
            Reply { ok: true, ..Default::default() }
        })
        .unwrap();
        assert_eq!(output, b"{\"ok\":true}\n");
    }

    #[test]
    fn a_web_page_cannot_send_commands_in_an_http_request() {
        let mut share = Share::new(FakeDesk::default());
        let input = "POST / HTTP/1.1\r\nHost: 127.0.0.1:47613\r\nContent-Type: text/plain\r\n\r\n{\"cmd\":\"type\",\"text\":\"hello\"}\n";
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, |line| answer(line, Some(&mut share), &mut no_notes)).unwrap();
        assert_eq!(share.desk.done, []);
        assert_eq!(String::from_utf8(output).unwrap().lines().count(), 1);
    }

    #[test]
    fn the_loop_drives_a_share_end_to_end() {
        let mut share = Share::new(FakeDesk { elements: vec![button("e1", 0, 0, 20, 20)], ..Default::default() });
        let input = "{\"cmd\":\"look\"}\n{\"cmd\":\"click\",\"ref\":\"e1\"}\n";
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, |line| answer(line, Some(&mut share), &mut no_notes)).unwrap();
        assert_eq!(share.desk.done, [Action::Click { x: 10.0, y: 10.0, right: false, double: false, foreground: false }]);
        assert!(String::from_utf8(output).unwrap().ends_with("{\"ok\":true,\"message\":\"Done.\"}\n"));
    }

    #[test]
    fn a_start_reaches_a_desk_that_starts_programs() {
        let mut share = Share::new(FakeDesk::default());
        let reply = ask(&mut share, json!({"cmd": "start", "program": "notepad.exe", "args": ["a.txt"]}));
        assert_eq!(reply.message.as_deref(), Some("Started."));
        let reply = ask(&mut share, json!({"cmd": "start", "url": "https://example.org"}));
        assert!(reply.ok);
        assert_eq!(
            share.desk.started,
            [Launch::Program { program: "notepad.exe".into(), args: vec!["a.txt".into()] }, Launch::Page { url: "https://example.org".into() }]
        );
    }

    #[test]
    fn a_start_on_a_share_of_the_persons_screen_is_refused() {
        let mut share = Share::new(Screen);
        let reply = answer(r#"{"cmd":"start","program":"notepad.exe"}"#, Some(&mut share), &mut no_notes);
        assert_eq!(refusal(&reply), "Programs start only on the own desk, and this share lies on the person's screen.");
        assert_eq!(reply.delivered, None);
    }

    #[test]
    fn a_start_while_nothing_is_shared_asks_for_the_own_desk() {
        let reply = answer::<FakeDesk>(r#"{"cmd":"start","url":"about:blank"}"#, None, &mut no_notes);
        assert_eq!(refusal(&reply), "Programs start only on the own desk, and it is not open. Ask the person to open it in KnightSight under In the background.");
    }

    #[test]
    fn a_start_names_what_it_lacks() {
        let mut share = Share::new(FakeDesk::default());
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "start"}))), "Start needs a program or a url.");
        assert_eq!(refusal(&ask(&mut share, json!({"cmd": "start", "program": 5}))), "Start needs a program or a url.");
        let both = json!({"cmd": "start", "program": "firefox.exe", "url": "https://example.org"});
        assert_eq!(refusal(&ask(&mut share, both)), "Start takes a program or a url, not both.");
        assert!(share.desk.started.is_empty());
    }

    #[test]
    fn requests_go_to_the_open_own_desk_while_nothing_on_the_screen_is_shared() {
        let look = r#"{"cmd":"look"}"#;
        assert!(for_own_desk(look, false, true));
        assert!(for_own_desk(r#"{"cmd":"start","program":"notepad.exe"}"#, false, true));
        assert!(!for_own_desk(look, true, true));
        assert!(!for_own_desk(look, false, false));
    }

    #[test]
    fn notes_stay_with_the_panel_while_the_own_desk_is_open() {
        assert!(!for_own_desk(r#"{"cmd":"notes","unread":true}"#, false, true));
        assert!(!for_own_desk(r#"{ "cmd" : "notes" }"#, false, true));
    }
}
