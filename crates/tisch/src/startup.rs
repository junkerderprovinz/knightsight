//! Keeps the programs Windows starts at sign-in out of the desk. The child session signs the
//! user in like any other, so whatever starts by itself does so a second time there: tray apps
//! show up in the agent's pictures, some hand their window over to the copy on the person's
//! screen, and some put up an error because that copy is running.

use crate::Error;
use crate::setup::{Process, SignIn, run_program, startup_task_program};
use crate::system::task_root;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RegCloseKey, RegEnumKeyW, RegEnumValueW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::TaskScheduler::{
    IExecAction, IRegisteredTask, ITaskFolder, TASK_ENUM_HIDDEN, TASK_TRIGGER_LOGON, TASK_TRIGGER_SESSION_STATE_CHANGE, TASK_TRIGGER_TYPE2,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_Startup, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SLGP_RAWPATH, ShellLink,
};
use windows::core::{HSTRING, Interface, Owned, PWSTR, w};

/// Windows works through all it starts by itself in the first minute or so after sign-in.
const WATCH: Duration = Duration::from_secs(90);

/// Short, to catch a program before it starts itself anew as administrator, where the helper
/// cannot end it.
const ROUND: Duration = Duration::from_millis(100);

static SIGN_IN: Mutex<Option<SignIn>> = Mutex::new(None);

fn sign_in() -> MutexGuard<'static, Option<SignIn>> {
    SIGN_IN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends what starts by itself in this session while the sign-in is still settling.
pub fn keep_out(session: u32) {
    thread::spawn(move || {
        *sign_in() = Some(SignIn::new(programs(), unsafe { GetCurrentProcessId() }, &expand("%SystemRoot%")));
        let until = Instant::now() + WATCH;
        while Instant::now() < until {
            if let Some(sign_in) = sign_in().as_mut() {
                clear(sign_in, session);
            }
            thread::sleep(ROUND);
        }
        *sign_in() = None;
    });
}

/// Lets a process that was just started for the agent run on.
pub fn spare(pid: u32) {
    if let Some(sign_in) = sign_in().as_mut()
        && let Some(process) = process(pid, unsafe { GetCurrentProcessId() })
    {
        sign_in.wanted(&process);
    }
}

fn clear(sign_in: &mut SignIn, session: u32) {
    for pid in sign_in.unwanted(&processes(session)) {
        end(pid);
    }
}

/// Everything that starts at sign-in: the Run entries, the startup tasks of Store apps, the
/// Startup folders and the scheduled tasks that wait for a logon.
fn programs() -> HashSet<String> {
    let mut commands = run_entries();
    commands.extend(store_apps());
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok() {
        commands.extend(startup_folders());
        if let Ok(root) = task_root() {
            let _ = add_logon_tasks(&root, &mut commands);
        }
        unsafe { CoUninitialize() };
    }
    commands.iter().filter_map(|command| run_program(&expand(command))).collect()
}

fn run_entries() -> Vec<String> {
    let keys = [
        (HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Run")),
        (HKEY_LOCAL_MACHINE, w!(r"Software\Microsoft\Windows\CurrentVersion\Run")),
        (HKEY_LOCAL_MACHINE, w!(r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run")),
    ];
    let mut commands = Vec::new();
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
            commands.push(command.trim_end_matches('\0').to_owned());
        }
        let _ = unsafe { RegCloseKey(key) };
    }
    commands
}

/// Windows keeps a key for each startup task under the family name of its app.
const STORE_APPS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

fn store_apps() -> Vec<String> {
    let mut commands = Vec::new();
    for family in subkeys(STORE_APPS) {
        let app = format!(r"{STORE_APPS}\{family}");
        let tasks: Vec<String> = subkeys(&app).into_iter().filter(|task| is_switched_on(&format!(r"{app}\{task}"))).collect();
        if tasks.is_empty() {
            continue;
        }
        let Some(folder) = package_folder(&family) else { continue };
        let Ok(manifest) = std::fs::read_to_string(folder.join("AppxManifest.xml")) else { continue };
        let programs = tasks.iter().filter_map(|task| startup_task_program(&manifest, task));
        commands.extend(programs.map(|program| folder.join(program).display().to_string()));
    }
    commands
}

/// Windows starts a task that is Enabled (2) or EnabledByPolicy (4).
fn is_switched_on(task: &str) -> bool {
    let (mut state, mut len) = (0u32, size_of::<u32>() as u32);
    let read = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(task), w!("State"), RRF_RT_REG_DWORD, None, Some((&raw mut state).cast()), Some(&mut len))
    };
    read.is_ok() && matches!(state, 2 | 4)
}

fn subkeys(path: &str) -> Vec<String> {
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, KEY_READ, &mut key) }.is_err() {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut name = [0u16; 256];
    while unsafe { RegEnumKeyW(key, names.len() as u32, Some(&mut name)) }.is_ok() {
        names.push(text(&name));
    }
    let _ = unsafe { RegCloseKey(key) };
    names
}

fn package_folder(family: &str) -> Option<PathBuf> {
    let family = HSTRING::from(family);
    let (mut count, mut len) = (0, 0);
    let _ = unsafe { GetPackagesByPackageFamily(&family, &mut count, None, &mut len, None) };
    let mut names = vec![PWSTR::null(); count as usize];
    let mut buffer = vec![0u16; len as usize];
    unsafe { GetPackagesByPackageFamily(&family, &mut count, Some(names.as_mut_ptr()), &mut len, Some(PWSTR(buffer.as_mut_ptr()))) }.ok().ok()?;
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    unsafe { GetPackagePathByFullName(*names.first()?, &mut len, Some(PWSTR(path.as_mut_ptr()))) }.ok().ok()?;
    Some(text(&path).into())
}

/// The text in a buffer up to its closing zero.
fn text(buffer: &[u16]) -> String {
    let len = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}

fn startup_folders() -> Vec<String> {
    let mut commands = Vec::new();
    for id in [&FOLDERID_Startup, &FOLDERID_CommonStartup] {
        let Ok(path) = (unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }) else { continue };
        let folder = PathBuf::from(String::from_utf16_lossy(unsafe { path.as_wide() }));
        unsafe { CoTaskMemFree(Some(path.0.cast())) };
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let file = entry.path();
            match file.extension().map(|kind| kind.to_ascii_lowercase()) {
                Some(kind) if kind == "lnk" => commands.extend(shortcut_target(&file)),
                Some(kind) if kind == "exe" => commands.push(file.display().to_string()),
                _ => {}
            }
        }
    }
    commands
}

fn shortcut_target(shortcut: &Path) -> windows::core::Result<String> {
    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }?;
    let mut target = [0u16; 1024];
    unsafe {
        link.cast::<IPersistFile>()?.Load(&HSTRING::from(shortcut), STGM_READ)?;
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
    }
    Ok(text(&target))
}

/// The tasks of Windows itself all live in one folder, which is left out.
fn add_logon_tasks(folder: &ITaskFolder, commands: &mut Vec<String>) -> Result<(), Error> {
    if unsafe { folder.Path() }? == r"\Microsoft\Windows" {
        return Ok(());
    }
    let tasks = unsafe { folder.GetTasks(TASK_ENUM_HIDDEN.0) }?;
    for index in 1..=unsafe { tasks.Count() }? {
        // A task of another account may keep its definition to itself.
        if let Ok(task) = unsafe { tasks.get_Item(&VARIANT::from(index)) } {
            commands.extend(logon_commands(&task).unwrap_or_default());
        }
    }
    let folders = unsafe { folder.GetFolders(0) }?;
    for index in 1..=unsafe { folders.Count() }? {
        add_logon_tasks(&unsafe { folders.get_Item(&VARIANT::from(index)) }?, commands)?;
    }
    Ok(())
}

fn logon_commands(task: &IRegisteredTask) -> windows::core::Result<Vec<String>> {
    let mut commands = Vec::new();
    if !unsafe { task.Enabled() }?.as_bool() {
        return Ok(commands);
    }
    let definition = unsafe { task.Definition() }?;
    let triggers = unsafe { definition.Triggers() }?;
    let (mut count, mut at_logon) = (0, false);
    unsafe { triggers.Count(&mut count) }?;
    for index in 1..=count {
        let mut kind = TASK_TRIGGER_TYPE2::default();
        unsafe { triggers.get_Item(index)?.Type(&mut kind) }?;
        at_logon |= matches!(kind, TASK_TRIGGER_LOGON | TASK_TRIGGER_SESSION_STATE_CHANGE);
    }
    if at_logon {
        let actions = unsafe { definition.Actions() }?;
        unsafe { actions.Count(&mut count) }?;
        for index in 1..=count {
            if let Ok(program) = unsafe { actions.get_Item(index) }?.cast::<IExecAction>() {
                let mut path = Default::default();
                unsafe { program.Path(&mut path) }?;
                commands.push(path.to_string());
            }
        }
    }
    Ok(commands)
}

fn expand(text: &str) -> String {
    let source = HSTRING::from(text);
    let mut out = vec![0u16; 4096];
    let len = unsafe { ExpandEnvironmentStringsW(&source, Some(&mut out)) } as usize;
    if len == 0 || len > out.len() { text.to_owned() } else { String::from_utf16_lossy(&out[..len - 1]) }
}

/// The processes of `session` other than this one.
fn processes(session: u32) -> Vec<Process> {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return Vec::new() };
    let own = unsafe { GetCurrentProcessId() };
    let mut found = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        let pid = entry.th32ProcessID;
        let mut in_session = 0;
        let here = unsafe { ProcessIdToSessionId(pid, &mut in_session) }.is_ok() && in_session == session;
        if pid != own && here {
            found.extend(process(pid, entry.th32ParentProcessID));
        }
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    found
}

fn process(pid: u32, parent: u32) -> Option<Process> {
    let process = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?) };
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    unsafe { QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len) }.ok()?;
    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetProcessTimes(*process, &mut created, &mut exited, &mut kernel, &mut user) }.ok()?;
    Some(Process {
        pid,
        parent,
        started: (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
        image: String::from_utf16_lossy(&path[..len as usize]).to_lowercase(),
    })
}

fn end(pid: u32) {
    if let Ok(process) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
        let _ = unsafe { TerminateProcess(process, 1) };
        let _ = unsafe { CloseHandle(process) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::own_session;
    use std::process::{Child, Command, Stdio};

    /// Tells a copy of this test program which part to play in `a_program_that_keeps_running`.
    const ROLE: &str = "KNIGHTSIGHT_TEST_ROLE";

    fn play(program: &Path, role: &str) -> Child {
        let part = ["startup::tests::a_program_that_keeps_running", "--exact", "--ignored"];
        Command::new(program).args(part).env(ROLE, role).stdout(Stdio::null()).spawn().unwrap()
    }

    #[test]
    #[ignore = "plays the startup program in the tests below"]
    fn a_program_that_keeps_running() {
        match std::env::var(ROLE).as_deref() {
            Ok("tray") => {
                play(&std::env::current_exe().unwrap().with_file_name("worker.exe"), "worker").wait().unwrap();
            }
            Ok(_) => thread::sleep(Duration::from_secs(60)),
            Err(_) => {}
        }
    }

    struct Tools(PathBuf);

    impl Tools {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("tools-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            for name in ["tray.exe", "worker.exe"] {
                std::fs::copy(std::env::current_exe().unwrap(), folder.join(name)).unwrap();
            }
            Tools(folder)
        }

        fn start_tray(&self) -> Child {
            play(&self.0.join("tray.exe"), "tray")
        }

        // By the folder's name alone, since Windows reports a path on a mapped drive as its share.
        fn running(&self) -> Vec<Process> {
            let folder = self.0.file_name().unwrap().display().to_string();
            processes(own_session().unwrap()).into_iter().filter(|p| p.image.contains(&folder)).collect()
        }

        fn wait_for(&self, count: usize) {
            let until = Instant::now() + Duration::from_secs(10);
            while self.running().len() != count {
                assert!(Instant::now() < until, "{:?} running instead of {count}", self.running());
                thread::sleep(Duration::from_millis(20));
            }
        }

        fn sign_in(&self, helper: u32) -> SignIn {
            let tray = self.running().into_iter().map(|p| p.image).find(|image| image.ends_with("tray.exe")).unwrap();
            SignIn::new(HashSet::from([tray]), helper, r"C:\Windows")
        }
    }

    impl Drop for Tools {
        fn drop(&mut self) {
            self.running().iter().for_each(|p| end(p.pid));
            self.wait_for(0);
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_startup_program_goes_with_the_program_it_started() {
        let tools = Tools::new("startup");
        let mut tray = tools.start_tray();
        tools.wait_for(2);
        clear(&mut tools.sign_in(0), own_session().unwrap());
        tools.wait_for(0);
        tray.wait().unwrap();
    }

    #[test]
    fn the_same_program_started_by_the_helper_runs_on() {
        let tools = Tools::new("wanted");
        let mut tray = tools.start_tray();
        tools.wait_for(2);
        clear(&mut tools.sign_in(std::process::id()), own_session().unwrap());
        assert_eq!(tools.running().len(), 2);
        drop(tools);
        tray.wait().unwrap();
    }

    #[test]
    fn a_shortcut_names_the_program_it_starts() {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.unwrap();
        let folder = std::env::temp_dir().join(format!("knightsight-shortcut-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let shortcut = folder.join("Tray.lnk");
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.unwrap();
        unsafe {
            link.SetPath(w!(r"C:\Program Files\Tools\tray.exe")).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(shortcut.as_path()), true).unwrap();
        }
        assert_eq!(shortcut_target(&shortcut).unwrap(), r"C:\Program Files\Tools\tray.exe");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "prints what starts at sign-in on this machine"]
    fn what_starts_at_sign_in_here() {
        let begun = Instant::now();
        let mut programs: Vec<String> = programs().into_iter().collect();
        println!("gathered in {:?}", begun.elapsed());
        programs.sort();
        programs.iter().for_each(|program| println!("{program}"));
        let begun = Instant::now();
        let count = processes(own_session().unwrap()).len();
        println!("{count} processes read in {:?}", begun.elapsed());
    }
}
