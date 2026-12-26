//! Both ends of the pipe between the main process and the helper inside the child session.
//! Each end checks that the other runs as the same user, and the client also checks that the
//! server sits in the child session, so a pipe squatted by someone else is refused.

use crate::Error;
use crate::screen::{self, Screen};
use crate::system::{current_user, own_session, process_user};
use crate::wire::{LineReader, Reply, Request, WireError, encode, pipe_name, pipe_sddl};
use std::fs::File;
use std::io::Write;
use knightsight_desk::Share;
use std::os::windows::io::FromRawHandle;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    GetNamedPipeServerSessionId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows::core::HSTRING;

/// A logon task may start the helper a while after the session itself is up.
const HELPER_WAIT: Duration = Duration::from_secs(30);

/// Sends one request to the helper in `session` and returns its reply.
pub fn request(session: u32, request: &Request) -> Result<Reply, Error> {
    let user = current_user()?;
    let name = HSTRING::from(pipe_name(&user, session));
    let handle = open(&name)?;
    let pipe = unsafe { File::from_raw_handle(handle.0) };

    let (mut server, mut server_session) = (0, 0);
    unsafe { GetNamedPipeServerProcessId(handle, &mut server) }?;
    unsafe { GetNamedPipeServerSessionId(handle, &mut server_session) }?;
    if server_session != session || process_user(server)? != user {
        return Err(Error::Untrusted);
    }

    (&pipe).write_all(&encode(request)).map_err(Error::Io)?;
    LineReader::replies(&pipe).read()?.ok_or(Error::Wire(WireError::Truncated))
}

fn open(name: &HSTRING) -> Result<HANDLE, Error> {
    let deadline = Instant::now() + HELPER_WAIT;
    loop {
        // Identification level keeps a server that is not ours from acting as this user.
        let opened = unsafe {
            CreateFileW(
                name,
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        };
        match opened {
            Ok(handle) => return Ok(handle),
            Err(err) if Instant::now() >= deadline => return Err(err.into()),
            Err(err) if err.code() == ERROR_PIPE_BUSY.to_hresult() => {
                let _ = unsafe { WaitNamedPipeW(name, 1000) };
            }
            Err(err) if err.code() == ERROR_FILE_NOT_FOUND.to_hresult() => thread::sleep(Duration::from_millis(250)),
            Err(err) => return Err(err.into()),
        }
    }
}

/// Answers clients one at a time until the session ends. The share outlives each client, so
/// the refs of one look still hold for the next request.
pub fn serve() -> Result<(), Error> {
    let user = current_user()?;
    let session = own_session()?;
    let name = HSTRING::from(pipe_name(&user, session));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(pipe_sddl(&user)),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
    }?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };

    let mut share = None;
    let result = loop {
        // A new first instance each round, so a second helper in the same session gives up.
        let handle = unsafe {
            CreateNamedPipeW(
                &name,
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                4096,
                4096,
                0,
                Some(&attributes),
            )
        };
        if handle.is_invalid() {
            break Err(windows::core::Error::from_thread().into());
        }
        let pipe = unsafe { File::from_raw_handle(handle.0) };
        match unsafe { ConnectNamedPipe(handle, None) } {
            Err(err) if err.code() != ERROR_PIPE_CONNECTED.to_hresult() => continue,
            _ => {}
        }
        let mut client = 0;
        let trusted = unsafe { GetNamedPipeClientProcessId(handle, &mut client) }.is_ok()
            && process_user(client).is_ok_and(|client_user| client_user == user);
        if trusted {
            // A broken client only ends its own connection.
            let _ = answer(&pipe, session, &mut share);
        }
    };
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    result
}

fn answer(pipe: &File, session: u32, share: &mut Option<Share<Screen>>) -> Result<(), Error> {
    let mut reader = LineReader::new(pipe);
    while let Some(request) = reader.read::<Request>()? {
        let reply = match request {
            Request::Ping => Reply::Pong { session },
            Request::Run { program, args, dir } => match screen::run(&program, &args, dir.as_deref()) {
                Ok(pid) => Reply::Started { pid },
                Err(error) => Reply::Failed { error },
            },
            Request::Share { line } => Reply::Answer { answer: Box::new(screen::answer(&line, share)) },
        };
        let mut writer = pipe;
        writer.write_all(&encode(&reply)).map_err(Error::Io)?;
    }
    Ok(())
}
