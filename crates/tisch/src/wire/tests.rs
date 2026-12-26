use super::*;
use serde_json::json;
use std::io::Cursor;

/// Hands out its bytes a few at a time, as a pipe does.
struct Trickle {
    data: Vec<u8>,
    at: usize,
    step: usize,
}

impl Read for Trickle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.step.min(buf.len()).min(self.data.len() - self.at);
        buf[..n].copy_from_slice(&self.data[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

const SID: &str = "S-1-5-21-1004336348-1177238915-682003330-1001";

#[test]
fn a_run_request_reads_as_the_helper_expects_it() {
    let request = Request::Run { program: "notepad.exe".into(), args: vec!["a b.txt".into()], dir: None };
    assert_eq!(serde_json::to_value(&request).unwrap(), json!({"op": "run", "program": "notepad.exe", "args": ["a b.txt"]}));
    let back: Request = serde_json::from_value(json!({"op": "run", "program": "notepad.exe"})).unwrap();
    assert_eq!(back, Request::Run { program: "notepad.exe".into(), args: vec![], dir: None });
}

#[test]
fn every_message_is_one_line() {
    let request = Request::Run { program: "a\nb".into(), args: vec!["\r\n".into()], dir: Some("c:\\x".into()) };
    let line = encode(&request);
    assert!(line.ends_with(b"\n"));
    assert_eq!(line.iter().filter(|&&b| b == b'\n').count(), 1);
    let mut reader = LineReader::new(Cursor::new(line));
    assert_eq!(reader.read::<Request>().unwrap(), Some(request));
}

#[test]
fn messages_split_across_reads_come_out_whole() {
    let mut data = encode(&Reply::Started { pid: 42 });
    data.extend(encode(&Reply::Pong { session: 3 }));
    let mut reader = LineReader::new(Trickle { data, at: 0, step: 3 });
    assert_eq!(reader.read::<Reply>().unwrap(), Some(Reply::Started { pid: 42 }));
    assert_eq!(reader.read::<Reply>().unwrap(), Some(Reply::Pong { session: 3 }));
    assert_eq!(reader.read::<Reply>().unwrap(), None);
}

#[test]
fn a_line_longer_than_the_limit_is_refused() {
    let data = vec![b'x'; MAX_LINE + 1];
    let mut reader = LineReader::new(Trickle { data, at: 0, step: 4096 });
    assert!(matches!(reader.read::<Request>(), Err(WireError::TooLong)));
}

#[test]
fn an_unknown_operation_is_malformed() {
    let mut reader = LineReader::new(Cursor::new(b"{\"op\":\"format\",\"drive\":\"c\"}\n".to_vec()));
    assert!(matches!(reader.read::<Request>(), Err(WireError::Malformed(_))));
}

#[test]
fn a_connection_cut_mid_message_is_reported() {
    let mut reader = LineReader::new(Cursor::new(b"{\"op\":\"pi".to_vec()));
    assert!(matches!(reader.read::<Request>(), Err(WireError::Truncated)));
}

#[test]
fn sids_are_checked_before_they_reach_a_pipe_name_or_descriptor() {
    assert_eq!(Sid::parse(SID).unwrap().as_str(), SID);
    for bad in ["", "S-1", "S-1-", "S-1-5-", "S-1-5-x", "S-1-5-21;(A;;GA;;;WD)", "s-1-5-21", "S-1-5--21", "S-1-5 "] {
        assert!(Sid::parse(bad).is_none(), "{bad:?} passed");
    }
}

#[test]
fn the_pipe_belongs_to_one_user_and_one_session() {
    let sid = Sid::parse(SID).unwrap();
    assert_eq!(pipe_name(&sid, 3), format!(r"\\.\pipe\knightsight-desk-{SID}-3"));
    assert_ne!(pipe_name(&sid, 3), pipe_name(&sid, 4));
}

#[test]
fn only_the_owner_may_open_the_pipe() {
    let sid = Sid::parse(SID).unwrap();
    assert_eq!(pipe_sddl(&sid), format!("D:P(A;;GA;;;{SID})"));
}

#[test]
fn a_share_request_carries_the_panels_line_as_it_came() {
    let request = Request::Share { line: r#"{"cmd":"click","ref":"e2"}"#.into() };
    assert_eq!(serde_json::to_value(&request).unwrap(), json!({"op": "share", "line": "{\"cmd\":\"click\",\"ref\":\"e2\"}"}));
    let mut reader = LineReader::new(Cursor::new(encode(&request)));
    assert_eq!(reader.read::<Request>().unwrap(), Some(request));
}

#[test]
fn an_answer_brings_the_desks_reply_whole() {
    let answer: knightsight_protocol::Reply = serde_json::from_value(json!({
        "ok": true, "title": "Own desk", "width": 1280, "height": 800, "image": "iVBORw0KGgo=",
        "elements": [{"ref": "e1", "role": "button", "name": "Start", "x": 1, "y": 2, "width": 3, "height": 4}],
    }))
    .unwrap();
    let reply = Reply::Answer { answer: Box::new(answer) };
    let mut reader = LineReader::replies(Cursor::new(encode(&reply)));
    assert_eq!(reader.read::<Reply>().unwrap(), Some(reply));
}

#[test]
fn a_reply_may_carry_a_picture_far_longer_than_any_request() {
    let picture = "A".repeat(4 * 1024 * 1024);
    let answer = knightsight_protocol::Reply { ok: true, image: Some(picture), ..Default::default() };
    let line = encode(&Reply::Answer { answer: Box::new(answer) });
    assert!(matches!(LineReader::new(Cursor::new(line.clone())).read::<Reply>(), Err(WireError::TooLong)));
    let read = LineReader::replies(Trickle { data: line, at: 0, step: 4096 }).read::<Reply>().unwrap();
    assert!(matches!(read, Some(Reply::Answer { answer }) if answer.image.as_ref().is_some_and(|image| image.len() == 4 * 1024 * 1024)));
}
