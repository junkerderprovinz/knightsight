//! Keeps the programs Windows starts at sign-in out of the desk. The child session signs the
//! user in like any other, so every Run entry starts a second time there: tray apps show up in
//! the agent's pictures, and some hand their window over to the copy on the person's screen.

use crate::setup::run_program;
use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE, RegCloseKey, RegEnumValueW, RegOpenKeyExW};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
};
use windows::core::{HSTRING, PWSTR, w};

/// Explorer works through the Run entries in the first minute or so after sign-in.
const WATCH: Duration = Duration::from_secs(90);

/// Ends what the Run entries start in this session while the sign-in is still settling.
pub fn keep_out(session: u32) {
    let programs = run_programs();
    if programs.is_empty() {
        return;
    }
    thread::spawn(move || {
        let until = Instant::now() + WATCH;
        while Instant::now() < until {
            for pid in started_from(&programs, session) {
                end(pid);
            }
            thread::sleep(Duration::from_millis(250));
        }
    });
}

fn run_programs() -> HashSet<String> {
    let keys = [
        (HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Run")),
        (HKEY_LOCAL_MACHINE, w!(r"Software\Microsoft\Windows\CurrentVersion\Run")),
        (HKEY_LOCAL_MACHINE, w!(r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run")),
    ];
    let mut programs = HashSet::new();
    for (root, path) in keys {
        let mut key = HKEY::default();
        if unsafe { RegOpenKeyExW(root, path, None, KEY_READ, &mut key) }.is_err() {
            continue;
        }
        for index in 0.. {
            let mut name = [0u16; 512];
            let mut name_len = name.len() as u32;
            let mut data = [0u16; 2048];
            let mut data_len = (data.len() * 2) as u32;
            let mut kind = REG_VALUE_TYPE::default();
            let read = unsafe {
                RegEnumValueW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut name_len, None, Some(&mut kind.0), Some(data.as_mut_ptr().cast()), Some(&mut data_len))
            };
            if read.is_err() {
                break;
            }
            let command = String::from_utf16_lossy(&data[..(data_len as usize / 2)]);
            if let Some(program) = run_program(&expand(command.trim_end_matches('\0'))) {
                programs.insert(program);
            }
        }
        let _ = unsafe { RegCloseKey(key) };
    }
    programs
}

fn expand(text: &str) -> String {
    let source = HSTRING::from(text);
    let mut out = vec![0u16; 4096];
    let len = unsafe { ExpandEnvironmentStringsW(&source, Some(&mut out)) } as usize;
    if len == 0 || len > out.len() { text.to_owned() } else { String::from_utf16_lossy(&out[..len - 1]) }
}

/// The processes of `session` other than this one whose image is a Run entry's program.
fn started_from(programs: &HashSet<String>, session: u32) -> Vec<u32> {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return Vec::new() };
    let own = unsafe { GetCurrentProcessId() };
    let mut found = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        let pid = entry.th32ProcessID;
        let mut in_session = 0;
        let here = unsafe { ProcessIdToSessionId(pid, &mut in_session) }.is_ok() && in_session == session;
        if pid != own && here && image(pid).is_some_and(|path| programs.contains(&path)) {
            found.push(pid);
        }
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    found
}

fn image(pid: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    let read = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len) };
    let _ = unsafe { CloseHandle(process) };
    read.ok()?;
    Some(String::from_utf16_lossy(&path[..len as usize]).to_lowercase())
}

fn end(pid: u32) {
    if let Ok(process) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
        let _ = unsafe { TerminateProcess(process, 1) };
        let _ = unsafe { CloseHandle(process) };
    }
}
