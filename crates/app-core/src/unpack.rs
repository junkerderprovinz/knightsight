//! Programs the panel carries inside its own exe, written out beside the person's data so they
//! keep one path while the panel moves or updates.

use std::path::Path;
use std::{fs, io};

/// Writes `bytes` to `path` unless the file there holds them already. A copy that still runs,
/// such as the desk helper in a child session, cannot be removed but can be moved aside, and the
/// next update clears it away.
pub fn unpack(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|held| held == bytes) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let aside = path.with_extension("old");
    let _ = fs::remove_file(&aside);
    if fs::remove_file(path).is_err() && path.exists() {
        fs::rename(path, &aside)?;
    }
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use std::time::{Duration, SystemTime};

    #[test]
    fn writes_the_program_and_its_folder_when_missing() {
        let folder = Folder::new();
        let path = folder.path().join("desk").join("helper.exe");
        unpack(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn leaves_a_copy_that_matches_alone() {
        let folder = Folder::new();
        let path = folder.path().join("helper.exe");
        fs::write(&path, b"same").unwrap();
        let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        fs::File::options().write(true).open(&path).unwrap().set_modified(long_ago).unwrap();
        unpack(&path, b"same").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), long_ago);
    }

    #[test]
    fn replaces_a_copy_from_another_version() {
        let folder = Folder::new();
        let path = folder.path().join("helper.exe");
        fs::write(&path, b"old version").unwrap();
        unpack(&path, b"new version").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new version");
    }

    #[cfg(windows)]
    #[test]
    fn replaces_a_copy_that_is_still_running() {
        let folder = Folder::new();
        let path = folder.path().join("helper.exe");
        let system = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap().join("System32");
        fs::copy(system.join("PING.EXE"), &path).unwrap();
        let mut running = std::process::Command::new(&path)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let unpacked = unpack(&path, b"new version");
        let _ = running.kill();
        let _ = running.wait();
        unpacked.unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new version");
    }
}
