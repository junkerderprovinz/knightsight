//! Tests against a real child session. They need a person at the machine to answer the UAC and
//! credential prompts, so they are ignored by default. On the desk, from the workspace root:
//!
//! ```text
//! cargo test -p knightsight-tisch --test live -- --ignored --test-threads 1
//! ```
//!
//! Run `enabling_switches_child_sessions_on` first on a machine where they are still off, then
//! sign out and back in once so the logon task has a session to fire in.
#![cfg(windows)]

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use knightsight_protocol::Reply;
use knightsight_tisch::session::{DisconnectReason, Event};
use knightsight_tisch::{Desk, Options};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

const PROMPT_TIME: Duration = Duration::from_secs(120);

fn desk() -> Desk {
    Desk::new(env!("CARGO_BIN_EXE_knightsight-desk-helper"))
}

fn wait_for(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    loop {
        let event = events.recv_timeout(PROMPT_TIME).expect("no event from the host");
        if wanted(&event) {
            return event;
        }
        if let Event::Disconnected { .. } = event {
            panic!("disconnected early: {event:?}");
        }
    }
}

fn connect(desk: &mut Desk) -> Receiver<Event> {
    let events = desk.open(HWND::default(), Options::default()).expect("open");
    wait_for(&events, |event| *event == Event::Connected);
    events
}

#[test]
fn the_status_reads_without_opening_anything() {
    let status = desk().status().expect("status");
    assert!(!status.hosted);
}

/// Shows the UAC prompt. Answer it with yes.
#[test]
#[ignore]
fn enabling_switches_child_sessions_on() {
    let desk = desk();
    desk.enable(HWND::default()).expect("enable");
    assert!(desk.status().unwrap().enabled);
}

/// Shows the credential prompt. Enter the Windows password of the signed-in user.
#[test]
#[ignore]
fn opening_connects_and_closing_disconnects() {
    let mut desk = desk();
    let events = connect(&mut desk);
    let status = desk.status().unwrap();
    assert!(status.hosted);
    assert!(status.session.is_some());

    desk.close();
    let event = events.recv_timeout(Duration::from_secs(10)).expect("no disconnect");
    assert!(matches!(event, Event::Disconnected { reason: DisconnectReason::Closed, .. }), "{event:?}");
}

/// Shows the credential prompt. Enter the Windows password of the signed-in user.
#[test]
#[ignore]
fn ending_signs_the_child_session_out() {
    let mut desk = desk();
    let _events = connect(&mut desk);
    desk.end().expect("end");
    let status = desk.status().unwrap();
    assert!(!status.hosted);
    assert_eq!(status.session, None);
}

/// Shows the credential prompt. Dismiss it.
#[test]
#[ignore]
fn dismissing_the_prompt_reports_cancelled() {
    let mut desk = desk();
    let events = desk.open(HWND::default(), Options::default()).expect("open");
    let event = events.recv_timeout(PROMPT_TIME).expect("no event");
    assert!(matches!(event, Event::Disconnected { reason: DisconnectReason::Cancelled, .. }), "{event:?}");
}

/// Needs a running child session, for example left behind by the test above.
#[test]
#[ignore]
fn the_helper_answers_from_the_child_session() {
    let desk = desk();
    let session = desk.status().unwrap().session.expect("no child session");
    assert_eq!(desk.ping().expect("ping"), session);
}

/// Shows the credential prompt. Afterwards Notepad and a second Firefox run in the child
/// session, and neither appears on the person's desktop.
#[test]
#[ignore]
fn programs_start_inside_the_child_session() {
    let mut desk = desk();
    let _events = connect(&mut desk);
    assert!(desk.run("notepad.exe", &[]).expect("notepad") > 0);
    assert!(desk.firefox("about:blank").expect("firefox") > 0);
    desk.close();
}

fn relay(line: &str) -> Reply {
    let reply = Desk::relay(line);
    assert!(reply.ok, "{line}: {reply:?}");
    reply
}

/// Leaves the picture in the temp folder, where a person can check what the desk showed.
fn keep(look: &Reply, name: &str) {
    let png = STANDARD.decode(look.image.as_deref().expect("no picture")).expect("picture is no base64");
    assert_eq!(&png[1..4], b"PNG");
    std::fs::write(std::env::temp_dir().join(name), png).unwrap();
}

fn cursor() -> POINT {
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at) }.unwrap();
    at
}

/// Shows the credential prompt. Afterwards Notepad on the desk holds the typed line, which
/// knightsight-desk-notepad.png in the temp folder shows, and the person's pointer never moved.
#[test]
#[ignore]
fn the_assistant_sees_and_drives_the_desks_screen() {
    let mut desk = desk();
    let _events = connect(&mut desk);
    let pointer = cursor();
    assert_eq!(relay(r#"{"cmd":"look"}"#).title.as_deref(), Some("Own desk"));
    relay(r#"{"cmd":"start","program":"notepad.exe"}"#);
    thread::sleep(Duration::from_secs(3));
    let look = relay(r#"{"cmd":"look"}"#);
    // The text area of the newer Notepad is a document, which a look does not list.
    let click = match look.elements.iter().find(|e| e.role == "edit") {
        Some(field) => format!(r#"{{"cmd":"click","ref":"{}"}}"#, field.r#ref),
        None => format!(r#"{{"cmd":"click","x":{},"y":{}}}"#, look.width.unwrap() / 2, look.height.unwrap() / 2),
    };
    relay(&click);
    relay(r#"{"cmd":"type","text":"Typed on the own desk"}"#);
    relay(r#"{"cmd":"key","keys":"enter"}"#);
    keep(&relay(r#"{"cmd":"look"}"#), "knightsight-desk-notepad.png");
    assert_eq!((cursor().x, cursor().y), (pointer.x, pointer.y));
    desk.close();
}

/// Shows the credential prompt. Afterwards a Firefox of the desk's own shows example.org in
/// knightsight-desk-firefox.png in the temp folder, next to any Firefox the person has open.
#[test]
#[ignore]
fn a_page_opens_in_the_desks_own_firefox() {
    let mut desk = desk();
    let _events = connect(&mut desk);
    relay(r#"{"cmd":"start","url":"https://example.org"}"#);
    thread::sleep(Duration::from_secs(8));
    keep(&relay(r#"{"cmd":"look"}"#), "knightsight-desk-firefox.png");
    let refused = Desk::relay(r#"{"cmd":"start","url":"-headless"}"#);
    assert_eq!(refused.error.as_deref(), Some("A url needs its scheme, such as https:// or about:."));
    desk.close();
}
