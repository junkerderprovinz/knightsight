//! Calls into Windows that do not need a window: child session state, the user behind a
//! process, elevation and the logon task.

use crate::Error;
use crate::setup::{TASK_NAME, logon_task_xml};
use crate::wire::Sid;
use std::path::Path;
use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, HANDLE, HLOCAL, HWND, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTSEnableChildSessions, WTSFreeMemory, WTSGetActiveConsoleSessionId, WTSGetChildSessionId,
    WTSIsChildSessionsEnabled, WTSLogoffSession, WTSQuerySessionInformationW, WTSWinStationName,
};
use windows::Win32::System::TaskScheduler::{
    ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetExitCodeProcess, INFINITE, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{BOOL, BSTR, HSTRING, Owned, PCWSTR, PWSTR, w};

pub fn child_sessions_enabled() -> Result<bool, Error> {
    let mut on = BOOL(0);
    unsafe { WTSIsChildSessionsEnabled(&mut on) }.ok()?;
    Ok(on.as_bool())
}

pub fn set_child_sessions(on: bool) -> Result<(), Error> {
    unsafe { WTSEnableChildSessions(on) }.ok()?;
    Ok(())
}

/// The child session of the signed-in user, if one is running.
pub fn child_session() -> Option<u32> {
    let mut id = 0;
    let found = unsafe { WTSGetChildSessionId(&mut id) }.as_bool();
    (found && id != u32::MAX).then_some(id)
}

/// Signs `session` out and returns once it is gone.
pub fn log_off(session: u32) -> Result<(), Error> {
    unsafe { WTSLogoffSession(None, session, true) }?;
    Ok(())
}

pub fn own_session() -> Result<u32, Error> {
    let mut id = 0;
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut id) }?;
    Ok(id)
}

/// The name Windows gives the connection of `session`.
pub fn session_name(session: u32) -> Result<String, Error> {
    let (mut name, mut len) = (PWSTR::null(), 0);
    unsafe { WTSQuerySessionInformationW(None, session, WTSWinStationName, &mut name, &mut len) }?;
    let text = String::from_utf16_lossy(unsafe { name.as_wide() });
    unsafe { WTSFreeMemory(name.0.cast()) };
    Ok(text)
}

pub fn console_session() -> u32 {
    unsafe { WTSGetActiveConsoleSessionId() }
}

pub fn current_user() -> Result<Sid, Error> {
    token_user(unsafe { GetCurrentProcess() })
}

pub fn process_user(pid: u32) -> Result<Sid, Error> {
    let process = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?) };
    token_user(*process)
}

fn token_user(process: HANDLE) -> Result<Sid, Error> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }?;
    let token = unsafe { Owned::new(token) };
    let mut len = 0;
    // The first call only reports the size and always fails.
    let _ = unsafe { GetTokenInformation(*token, TokenUser, None, 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    unsafe { GetTokenInformation(*token, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len) }?;
    let user = unsafe { &*buf.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }?;
    let sid = String::from_utf16_lossy(unsafe { text.as_wide() });
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    Sid::parse(&sid).ok_or(Error::Untrusted)
}

/// Starts `exe` through the UAC prompt and waits for it to finish.
pub fn elevate(owner: HWND, exe: &Path, params: &str) -> Result<u32, Error> {
    let file = HSTRING::from(exe);
    let params = HSTRING::from(params);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: owner,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    match unsafe { ShellExecuteExW(&mut info) } {
        Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => return Err(Error::Declined),
        result => result?,
    }
    let process = unsafe { Owned::new(info.hProcess) };
    unsafe { WaitForSingleObject(*process, INFINITE) };
    let mut code = 0;
    unsafe { GetExitCodeProcess(*process, &mut code) }?;
    Ok(code)
}

pub fn task_root() -> Result<ITaskFolder, Error> {
    let service: ITaskService = unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) }?;
    let none = VARIANT::default();
    unsafe { service.Connect(&none, &none, &none, &none) }?;
    Ok(unsafe { service.GetFolder(&BSTR::from("\\")) }?)
}

pub fn register_logon_task(sid: &Sid, helper: &Path) -> Result<(), Error> {
    let xml = logon_task_xml(sid, &helper.display().to_string());
    let none = VARIANT::default();
    unsafe {
        task_root()?.RegisterTask(
            &BSTR::from(TASK_NAME),
            &BSTR::from(xml),
            TASK_CREATE_OR_UPDATE.0,
            &VARIANT::from(sid.as_str()),
            &none,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &none,
        )
    }?;
    Ok(())
}

pub fn delete_logon_task() -> Result<(), Error> {
    match unsafe { task_root()?.DeleteTask(&BSTR::from(TASK_NAME), 0) } {
        Err(err) if err.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
        result => Ok(result?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_of_the_services_goes_by_that_name() {
        assert_eq!(session_name(0).unwrap(), "Services");
    }
}
