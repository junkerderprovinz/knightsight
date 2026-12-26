//! The tools the agent sees. The server keeps no state about the share: every call goes to
//! the panel, which refuses anything outside the share and everything while nothing is shared.

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use knightsight_protocol::{Delivered, Element, Reply, Request, Target};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject, ListToolsResult,
    PaginatedRequestParams, ProgressNotificationParam, ProgressToken, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, Peer, RoleServer, ServerHandler};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::time::sleep;

use crate::link::Link;
use crate::pinboard;

const ACTIONS: [&str; 4] = ["click", "scroll", "type", "key"];

pub struct KnightSight {
    link: Arc<Link>,
}

impl KnightSight {
    pub fn new(link: Link) -> Self {
        KnightSight { link: Arc::new(link) }
    }

    async fn call(&self, name: &str, mut args: JsonObject, progress: Option<Progress>) -> io::Result<CallToolResult> {
        match name {
            "steps" => return self.steps(&args).await,
            "pinboard" => return pinboard::notes(&self.link, &args, progress.as_ref()).await,
            "wait" => return self.wait_for(&args, progress.as_ref()).await,
            _ => {}
        }
        let look = args.remove("look");
        let wait = args.remove("wait");
        let reply = self.act(name, args).await?;
        if !reply.ok {
            return Ok(error(vec![refusal(&reply)]));
        }
        if name == "look" {
            return Ok(picture(&reply, None));
        }
        let lines = vec![reply.message.unwrap_or_default()];
        if look.as_ref().is_some_and(truthy) { self.look_after(wait.as_ref(), lines).await } else { Ok(text(lines)) }
    }

    /// The panel refuses a request it cannot carry out, and so does this server for one the
    /// line protocol cannot express, in the panel's words.
    async fn act(&self, cmd: &str, mut fields: JsonObject) -> io::Result<Reply> {
        fields.insert("cmd".into(), cmd.into());
        let wire = Value::Object(fields);
        match Request::deserialize(&wire) {
            Ok(request) => self.link.relay(&request).await,
            Err(err) => Ok(Reply { error: Some(incomplete(cmd, &wire, &err)), ..Reply::default() }),
        }
    }

    async fn look_after(&self, wait: Option<&Value>, lines: Vec<String>) -> io::Result<CallToolResult> {
        let wait = match wait {
            None | Some(Value::Null) => 300.0,
            Some(wait) => number(wait),
        };
        pause(wait.min(10_000.0)).await;
        let shot = self.link.relay(&Request::Look).await?;
        Ok(if shot.ok { picture(&shot, Some(lines.join(" "))) } else { error([lines, vec![refusal(&shot)]].concat()) })
    }

    async fn steps(&self, args: &JsonObject) -> io::Result<CallToolResult> {
        let mut done = Vec::new();
        let none = Vec::new();
        for (i, step) in args.get("steps").and_then(Value::as_array).unwrap_or(&none).iter().enumerate() {
            let mut fields = step.as_object().cloned().unwrap_or_default();
            let action = shown(fields.remove("action").as_ref());
            let wait = fields.remove("wait");
            if !ACTIONS.contains(&action.as_str()) {
                done.push(format!("Step {}: unknown action {action}.", i + 1));
                return Ok(error(done));
            }
            let reply = self.act(&action, fields).await?;
            if !reply.ok {
                done.push(format!("Step {} ({action}): {}", i + 1, refusal(&reply)));
                return Ok(error(done));
            }
            done.push(reply.message.unwrap_or_default());
            if let Some(wait) = wait.filter(truthy) {
                pause(number(&wait).min(10_000.0)).await;
            }
        }
        if args.get("look").is_some_and(truthy) { self.look_after(args.get("wait"), done).await } else { Ok(text(done)) }
    }

    async fn wait_for(&self, args: &JsonObject, progress: Option<&Progress>) -> io::Result<CallToolResult> {
        let asked = match args.get("text") {
            None | Some(Value::Null) => String::new(),
            text => shown(text),
        };
        let wanted = asked.to_lowercase();
        if wanted.is_empty() {
            return Ok(error(vec!["wait needs a text to look for.".into()]));
        }
        let seconds = number_or(args.get("seconds"), 10.0).clamp(1.0, 120.0);
        let started = Instant::now();
        loop {
            let shot = self.link.relay(&Request::Look).await?;
            if !shot.ok {
                return Ok(error(vec![refusal(&shot)]));
            }
            if let Some(found) = shot.elements.iter().find(|e| e.name.to_lowercase().contains(&wanted)) {
                return Ok(picture(&shot, Some(format!("Found {}.", element(found)))));
            }
            if started.elapsed().as_secs_f64() >= seconds {
                return Ok(error(vec![format!("No control named like \"{asked}\" showed up within {seconds} {}.", unit(seconds))]));
            }
            if let Some(progress) = progress {
                progress.report(started, seconds).await;
            }
            sleep(Duration::from_millis(500)).await;
        }
    }
}

impl ServerHandler for KnightSight {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("knightsight", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(&self, request: CallToolRequestParams, context: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        // Clients that sent a token keep a long wait alive on progress notifications.
        let progress = context.meta.get_progress_token().map(|token| Progress { peer: context.peer.clone(), token });
        match self.call(&request.name, request.arguments.unwrap_or_default(), progress).await {
            Ok(result) => Ok(result.into()),
            Err(err) => Err(McpError::internal_error(err.to_string(), None)),
        }
    }
}

pub struct Progress {
    peer: Peer<RoleServer>,
    token: ProgressToken,
}

impl Progress {
    pub async fn report(&self, started: Instant, total: f64) {
        let done = (started.elapsed().as_millis() as f64 / 100.0).round() / 10.0;
        let mut notice = ProgressNotificationParam::new(self.token.clone(), done);
        notice.total = Some(total);
        let _ = self.peer.notify_progress(notice).await;
    }
}

pub fn text(lines: Vec<String>) -> CallToolResult {
    result(vec![ContentBlock::text(lines.join("\n"))], false)
}

pub fn error(lines: Vec<String>) -> CallToolResult {
    result(vec![ContentBlock::text(lines.join("\n"))], true)
}

pub fn result(content: Vec<ContentBlock>, is_error: bool) -> CallToolResult {
    let mut result = CallToolResult::default();
    result.content = content;
    result.is_error = is_error.then_some(true);
    result
}

pub fn image(data: &str) -> ContentBlock {
    ContentBlock::image(data, "image/png")
}

/// A refusal says whether input may have reached the window, so a failed click is not simply
/// sent again. A panel that does not say so refused before it touched anything.
fn refusal(reply: &Reply) -> String {
    let after = if reply.delivered == Some(Delivered::Maybe) {
        "The input may have arrived. Look before trying again."
    } else {
        "Nothing reached the window, so it is safe to try again."
    };
    format!("{} {after}", reply.error.as_deref().unwrap_or_default())
}

fn incomplete(cmd: &str, wire: &Value, err: &serde_json::Error) -> String {
    let given = |key: &str| wire.get(key).is_some_and(|value| !value.is_null());
    match cmd {
        "click" if Target::deserialize(wire).is_err() => "Click needs x and y or a ref from look.".into(),
        "scroll" if Target::deserialize(wire).is_err() => "Scroll needs x and y or a ref from look.".into(),
        "scroll" if !given("amount") => "Missing amount.".into(),
        "type" => "Missing text.".into(),
        "key" => "Missing keys.".into(),
        "start" if wire.get("program").is_some_and(Value::is_string) && wire.get("url").is_some_and(Value::is_string) => {
            "Start takes a program or a url, not both.".into()
        }
        "start" => "Start needs a program or a url.".into(),
        "click" | "scroll" => format!("Unreadable request: {err}"),
        _ => format!("Unknown command: {cmd}"),
    }
}

fn element(e: &Element) -> String {
    let name = if e.name.is_empty() { String::new() } else { format!(" \"{}\"", e.name) };
    format!("{} {}{name} at {}, {}, {} x {}", e.r#ref, e.role, e.x, e.y, e.width, e.height)
}

fn picture(reply: &Reply, note: Option<String>) -> CallToolResult {
    let size = format!("{}, {} x {}", reply.title.as_deref().unwrap_or_default(), reply.width.unwrap_or_default(), reply.height.unwrap_or_default());
    let mut lines: Vec<String> = [note, Some(size), reply.note.clone()].into_iter().flatten().filter(|line| !line.is_empty()).collect();
    if !reply.elements.is_empty() {
        lines.push("Controls:".into());
        lines.extend(reply.elements.iter().map(element));
    }
    result(vec![ContentBlock::text(lines.join("\n")), image(reply.image.as_deref().unwrap_or_default())], false)
}

pub fn unit(seconds: f64) -> &'static str {
    if seconds == 1.0 { "second" } else { "seconds" }
}

pub async fn pause(millis: f64) {
    sleep(Duration::from_millis(millis.max(0.0) as u64)).await;
}

/// Reads a number argument the way JavaScript's Number() does, so an agent that sends "5"
/// for 5 is understood.
fn number(value: &Value) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}

/// A number argument, or the default when it is missing, zero or not a number.
pub fn number_or(value: Option<&Value>, default: f64) -> f64 {
    match value.map(number) {
        Some(n) if n != 0.0 && !n.is_nan() => n,
        _ => default,
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn shown(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(value) => value.to_string(),
    }
}

fn properties(groups: &[Value]) -> Value {
    let mut all = Map::new();
    for group in groups {
        all.extend(group.as_object().into_iter().flatten().map(|(key, value)| (key.clone(), value.clone())));
    }
    Value::Object(all)
}

fn tool(name: &'static str, description: &'static str, schema: Value) -> Tool {
    let Value::Object(schema) = schema else { unreachable!("a schema is an object") };
    Tool::new(name, description, schema)
}

pub fn tools() -> Vec<Tool> {
    let point = json!({
        "x": {"type": "number", "description": "Horizontal position in the picture from look"},
        "y": {"type": "number", "description": "Vertical position in the picture from look"},
        "ref": {"type": "string", "description": "An element from the last look, such as e12, instead of x and y"},
    });
    let foreground = json!({
        "type": "boolean",
        "description": "Click with the real pointer while the window comes forward for a moment. A browser opens a file picker only for such a click, and type and key then go to the picker.",
    });
    let after = json!({
        "look": {"type": "boolean", "description": "Also return a picture of the share taken after the action"},
        "wait": {"type": "number", "description": "Milliseconds to wait before that picture, default 300"},
    });
    let click = json!({"right": {"type": "boolean"}, "double": {"type": "boolean"}, "foreground": foreground});
    vec![
        tool(
            "look",
            "Takes a picture of the shared window or region and lists the controls the system reports inside it, each with a ref \
             such as e12, its role, name and place. A shared window may lie covered. Coordinates and refs for click and scroll \
             refer to this picture and stay valid until the next look.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "click",
            "Clicks a point or an element from the last look inside the share. Where the system cannot click in the background, \
             the shared window comes forward for a moment and the person gets their pointer and front window back afterwards.",
            json!({"type": "object", "properties": properties(&[point.clone(), click.clone(), after.clone()])}),
        ),
        tool(
            "scroll",
            "Scrolls at a point inside the share. Positive amounts scroll down, one unit is one notch. A browser covered at that \
             point scrolls with the arrow keys where it was last clicked instead.",
            json!({
                "type": "object",
                "properties": properties(&[point.clone(), json!({"amount": {"type": "number"}}), after.clone()]),
                "required": ["amount"],
            }),
        ),
        tool(
            "type",
            "Types text into the shared window. In a shared region it goes to the window last clicked there.",
            json!({"type": "object", "properties": properties(&[json!({"text": {"type": "string"}}), after.clone()]), "required": ["text"]}),
        ),
        tool(
            "key",
            "Presses a key or a combination such as enter, ctrl+l or shift+tab. The Windows key is refused.",
            json!({"type": "object", "properties": properties(&[json!({"keys": {"type": "string"}}), after.clone()]), "required": ["keys"]}),
        ),
        tool(
            "steps",
            "Runs several actions in one call, in order, and stops at the first one that is refused. Each step names its action \
             (click, scroll, type or key) with that action's fields, and may set wait to pause that many milliseconds after it. \
             Set look to get a picture after the last step.",
            json!({
                "type": "object",
                "properties": properties(&[
                    json!({"steps": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": properties(&[
                                json!({"action": {"type": "string", "enum": ACTIONS}}),
                                point,
                                click,
                                json!({
                                    "amount": {"type": "number"},
                                    "text": {"type": "string"},
                                    "keys": {"type": "string"},
                                    "wait": {"type": "number"},
                                }),
                            ]),
                            "required": ["action"],
                        },
                    }}),
                    after.clone(),
                ]),
                "required": ["steps"],
            }),
        ),
        tool(
            "wait",
            "Waits until a control whose name holds the text shows up in the share, then returns a look. It reads the controls \
             the system reports, not the pixels, so text drawn into a picture or a canvas is not found.",
            json!({
                "type": "object",
                "properties": {
                    "text": {"type": "string"},
                    "seconds": {"type": "number", "description": "How long to wait, default 10, up to 120"},
                },
                "required": ["text"],
            }),
        ),
        tool(
            "start",
            "Starts a program on the own desk, the second Windows session the person opened in KnightSight for working in \
             the background, or opens a url there in a Firefox of the desk's own. Works only while the own desk is open and \
             nothing on the person's screen is shared. Look once the window has had time to show, and click into it before \
             typing.",
            json!({
                "type": "object",
                "properties": properties(&[
                    json!({
                        "program": {"type": "string", "description": "A program such as notepad.exe or a full path to one"},
                        "args": {"type": "array", "items": {"type": "string"}, "description": "Arguments for the program"},
                        "url": {"type": "string", "description": "A page to open instead of a program, with its scheme such as https://"},
                    }),
                    after,
                ]),
            }),
        ),
        tool(
            "pinboard",
            "Reads the notes the person pinned onto the share in KnightSight's pinboard and sent: each with its text, author \
             and the places of its marks (one or more boxes, pins or freehand drawings, labelled 3 or 3a, 3b, a drawing with \
             the width and points of every stroke), \
             a picture of the share with every mark labelled, one for each screen the window showed while the notes were pinned, \
             and a picture of each marked spot. A mark made on an element of the \
             window also names it and the way to it, such as window \"Notes\" > button \"Save\". A round sent with All good says \
             that the person approves the preview, with or without notes. Places use the coordinates of the \
             picture, which match look and click as long as the share keeps its size. \
             Set wait to wait up to that many seconds for notes not read yet, for example after asking the person to pin some.",
            json!({
                "type": "object",
                "properties": {"wait": {"type": "number", "description": "Seconds to wait for notes not read yet, up to 3600"}},
            }),
        ),
    ]
}
