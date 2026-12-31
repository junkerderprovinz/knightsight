//! Runs the server over an in-memory MCP connection against a stand-in for the panel on a pipe
//! or port of its own, so the tests run side by side.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use knightsight_protocol::{Launch, Notes, Point, Request, Target, decode};
use rmcp::{ServerHandler, ServiceExt};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf};

use crate::link::{Endpoint, Link, Picker, panel_listed};
use crate::tools::KnightSight;

type Answer = Arc<dyn Fn(&Request, usize) -> Value + Send + Sync>;

const PNG: &str = "iVBORw0KGgo=";

fn round() -> Value {
    json!({
        "ok": true, "round": 2, "sent": "2026-11-15T13:03:12Z", "title": "notes.txt - Notepad", "width": 1180, "height": 720, "image": PNG,
        "notes": [
            {"number": 3, "text": "The button is cut off.", "author": "Junker", "marks": [{"label": "3", "x": 120, "y": 80, "width": 160, "height": 40, "image": PNG}]},
            {
                "number": 4, "text": "Why two scrollbars?", "author": "Junker",
                "marks": [{"label": "4a", "x": 400, "y": 300, "pin": true, "image": PNG}, {"label": "4b", "x": 10, "y": 20, "width": 30, "height": 40, "image": PNG}],
            },
            {
                "number": 5, "text": "Call it Open.", "author": "",
                "marks": [{
                    "label": "5", "x": 50, "y": 30, "width": 40, "height": 24, "image": PNG,
                    "element": {"type": "menu item", "name": "Edit", "path": "window \"notes.txt - Notepad\" > menu bar \"Application\" > menu item \"Edit\""},
                }],
            },
            {
                "number": 6, "text": "Round this off.", "author": "Junker",
                "marks": [{
                    "label": "6", "x": 144, "y": 69, "width": 72, "height": 57, "drawing": true, "image": PNG,
                    "strokes": [{"width": 6, "points": [[150, 75], [180, 100], [210, 120]]}, {"width": 12.5, "points": [[180, 90], [195, 105]]}],
                }],
            },
        ],
    })
}

fn shot() -> Value {
    json!({
        "ok": true, "title": "Quest Log", "width": 600, "height": 400, "image": PNG,
        "elements": [
            {"ref": "e1", "role": "edit", "name": "New quest", "x": 20, "y": 40, "width": 400, "height": 30},
            {"ref": "e2", "role": "button", "name": "Add", "x": 430, "y": 40, "width": 60, "height": 30},
        ],
    })
}

fn with(base: Value, fields: Value) -> Value {
    let mut merged = base;
    merged.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    merged
}

const FETCH: Request = Request::Notes(Notes::Fetch { unread: true, confirm: true });

#[cfg(windows)]
fn unused_endpoint() -> Endpoint {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!(r"\\.\pipe\knightsight-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

#[cfg(not(windows))]
fn unused_endpoint() -> Endpoint {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

struct Panel {
    endpoint: Endpoint,
    seen: Arc<Mutex<Vec<Request>>>,
}

impl Panel {
    fn seen(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }

    // The endpoint is a pipe name on Windows and a port number elsewhere.
    #[cfg_attr(not(windows), allow(clippy::clone_on_copy))]
    fn link(&self) -> Link {
        Link::new(self.endpoint.clone(), Picker::Fixed(None))
    }
}

/// Answers each request line with what `answer` returns for it, and keeps the requests.
async fn panel(answer: impl Fn(&Request, usize) -> Value + Send + Sync + 'static) -> Panel {
    let answer: Answer = Arc::new(answer);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let endpoint = listen(answer, seen.clone()).await;
    Panel { endpoint, seen }
}

#[cfg(windows)]
async fn listen(answer: Answer, seen: Arc<Mutex<Vec<Request>>>) -> Endpoint {
    use tokio::net::windows::named_pipe::ServerOptions;
    let pipe = unused_endpoint();
    let mut waiting = ServerOptions::new().first_pipe_instance(true).create(&pipe).unwrap();
    let name = pipe.clone();
    tokio::spawn(async move {
        loop {
            waiting.connect().await.unwrap();
            let connected = std::mem::replace(&mut waiting, ServerOptions::new().create(&name).unwrap());
            tokio::spawn(answer_lines(connected, answer.clone(), seen.clone()));
        }
    });
    pipe
}

#[cfg(not(windows))]
async fn listen(answer: Answer, seen: Arc<Mutex<Vec<Request>>>) -> Endpoint {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (connected, _) = listener.accept().await.unwrap();
            tokio::spawn(answer_lines(connected, answer.clone(), seen.clone()));
        }
    });
    port
}

async fn answer_lines<S: AsyncRead + AsyncWrite>(stream: S, answer: Answer, seen: Arc<Mutex<Vec<Request>>>) {
    let (read, mut write) = tokio::io::split(stream);
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let request: Request = decode(&line).unwrap();
        let count = {
            let mut seen = seen.lock().unwrap();
            seen.push(request.clone());
            seen.len()
        };
        let reply = answer(&request, count);
        if write.write_all(format!("{reply}\n").as_bytes()).await.is_err() {
            return;
        }
    }
}

struct Client {
    write: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    id: u64,
    notices: Vec<Value>,
}

impl Client {
    async fn start(link: Link) -> Client {
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        tokio::spawn(async move {
            if let Ok(server) = KnightSight::new(link).serve(theirs).await {
                let _ = server.waiting().await;
            }
        });
        let (read, write) = tokio::io::split(ours);
        let mut client = Client { write, lines: BufReader::new(read).lines(), id: 0, notices: Vec::new() };
        client
            .call("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}))
            .await;
        client.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
        client
    }

    async fn send(&mut self, message: Value) {
        self.write.write_all(format!("{message}\n").as_bytes()).await.unwrap();
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params})).await;
        loop {
            let line = self.lines.next_line().await.unwrap().expect("the server answers");
            let message: Value = serde_json::from_str(&line).unwrap();
            match message.get("id") {
                Some(id) if id == self.id => return message["result"].clone(),
                Some(_) => {}
                None => self.notices.push(message),
            }
        }
    }

    async fn tool(&mut self, name: &str, arguments: Value) -> Value {
        self.call("tools/call", json!({"name": name, "arguments": arguments})).await
    }

    async fn tools(&mut self) -> Vec<Value> {
        self.call("tools/list", json!({})).await["tools"].as_array().unwrap().clone()
    }
}

async fn session(answer: impl Fn(&Request, usize) -> Value + Send + Sync + 'static) -> (Panel, Client) {
    let panel = panel(answer).await;
    let client = Client::start(panel.link()).await;
    (panel, client)
}

fn texts(result: &Value) -> Vec<String> {
    parts(result, "text").map(|part| part["text"].as_str().unwrap().to_owned()).collect()
}

fn parts<'a>(result: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    result["content"].as_array().unwrap().iter().filter(move |part| part["type"] == kind)
}

fn first_text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

/// Whether the text holds these lines one after the other, each a whole line.
fn holds_lines(text: &str, block: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let wanted: Vec<&str> = block.lines().collect();
    lines.windows(wanted.len()).any(|window| window == wanted.as_slice())
}

/// Stands in for a panel that keeps rounds until they are confirmed, oldest first.
fn keeper(rounds: Vec<Value>) -> impl Fn(&Request, usize) -> Value {
    let last = rounds.last().unwrap()["round"].clone();
    let waiting = Mutex::new(rounds);
    move |request, _| {
        let mut waiting = waiting.lock().unwrap();
        if let Request::Notes(Notes::Confirm { read }) = request {
            waiting.retain(|round| round["round"].as_u64().unwrap() > *read);
            return json!({"ok": true});
        }
        waiting.first().cloned().unwrap_or_else(|| json!({"ok": true, "round": last}))
    }
}

#[tokio::test]
async fn lists_the_pinboard_among_the_tools_with_a_wait_in_seconds() {
    let (_panel, mut c) = session(|_, _| json!({"ok": true})).await;
    let tools = c.tools().await;
    let pinboard = tools.iter().find(|tool| tool["name"] == "pinboard").expect("pinboard is listed");
    assert_eq!(pinboard["inputSchema"]["properties"]["wait"]["type"], "number");
}

#[tokio::test]
async fn says_how_notes_get_sent_while_none_have_been() {
    let (panel, mut c) = session(|_, _| json!({"ok": true, "round": 0})).await;
    let result = c.tool("pinboard", json!({})).await;
    assert_eq!(result.get("isError"), None);
    assert!(first_text(&result).contains("No notes have been sent yet"));
    assert!(first_text(&result).contains("Ctrl+Shift+A"));
    assert_eq!(panel.seen(), [Request::Notes(Notes::Fetch { unread: false, confirm: true })]);
}

#[tokio::test]
async fn returns_each_note_with_the_places_of_its_marks_the_marked_picture_and_a_crop_per_mark() {
    let (_panel, mut c) = session(|_, _| round()).await;
    let result = c.tool("pinboard", json!({})).await;
    let content = result["content"].as_array().unwrap();
    assert_eq!(content.len(), 12);
    let summary = content[0]["text"].as_str().unwrap();
    assert!(summary.starts_with("Round 2, sent 2026-11-15T13:03:12Z on \"notes.txt - Notepad\""));
    assert!(summary.contains("1180 x 720"));
    assert!(holds_lines(summary, "3. From Junker: The button is cut off.\n   3: 120, 80, 160 x 40"));
    assert!(holds_lines(summary, "4. From Junker: Why two scrollbars?\n   4a: a pin at 400, 300\n   4b: 10, 20, 30 x 40"));
    assert_eq!(content[1], json!({"type": "image", "data": PNG, "mimeType": "image/png"}));
    let spots: Vec<&str> = content[2..].iter().filter(|part| part["type"] == "text").map(|part| part["text"].as_str().unwrap()).collect();
    assert_eq!(spots, ["Spot 3:", "Spot 4a:", "Spot 4b:", "Spot 5:", "Spot 6:"]);
    assert_eq!(content[2..].iter().filter(|part| part["type"] == "image").count(), 5);
}

#[tokio::test]
async fn names_the_element_a_mark_sits_on_and_the_way_to_it() {
    let (_panel, mut c) = session(|_, _| round()).await;
    let result = c.tool("pinboard", json!({})).await;
    assert!(holds_lines(
        first_text(&result),
        "5. Call it Open.\n   5: 50, 30, 40 x 24, on window \"notes.txt - Notepad\" > menu bar \"Application\" > menu item \"Edit\""
    ));
}

#[tokio::test]
async fn gives_a_drawing_with_its_box_and_every_stroke_with_its_width() {
    let (_panel, mut c) = session(|_, _| round()).await;
    let result = c.tool("pinboard", json!({})).await;
    assert!(holds_lines(
        first_text(&result),
        "6. From Junker: Round this off.\n   6: a drawing at 144, 69, 72 x 57, 2 strokes\n      stroke 1, 6 px: 150,75 180,100 210,120\n      stroke 2, 12.5 px: 180,90 195,105"
    ));
}

#[tokio::test]
async fn shows_every_picture_the_notes_were_pinned_on_and_which_note_sits_on_which() {
    let mut screens = with(
        round(),
        json!({"pictures": [{"image": PNG, "width": 1180, "height": 720, "notes": [3, 4]}, {"image": PNG, "width": 1180, "height": 700, "notes": [5, 6]}]}),
    );
    for (i, note) in screens["notes"].as_array_mut().unwrap().iter_mut().enumerate() {
        note["picture"] = json!(if i < 2 { 1 } else { 2 });
    }
    let (_panel, mut c) = session(move |_, _| screens.clone()).await;
    let result = c.tool("pinboard", json!({})).await;
    let texts = texts(&result);
    assert!(texts[0].contains("pinned on 2 pictures"));
    assert!(holds_lines(&texts[0], "3. From Junker: The button is cut off. (picture 1)"));
    assert!(holds_lines(&texts[0], "5. Call it Open. (picture 2)"));
    assert!(texts.contains(&"Picture 1, 1180 x 720, notes 3, 4:".to_owned()), "{}", texts.join("\n"));
    assert!(texts.contains(&"Picture 2, 1180 x 700, notes 5, 6:".to_owned()), "{}", texts.join("\n"));
    assert_eq!(parts(&result, "image").count(), 7);
}

#[tokio::test]
async fn leaves_out_the_kind_an_older_knightsight_still_sends() {
    let mut note = round()["notes"][0].clone();
    note["kind"] = json!("bug");
    let older = with(round(), json!({"notes": [note]}));
    let (_panel, mut c) = session(move |_, _| older.clone()).await;
    let result = c.tool("pinboard", json!({})).await;
    assert!(holds_lines(first_text(&result), "3. From Junker: The button is cut off."));
    assert!(!first_text(&result).contains("Bug"));
}

#[tokio::test]
async fn reads_a_round_that_leaves_out_its_time_title_and_crops() {
    let mut bare = round();
    for field in ["sent", "title"] {
        bare.as_object_mut().unwrap().remove(field);
    }
    for note in bare["notes"].as_array_mut().unwrap() {
        for mark in note["marks"].as_array_mut().unwrap() {
            mark.as_object_mut().unwrap().remove("image");
        }
    }
    let (_panel, mut c) = session(move |_, _| bare.clone()).await;
    let result = c.tool("pinboard", json!({})).await;
    assert_eq!(result.get("isError"), None);
    assert!(first_text(&result).starts_with("Round 2. The picture is 1180 x 720."), "{}", first_text(&result));
    assert_eq!(parts(&result, "image").count(), 1);
    assert!(!texts(&result).iter().any(|text| text.starts_with("Spot ")));
}

#[tokio::test]
async fn puts_an_approval_at_the_top_also_without_notes() {
    let approved = json!({"ok": true, "round": 3, "sent": "2026-11-18T09:00:00Z", "title": "Preview", "width": 800, "height": 600, "image": PNG, "approved": true, "notes": []});
    let (_panel, mut c) = session(move |_, _| approved.clone()).await;
    let result = c.tool("pinboard", json!({})).await;
    assert!(first_text(&result).starts_with("Approved: everything fits. The person looked at the preview and signed it off.\nRound 3"));
    assert_eq!(result["content"].as_array().unwrap().len(), 2);

    let (_panel, mut c) = session(|_, _| with(round(), json!({"approved": true}))).await;
    let result = c.tool("pinboard", json!({})).await;
    assert!(first_text(&result).starts_with("Approved: everything fits. The person looked at the preview and signed it off, with the notes below."));
    assert!(first_text(&result).lines().any(|line| line.starts_with("3. From Junker")));
}

#[tokio::test]
async fn waits_for_a_round_not_read_yet() {
    let answer = |request: &Request, n| {
        if n < 3 || matches!(request, Request::Notes(Notes::Confirm { .. })) { json!({"ok": true, "round": 1}) } else { round() }
    };
    let (panel, mut c) = session(answer).await;
    let result = c.call("tools/call", json!({"name": "pinboard", "arguments": {"wait": 30}, "_meta": {"progressToken": "p"}})).await;
    assert!(first_text(&result).starts_with("Round 2"));
    assert_eq!(panel.seen()[..3], [FETCH, FETCH, FETCH]);
    assert!(c.notices.iter().any(|n| n["method"] == "notifications/progress" && n["params"]["progressToken"] == "p"));
}

#[tokio::test]
async fn confirms_a_round_once_it_has_it_so_the_panel_lets_it_go() {
    let (panel, mut c) = session(keeper(vec![round()])).await;
    c.tool("pinboard", json!({"wait": 30})).await;
    assert_eq!(panel.seen(), [FETCH, Request::Notes(Notes::Confirm { read: 2 }), FETCH]);
}

#[tokio::test]
async fn brings_every_round_that_waited_the_oldest_first() {
    let later = with(round(), json!({"round": 3, "sent": "2026-11-15T13:09:40Z", "notes": [round()["notes"][0]]}));
    let (_panel, mut c) = session(keeper(vec![round(), later])).await;
    let result = c.tool("pinboard", json!({})).await;
    let heads: Vec<String> =
        texts(&result).iter().filter(|text| text.starts_with("Round")).map(|text| text.split(',').next().unwrap().to_owned()).collect();
    assert_eq!(heads, ["Round 2", "Round 3"]);
}

#[tokio::test]
async fn gives_up_waiting_after_the_time_it_was_given() {
    let (_panel, mut c) = session(|_, _| json!({"ok": true, "round": 1})).await;
    let started = Instant::now();
    let result = c.tool("pinboard", json!({"wait": 1})).await;
    assert!(started.elapsed() < Duration::from_secs(4));
    assert_eq!(result.get("isError"), None);
    assert!(first_text(&result).contains("No new notes within 1 second."));
}

#[tokio::test]
async fn passes_a_refusal_from_the_panel_on_as_an_error() {
    let (_panel, mut c) = session(|_, _| json!({"ok": false, "error": "Something broke."})).await;
    let result = c.tool("pinboard", json!({"wait": 30})).await;
    assert_eq!(result["isError"], true);
    assert_eq!(first_text(&result), "Something broke.");
}

#[tokio::test]
async fn tells_that_notes_wait_for_knightsight_to_run_again() {
    let mut c = Client::start(Link::new(unused_endpoint(), Picker::Fixed(None))).await;
    let result = c.tool("pinboard", json!({"wait": 30})).await;
    assert_eq!(result["isError"], true);
    assert!(first_text(&result).contains("KnightSight is not running"));
    assert!(first_text(&result).contains("kept"));
}

#[tokio::test]
async fn lists_the_controls_of_a_look_with_their_refs() {
    let (_panel, mut c) = session(|_, _| shot()).await;
    let result = c.tool("look", json!({})).await;
    assert!(holds_lines(first_text(&result), "Controls:"));
    assert!(holds_lines(first_text(&result), "e2 button \"Add\" at 430, 40, 60 x 30"));
    assert_eq!(result["content"][1]["type"], "image");
}

#[tokio::test]
async fn offers_a_click_that_comes_from_the_foreground_also_as_a_step() {
    let (_panel, mut c) = session(|_, _| json!({"ok": true})).await;
    let tools = c.tools().await;
    let named = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap().clone();
    assert_eq!(named("click")["inputSchema"]["properties"]["foreground"]["type"], "boolean");
    assert_eq!(named("steps")["inputSchema"]["properties"]["steps"]["items"]["properties"]["foreground"]["type"], "boolean");
}

#[tokio::test]
async fn clicks_an_element_by_its_ref() {
    let (panel, mut c) = session(|_, _| json!({"ok": true, "message": "Clicked."})).await;
    let result = c.tool("click", json!({"ref": "e2"})).await;
    assert_eq!(first_text(&result), "Clicked.");
    assert_eq!(panel.seen(), [Request::Click(Point { at: Target::Element("e2".into()), right: false, double: false, foreground: false })]);
}

#[tokio::test]
async fn says_whether_a_refused_action_may_have_reached_the_window() {
    let (_panel, mut c) = session(|_, _| json!({"ok": false, "error": "The point lies outside the share."})).await;
    let result = c.tool("click", json!({"x": 900, "y": 10})).await;
    assert_eq!(result["isError"], true);
    assert!(first_text(&result).contains("safe to try again"));

    let (_panel, mut c) = session(|_, _| json!({"ok": false, "error": "The window stopped answering.", "delivered": "maybe"})).await;
    let result = c.tool("type", json!({"text": "hi"})).await;
    assert!(first_text(&result).contains("may have arrived. Look before trying again."));
}

#[tokio::test]
async fn refuses_a_click_without_a_place_before_it_reaches_the_panel() {
    let (panel, mut c) = session(|_, _| json!({"ok": true, "message": "Clicked."})).await;
    let result = c.tool("click", json!({"x": 10})).await;
    assert_eq!(result["isError"], true);
    assert_eq!(first_text(&result), "Click needs x and y or a ref from look. Nothing reached the window, so it is safe to try again.");
    assert!(panel.seen().is_empty());
}

#[tokio::test]
async fn refuses_a_badly_typed_argument_in_the_panels_words() {
    let (panel, mut c) = session(|_, _| json!({"ok": true, "message": "Done."})).await;
    let result = c.tool("scroll", json!({"x": 1, "y": 2, "amount": "lots"})).await;
    assert!(first_text(&result).starts_with("Unreadable request: "), "{}", first_text(&result));
    let result = c.tool("click", json!({"x": 1, "y": 2, "double": "yes"})).await;
    assert!(first_text(&result).starts_with("Unreadable request: "), "{}", first_text(&result));
    let result = c.tool("scroll", json!({"x": 1, "y": 2})).await;
    assert!(first_text(&result).starts_with("Missing amount."));
    let result = c.tool("type", json!({"text": 5})).await;
    assert!(first_text(&result).starts_with("Missing text."));
    assert!(panel.seen().is_empty());
}

#[tokio::test]
async fn runs_steps_in_order_and_stops_at_the_first_refusal() {
    let answer = |request: &Request, _| match request {
        Request::Key { .. } => json!({"ok": false, "error": "The Windows key is refused."}),
        _ => json!({"ok": true, "message": "Done."}),
    };
    let (panel, mut c) = session(answer).await;
    let steps = json!({"steps": [
        {"action": "type", "text": "hi"},
        {"action": "key", "keys": "win"},
        {"action": "click", "x": 1, "y": 2},
    ]});
    let result = c.tool("steps", steps).await;
    assert_eq!(result["isError"], true);
    assert_eq!(first_text(&result), "Done.\nStep 2 (key): The Windows key is refused. Nothing reached the window, so it is safe to try again.");
    assert_eq!(panel.seen(), [Request::Type { text: "hi".into() }, Request::Key { keys: "win".into() }]);
}

#[tokio::test]
async fn waits_until_a_control_with_the_text_shows_up() {
    let answer = |_: &Request, n| if n < 3 { with(shot(), json!({"elements": []})) } else { shot() };
    let (panel, mut c) = session(answer).await;
    let result = c.tool("wait", json!({"text": "add"})).await;
    assert!(first_text(&result).starts_with("Found e2 button \"Add\""));
    assert_eq!(panel.seen(), [Request::Look, Request::Look, Request::Look]);
}

#[tokio::test]
async fn gives_up_waiting_for_a_control_after_the_seconds_it_was_given() {
    let (_panel, mut c) = session(|_, _| with(shot(), json!({"elements": []}))).await;
    let started = Instant::now();
    let result = c.tool("wait", json!({"text": "Delete", "seconds": 1})).await;
    assert!(started.elapsed() < Duration::from_secs(4));
    assert_eq!(result["isError"], true);
    assert!(first_text(&result).contains("within 1 second."));
}

#[test]
fn finds_the_panel_in_tasklist_under_either_name_it_ships_with() {
    let row = |image: &str| format!("{image:<26}  4242 Console                    1     81.112 K\r\n");
    assert!(panel_listed(&row("KnightSight.exe")));
    assert!(panel_listed(&row("KnightSight-arm64.exe")));
    assert!(!panel_listed(&row("knightsight-mcp.exe")));
    assert!(!panel_listed("INFO: No tasks are running which match the specified criteria.\r\n"));
}

#[tokio::test]
async fn names_every_tool_describes_every_argument_and_marks_the_tools_that_only_read() {
    let (_panel, mut c) = session(|_, _| json!({"ok": true})).await;
    let tools = c.tools().await;
    for tool in &tools {
        assert!(tool["title"].is_string(), "{} has no title", tool["name"]);
        let fields = &tool["inputSchema"]["properties"];
        let nested = fields["steps"]["items"]["properties"].as_object();
        for (field, schema) in fields.as_object().unwrap().iter().chain(nested.into_iter().flatten()) {
            assert!(schema["description"].is_string(), "{}.{field} has no description", tool["name"]);
        }
    }
    let reading: Vec<&Value> = tools.iter().filter(|tool| tool["annotations"]["readOnlyHint"] == true).map(|tool| &tool["name"]).collect();
    assert_eq!(reading, ["look", "wait"]);
}

#[tokio::test]
async fn tells_the_agent_on_connecting_where_to_begin() {
    let server = KnightSight::new(Link::new(unused_endpoint(), Picker::Fixed(None)));
    let info = serde_json::to_value(server.get_info()).unwrap();
    assert!(info["instructions"].as_str().unwrap().starts_with("Call look first."));
}

#[tokio::test]
async fn offers_a_start_with_a_program_and_its_args_or_a_url() {
    let (_panel, mut c) = session(|_, _| json!({"ok": true})).await;
    let tools = c.tools().await;
    let start = tools.iter().find(|tool| tool["name"] == "start").expect("start is listed");
    let fields = &start["inputSchema"]["properties"];
    assert_eq!(fields["program"]["type"], "string");
    assert_eq!(fields["args"]["items"]["type"], "string");
    assert_eq!(fields["url"]["type"], "string");
    assert_eq!(fields["look"]["type"], "boolean");
}

#[tokio::test]
async fn starts_a_program_and_looks_once_it_had_time_to_show() {
    let answer = |request: &Request, _| match request {
        Request::Look => shot(),
        _ => json!({"ok": true, "message": "Started notepad.exe."}),
    };
    let (panel, mut c) = session(answer).await;
    let result = c.tool("start", json!({"program": "notepad.exe", "args": ["a.txt"], "look": true, "wait": 0})).await;
    assert_eq!(result.get("isError"), None);
    assert!(first_text(&result).starts_with("Started notepad.exe."));
    assert_eq!(result["content"][1]["type"], "image");
    let program = Launch::Program { program: "notepad.exe".into(), args: vec!["a.txt".into()] };
    assert_eq!(panel.seen(), [Request::Start(program), Request::Look]);
}

#[tokio::test]
async fn opens_a_page_on_the_own_desk() {
    let (panel, mut c) = session(|_, _| json!({"ok": true, "message": "Opened."})).await;
    let result = c.tool("start", json!({"url": "https://example.org"})).await;
    assert_eq!(first_text(&result), "Opened.");
    assert_eq!(panel.seen(), [Request::Start(Launch::Page { url: "https://example.org".into() })]);
}

#[tokio::test]
async fn refuses_a_start_without_a_program_or_a_url_before_it_reaches_the_panel() {
    let (panel, mut c) = session(|_, _| json!({"ok": true})).await;
    let result = c.tool("start", json!({"args": ["a.txt"]})).await;
    assert_eq!(result["isError"], true);
    assert_eq!(first_text(&result), "Start needs a program or a url. Nothing reached the window, so it is safe to try again.");
    let result = c.tool("start", json!({"program": "firefox.exe", "url": "https://example.org"})).await;
    assert!(first_text(&result).starts_with("Start takes a program or a url, not both."));
    assert!(panel.seen().is_empty());
}
