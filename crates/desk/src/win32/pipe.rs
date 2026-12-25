//! The named pipe `\\.\pipe\knightsight`, where the MCP server on the same machine finds the
//! panel. It holds one client at a time and keeps the default security of a named pipe:
//! full control for the person who runs KnightSight, administrators and the system, reading
//! for everyone else, which leaves them unable to send a request.

use std::fs::File;
use std::io::BufReader;
use std::os::windows::io::FromRawHandle;
use std::thread;
use std::time::Duration;

use knightsight_protocol::Reply;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::core::w;

use crate::serve;

/// How long to wait before trying again while another program holds the pipe, such as a
/// KnightSight that is still closing.
const RETRY: Duration = Duration::from_secs(2);

/// Serves one client after the other, for as long as the process runs.
pub fn serve_pipe(mut answer: impl FnMut(&str) -> Reply) -> ! {
    loop {
        let Some(pipe) = connect() else {
            thread::sleep(RETRY);
            continue;
        };
        let Ok(reader) = pipe.try_clone() else { continue };
        let _ = serve(BufReader::new(reader), pipe, &mut answer);
    }
}

// The first instance flag makes the creation fail while any other program holds the name, so
// nobody can sit in front of the panel and take its requests.
fn connect() -> Option<File> {
    let pipe = unsafe {
        CreateNamedPipeW(
            w!(r"\\.\pipe\knightsight"),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            0,
            0,
            None,
        )
    };
    if pipe.is_invalid() {
        return None;
    }
    match unsafe { ConnectNamedPipe(pipe, None) } {
        Ok(()) => Some(unsafe { File::from_raw_handle(pipe.0) }),
        Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => Some(unsafe { File::from_raw_handle(pipe.0) }),
        Err(_) => {
            let _ = unsafe { CloseHandle(pipe) };
            None
        }
    }
}
