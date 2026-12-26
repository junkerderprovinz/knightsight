//! The named pipe `\\.\pipe\knightsight`, where the MCP server on the same machine finds the
//! panel. It holds one client at a time and keeps the default security of a named pipe:
//! full control for the person who runs KnightSight, administrators and the system, reading
//! for everyone else, which leaves them unable to send a request.

use std::fs::File;
use std::io::BufReader;
use std::os::windows::io::FromRawHandle;
use std::thread;
use std::time::{Duration, Instant};

use knightsight_protocol::Reply;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::core::w;

use crate::serve;

/// How long to wait before trying again while another program holds the pipe, such as a
/// KnightSight that is still closing.
const RETRY: Duration = Duration::from_secs(2);

/// How long the pipe may stay taken before `held` hears of it, which spares the person a warning
/// while a KnightSight that was just restarted waits for the old one to let go.
const GRACE: Duration = Duration::from_secs(10);

/// Serves one client after the other, for as long as the process runs. `held` hears with false
/// when another program has held the pipe's name for a while, so the MCP server cannot reach
/// the panel, and with true once the pipe is the panel's again.
pub fn serve_pipe(mut answer: impl FnMut(&str) -> Reply, mut held: impl FnMut(bool)) -> ! {
    let mut taken: Option<Instant> = None;
    let mut told = false;
    loop {
        let Some(pipe) = create() else {
            let since = *taken.get_or_insert_with(Instant::now);
            if !told && since.elapsed() >= GRACE {
                told = true;
                held(false);
            }
            thread::sleep(RETRY);
            continue;
        };
        taken = None;
        if told {
            told = false;
            held(true);
        }
        let Some(pipe) = connect(pipe) else { continue };
        let Ok(reader) = pipe.try_clone() else { continue };
        let _ = serve(BufReader::new(reader), pipe, &mut answer);
    }
}

// The first instance flag makes the creation fail while any other program holds the name, so
// nobody can sit in front of the panel and take its requests.
fn create() -> Option<HANDLE> {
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
    (!pipe.is_invalid()).then_some(pipe)
}

fn connect(pipe: HANDLE) -> Option<File> {
    match unsafe { ConnectNamedPipe(pipe, None) } {
        Ok(()) => Some(unsafe { File::from_raw_handle(pipe.0) }),
        Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => Some(unsafe { File::from_raw_handle(pipe.0) }),
        Err(_) => {
            let _ = unsafe { CloseHandle(pipe) };
            None
        }
    }
}
