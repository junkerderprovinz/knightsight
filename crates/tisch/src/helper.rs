//! The helper binary's work: serve the pipe inside the child session, or switch the desk on or
//! off when started elevated.

use crate::setup::{Mode, is_remote_desktop};
use crate::{Error, pipe, startup, system};
use std::process::ExitCode;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

pub fn main(args: impl IntoIterator<Item = String>) -> ExitCode {
    let result = match Mode::parse(args) {
        Ok(Mode::Serve) => serve(),
        Ok(Mode::Enable(user)) => with_com(|| {
            system::set_child_sessions(true)?;
            let exe = std::env::current_exe().map_err(Error::Io)?;
            system::register_logon_task(&user, &exe)
        }),
        Ok(Mode::Disable) => with_com(|| {
            system::set_child_sessions(false)?;
            system::delete_logon_task()
        }),
        Err(_) => return ExitCode::from(2),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// The logon task fires for every session of the user, the console one included, and only
/// the child session needs a helper.
fn serve() -> Result<(), Error> {
    let session = system::own_session()?;
    if session == system::console_session() {
        return Ok(());
    }
    if !system::session_name(session).is_ok_and(|name| is_remote_desktop(&name)) {
        startup::keep_out(session);
    }
    knightsight_desk::win32::become_dpi_aware();
    pipe::serve()
}

fn with_com(work: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
    work()
}
