//! The rounds of notes the person sent, which the assistant fetches through the pipe. Each one
//! waits in sent/<number>.json until the assistant confirms it has read it, so a crash or a
//! restart loses none. An assistant that does not confirm gets a round once.

use std::fs;
use std::path::{Path, PathBuf};

use knightsight_desk::Pinboard;
use knightsight_protocol::Notes as Request;
use serde_json::{Map, Value, json};

use crate::notes::write;

#[derive(Debug, Clone, PartialEq)]
struct Round {
    number: u64,
    fields: Map<String, Value>,
    kept: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct Rounds {
    folder: Option<PathBuf>,
    waiting: Vec<Round>,
    latest: Option<Round>,
    /// The highest round number so far.
    count: u64,
    /// The highest round handed to the assistant.
    handed: u64,
}

impl Rounds {
    /// Rounds that live only in memory.
    pub fn new() -> Self {
        Rounds::default()
    }

    /// The rounds still waiting in `folder`. round.json is where 1.1.2 kept its single round.
    pub fn open(folder: &Path) -> Self {
        let mut files = vec![folder.join("round.json")];
        if let Ok(sent) = fs::read_dir(folder.join("sent")) {
            files.extend(sent.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "json")));
        }
        let mut waiting: Vec<Round> = files.into_iter().filter_map(|file| read(&file)).collect();
        waiting.sort_by_key(|round| round.number);
        Rounds {
            folder: Some(folder.to_owned()),
            count: waiting.last().map_or(0, |round| round.number),
            latest: waiting.last().cloned(),
            waiting,
            handed: 0,
        }
    }

    /// The number the next round gets.
    pub fn next(&self) -> u64 {
        self.count + 1
    }

    /// Queues a round sealed with [`Rounds::next`] for the assistant.
    pub fn send(&mut self, number: u64, fields: Map<String, Value>) {
        let kept = self.folder.as_ref().map(|folder| folder.join("sent").join(format!("{number}.json")));
        if let Some(file) = &kept {
            let _ = write(file, &Value::Object(fields.clone()).to_string());
        }
        let round = Round { number, fields, kept };
        self.count = self.count.max(number);
        self.latest = Some(round.clone());
        self.waiting.push(round);
    }

    /// Whether the assistant has had the round sent last.
    pub fn fetched(&self) -> bool {
        self.latest.as_ref().is_some_and(|round| self.handed >= round.number)
    }

    /// The oldest round not confirmed yet. Without one, `unread` answers with the number of
    /// the last round alone, which is what the MCP server waits on, and a plain ask brings the
    /// last round again.
    pub fn answer(&mut self, unread: bool, confirms: bool) -> Map<String, Value> {
        let Some(round) = self.waiting.first() else {
            return match &self.latest {
                Some(latest) if !unread => latest.fields.clone(),
                _ => Map::from_iter([("round".to_owned(), json!(self.count))]),
            };
        };
        let (number, fields) = (round.number, round.fields.clone());
        self.handed = self.handed.max(number);
        if !confirms {
            self.confirm(number);
        }
        fields
    }

    /// Lets go of every round up to `number`.
    pub fn confirm(&mut self, number: u64) {
        self.waiting.retain(|round| {
            if round.number > number {
                return true;
            }
            if let Some(file) = &round.kept {
                let _ = fs::remove_file(file);
            }
            false
        });
    }
}

impl Pinboard for Rounds {
    fn answer(&mut self, request: &Request) -> Map<String, Value> {
        match *request {
            Request::Confirm { read } => {
                self.confirm(read);
                Map::new()
            }
            Request::Fetch { unread, confirm } => Rounds::answer(self, unread, confirm),
        }
    }
}

fn read(file: &Path) -> Option<Round> {
    let fields: Map<String, Value> = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    let number = fields.get("round")?.as_u64()?;
    Some(Round { number, fields, kept: Some(file.to_owned()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn fields(number: u64, title: &str) -> Map<String, Value> {
        json!({"round": number, "sent": "2026-12-26T10:00:00Z", "title": title, "notes": []}).as_object().unwrap().clone()
    }

    fn fields_of(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn nothing_sent_answers_round_zero() {
        let mut rounds = Rounds::new();
        assert_eq!(rounds.answer(false, false), fields_of(json!({"round": 0})));
        assert_eq!(rounds.answer(true, true), fields_of(json!({"round": 0})));
        assert!(!rounds.fetched());
    }

    #[test]
    fn a_round_goes_out_once_to_an_assistant_that_does_not_confirm() {
        let mut rounds = Rounds::new();
        rounds.send(rounds.next(), fields(1, "Notes"));
        assert_eq!(rounds.answer(true, false), fields(1, "Notes"));
        assert!(rounds.fetched());
        assert_eq!(rounds.answer(true, false), fields_of(json!({"round": 1})));
    }

    #[test]
    fn a_plain_ask_brings_the_last_round_again() {
        let mut rounds = Rounds::new();
        rounds.send(1, fields(1, "Notes"));
        rounds.answer(false, false);
        assert_eq!(rounds.answer(false, false), fields(1, "Notes"));
    }

    #[test]
    fn a_confirming_assistant_gets_the_round_until_it_confirms() {
        let mut rounds = Rounds::new();
        rounds.send(1, fields(1, "First"));
        rounds.send(2, fields(2, "Second"));
        assert_eq!(rounds.answer(true, true), fields(1, "First"));
        assert_eq!(rounds.answer(true, true), fields(1, "First"));
        assert!(!rounds.fetched());
        rounds.confirm(1);
        assert_eq!(rounds.answer(true, true), fields(2, "Second"));
        assert!(rounds.fetched());
        rounds.confirm(2);
        assert_eq!(rounds.answer(true, true), fields_of(json!({"round": 2})));
    }

    #[test]
    fn rounds_wait_on_disk_until_confirmed() {
        let folder = Folder::new();
        let mut rounds = Rounds::open(folder.path());
        rounds.send(rounds.next(), fields(1, "First"));
        rounds.send(rounds.next(), fields(2, "Second"));
        let mut back = Rounds::open(folder.path());
        assert_eq!(back.next(), 3);
        assert_eq!(back.answer(false, true), fields(1, "First"));
        back.confirm(1);
        assert!(!folder.path().join("sent").join("1.json").exists());
        let mut again = Rounds::open(folder.path());
        assert_eq!(again.answer(true, true), fields(2, "Second"));
    }

    #[test]
    fn the_single_round_of_an_older_version_is_picked_up_and_let_go() {
        let folder = Folder::new();
        fs::write(folder.path().join("round.json"), Value::Object(fields(5, "Old")).to_string()).unwrap();
        let mut rounds = Rounds::open(folder.path());
        assert_eq!(rounds.next(), 6);
        assert_eq!(rounds.answer(true, false), fields(5, "Old"));
        assert!(!folder.path().join("round.json").exists());
    }

    #[test]
    fn the_pipe_confirms_and_fetches_through_the_pinboard() {
        let mut rounds = Rounds::new();
        rounds.send(1, fields(1, "Notes"));
        let pinboard: &mut dyn Pinboard = &mut rounds;
        assert_eq!(pinboard.answer(&Request::Fetch { unread: true, confirm: true }), fields(1, "Notes"));
        assert_eq!(pinboard.answer(&Request::Confirm { read: 1 }), Map::new());
        assert_eq!(pinboard.answer(&Request::Fetch { unread: true, confirm: true }), fields_of(json!({"round": 1})));
    }
}
