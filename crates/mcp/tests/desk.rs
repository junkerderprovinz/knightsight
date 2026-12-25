//! Runs the server over stdio with a stand-in for ssh on the PATH: this program, copied under
//! the name ssh. As a tunnel it takes requests and closes without an answer, the way nothing
//! listening on the desk shows up. Asked a command, it answers like a desk where FAKE_DESK says
//! whether it is Windows or not and whether KnightSight runs.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::iter;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio, exit};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

fn main() {
    let me = env::current_exe().unwrap();
    if me.file_stem().is_some_and(|stem| stem == "ssh") {
        return pretend_to_be_ssh();
    }
    let bin = env::temp_dir().join(format!("knightsight-ssh-{}", std::process::id()));
    fs::create_dir_all(&bin).unwrap();
    fs::copy(&me, bin.join(format!("ssh{}", env::consts::EXE_SUFFIX))).unwrap();
    tells_a_knightsight_that_runs_but_does_not_answer_from_one_that_is_not_running(&bin);
    // A tunnel the server stopped on its way out may still hold the copy for a moment.
    for _ in 0..20 {
        if fs::remove_dir_all(&bin).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn tells_a_knightsight_that_runs_but_does_not_answer_from_one_that_is_not_running(bin: &Path) {
    for system in ["windows", "unix"] {
        let silent = desk_call(bin, &format!("{system} runs"));
        assert_eq!(silent["isError"], true);
        assert!(text(&silent).starts_with("KnightSight runs on desk, but nothing answers on its port 47613."), "{}", text(&silent));
        let gone = desk_call(bin, &format!("{system} stopped"));
        assert!(text(&gone).starts_with("KnightSight is not running. "), "{}", text(&gone));
        assert!(text(&gone).contains(" It was looked for on desk."));
        assert!(text(&gone).contains("kept"));
    }
    println!("test tells_a_knightsight_that_runs_but_does_not_answer_from_one_that_is_not_running ... ok");
}

fn text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

fn desk_call(bin: &Path, desk: &str) -> Value {
    let path = env::join_paths(iter::once(bin.to_path_buf()).chain(env::split_paths(&env::var_os("PATH").unwrap_or_default()))).unwrap();
    let mut server = Command::new(env!("CARGO_BIN_EXE_knightsight-mcp"))
        .env("KNIGHTSIGHT_SSH", "desk")
        .env_remove("KNIGHTSIGHT_SSH_MODULE")
        .env("FAKE_DESK", desk)
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    let stdout = BufReader::new(server.stdout.take().unwrap());
    let (lines, answers) = mpsc::channel();
    thread::spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            let _ = lines.send(serde_json::from_str::<Value>(&line).unwrap());
        }
    });
    let answer = |id: u64| loop {
        let message = answers.recv_timeout(Duration::from_secs(60)).expect("the server answers");
        if message["id"] == id {
            return message["result"].clone();
        }
    };
    let messages = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "pinboard", "arguments": {}}}),
    ];
    writeln!(stdin, "{}", messages[0]).unwrap();
    answer(1);
    writeln!(stdin, "{}\n{}", messages[1], messages[2]).unwrap();
    let result = answer(2);
    drop(stdin);
    server.wait().unwrap();
    result
}

fn pretend_to_be_ssh() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-N") {
        let forward = &args[args.iter().position(|arg| arg == "-L").unwrap() + 1];
        let local: u16 = forward.split(':').nth(1).unwrap().parse().unwrap();
        for mut stream in TcpListener::bind(("127.0.0.1", local)).unwrap().incoming().map_while(Result::ok) {
            let _ = stream.read(&mut [0; 4096]);
        }
        return;
    }
    let desk = env::var("FAKE_DESK").unwrap();
    let (system, runs) = desk.split_once(' ').unwrap();
    if args.last().unwrap().starts_with("tasklist") {
        if system != "windows" {
            exit(127);
        }
        println!(
            "{}",
            if runs == "runs" { "KnightSight.exe  4242 Console  1  55.240 K" } else { "INFO: No tasks are running which match the specified criteria." }
        );
    } else {
        exit(if runs == "runs" { 0 } else { 1 });
    }
}
