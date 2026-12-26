//! The notes the person pins onto the share and sends from KnightSight's pinboard.

use std::io;
use std::time::{Duration, Instant};

use knightsight_protocol::{Mark, Note, Notes, Picture, Reply, Request, Round};
use rmcp::model::{CallToolResult, ContentBlock, JsonObject};
use serde_json::Value;
use tokio::time::sleep;

use crate::link::Link;
use crate::tools::{Progress, error, image, number_or, result, text, unit};

const HOW_TO_PIN: &str = "While sharing, the person opens the pinboard with Ctrl+Shift+A (Cmd+Shift+A on a Mac) or the pin button \
     in the KnightSight window, pins notes onto the share and sends them.";

const FETCH: Request = Request::Notes(Notes::Fetch { unread: true, confirm: true });

pub async fn notes(link: &Link, args: &JsonObject, progress: Option<&Progress>) -> io::Result<CallToolResult> {
    let wait = number_or(args.get("wait"), 0.0).clamp(0.0, 3600.0);
    if wait == 0.0 {
        let reply = link.relay(&Request::Notes(Notes::Fetch { unread: false, confirm: true })).await?;
        if !reply.ok {
            return Ok(unreachable(reply));
        }
        return match round_in(&reply)? {
            Some(round) => collect(link, round).await,
            None => Ok(text(vec![format!("No notes have been sent yet. {HOW_TO_PIN}")])),
        };
    }
    let started = Instant::now();
    let until = started + Duration::from_secs_f64(wait);
    loop {
        let reply = link.relay(&FETCH).await?;
        if !reply.ok {
            return Ok(unreachable(reply));
        }
        if let Some(round) = round_in(&reply)? {
            return collect(link, round).await;
        }
        let now = Instant::now();
        if now >= until {
            return Ok(text(vec![format!("No new notes within {wait} {}. {HOW_TO_PIN}", unit(wait))]));
        }
        if let Some(progress) = progress {
            progress.report(started, wait).await;
        }
        sleep((until - now).min(Duration::from_millis(500))).await;
    }
}

fn round_in(reply: &Reply) -> io::Result<Option<Round>> {
    reply.round().map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

fn unreachable(reply: Reply) -> CallToolResult {
    let mut lines = vec![reply.error.unwrap_or_default()];
    if reply.extra.get("kept").is_some_and(|kept| kept == &Value::Bool(true)) {
        lines.push("The notes the person sent and those still on the pinboard are kept. Sent notes come along once KnightSight answers again.".into());
    }
    error(lines)
}

/// A round is confirmed once it is here, so the panel lets it go, and the rounds that waited
/// behind it come along in the same answer. The panel answers a plain ask with no round
/// waiting with the last one again, and an unread one with its number alone, so waiting is
/// asking again until one comes with notes.
async fn collect(link: &Link, first: Round) -> io::Result<CallToolResult> {
    let mut rounds = vec![first];
    loop {
        let read = rounds[rounds.len() - 1].round;
        link.relay(&Request::Notes(Notes::Confirm { read })).await?;
        let reply = link.relay(&FETCH).await?;
        if !reply.ok {
            break;
        }
        match round_in(&reply)? {
            Some(next) if rounds.iter().all(|round| round.round != next.round) => rounds.push(next),
            _ => break,
        }
    }
    Ok(result(rounds.iter().flat_map(content).collect(), false))
}

/// A window that showed another screen for each note comes as one picture per screen, and
/// the places of a note are in the picture it was pinned on.
fn content(round: &Round) -> Vec<ContentBlock> {
    let single = [Picture { image: round.image.clone(), width: round.width, height: round.height, notes: Vec::new() }];
    let (pictures, size) = match &round.pictures {
        Some(pictures) => (
            pictures.as_slice(),
            format!("The notes were pinned on {} pictures of the share, and each note's places are in its own picture.", pictures.len()),
        ),
        None => (single.as_slice(), format!("The picture is {} x {}.", round.width, round.height)),
    };
    let mut lines = Vec::new();
    if round.approved {
        let with = if round.notes.is_empty() { "" } else { ", with the notes below" };
        lines.push(format!("Approved: everything fits. The person looked at the preview and signed it off{with}."));
    }
    let sent = if round.sent.is_empty() { String::new() } else { format!(", sent {}", round.sent) };
    let on = if round.title.is_empty() { String::new() } else { format!(" on \"{}\"", round.title) };
    lines.push(format!("Round {}{sent}{on}. {size}", round.round));
    lines.extend(round.notes.iter().map(describe));

    let mut blocks = vec![ContentBlock::text(lines.join("\n"))];
    for (i, picture) in pictures.iter().enumerate() {
        if round.pictures.is_some() {
            let notes: Vec<String> = picture.notes.iter().map(u32::to_string).collect();
            let label = if notes.len() == 1 { "note" } else { "notes" };
            blocks.push(ContentBlock::text(format!("Picture {}, {} x {}, {label} {}:", i + 1, picture.width, picture.height, notes.join(", "))));
        }
        blocks.push(image(&picture.image));
    }
    // An older panel may send a mark without its crop.
    for mark in round.notes.iter().flat_map(|note| &note.marks).filter(|mark| !mark.image.is_empty()) {
        blocks.push(ContentBlock::text(format!("Spot {}:", mark.label)));
        blocks.push(image(&mark.image));
    }
    blocks
}

fn describe(note: &Note) -> String {
    let by = if note.author.is_empty() { String::new() } else { format!("From {}: ", note.author) };
    let on = note.picture.map(|picture| format!(" (picture {picture})")).unwrap_or_default();
    let mut lines = vec![format!("{}. {by}{}{on}", note.number, note.text)];
    lines.extend(note.marks.iter().map(place));
    lines.join("\n")
}

fn place(mark: &Mark) -> String {
    let area = format!("{}, {}, {} x {}", mark.x, mark.y, mark.width, mark.height);
    if mark.drawing {
        let count = format!("{} {}", mark.strokes.len(), if mark.strokes.len() == 1 { "stroke" } else { "strokes" });
        let mut lines = vec![format!("   {}: a drawing at {area}, {count}", mark.label)];
        lines.extend(mark.strokes.iter().enumerate().map(|(i, stroke)| {
            let points: Vec<String> = stroke.points.iter().map(|[x, y]| format!("{x},{y}")).collect();
            format!("      stroke {}, {} px: {}", i + 1, stroke.width, points.join(" "))
        }));
        return lines.join("\n");
    }
    let at = if mark.pin { format!("a pin at {}, {}", mark.x, mark.y) } else { area };
    let on = mark.element.as_ref().map(|element| format!(", on {}", element.path)).unwrap_or_default();
    format!("   {}: {at}{on}", mark.label)
}
