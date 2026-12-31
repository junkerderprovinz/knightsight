//! What a program on the desk finds around it: the desk's display and bus in place of the
//! person's, and nothing of the AppImage that KnightSight itself may run from.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Ways to the person's own session.
const PERSONS: [&str; 9] = [
    "DBUS_SESSION_BUS_ADDRESS",
    "DESKTOP_STARTUP_ID",
    "GTK_USE_PORTAL",
    "NO_AT_BRIDGE",
    "SESSION_MANAGER",
    "WAYLAND_DISPLAY",
    "WAYLAND_SOCKET",
    "XAUTHORITY",
    "XDG_ACTIVATION_TOKEN",
];

/// Toolkits that would look for a Wayland compositor or leave their controls unnamed otherwise.
const DESKS: [(&str, &str); 7] = [
    ("ELECTRON_OZONE_PLATFORM_HINT", "x11"),
    ("GDK_BACKEND", "x11"),
    ("GNOME_ACCESSIBILITY", "1"),
    ("MOZ_ENABLE_WAYLAND", "0"),
    ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
    ("QT_QPA_PLATFORM", "xcb"),
    ("XDG_SESSION_TYPE", "x11"),
];

pub fn settle(command: &mut Command, display: &str, key: &Path) {
    for name in PERSONS {
        command.env_remove(name);
    }
    command.envs(DESKS).env("DISPLAY", display).env("XAUTHORITY", key);
}

/// Takes the AppImage's own libraries and files out of what a program inherits.
pub fn leave_bundle(command: &mut Command) {
    let Some(bundle) = env::var_os("APPDIR").filter(|dir| !dir.is_empty()) else { return };
    for (name, value) in env::vars_os() {
        match outside(&value, Path::new(&bundle)) {
            Some(kept) if kept.is_empty() => command.env_remove(name),
            Some(kept) => command.env(name, kept),
            None => continue,
        };
    }
    for name in ["APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(name);
    }
}

/// A list of paths without those in the bundle, or `None` where none lies there.
fn outside(value: &OsStr, bundle: &Path) -> Option<OsString> {
    let (inside, kept): (Vec<PathBuf>, Vec<PathBuf>) = env::split_paths(value).filter(|path| !path.as_os_str().is_empty()).partition(|path| path.starts_with(bundle));
    if inside.is_empty() { None } else { env::join_paths(kept).ok() }
}

/// Where a program lies in the search path.
pub fn installed(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?).map(|dir| dir.join(program)).find(|path| path.is_file())
}

/// The folder for the desk's own Firefox profile. The snap may not write to hidden folders of
/// the home folder, only to its own.
pub fn firefox_profile(home: &Path, data: Option<&Path>, snap: bool) -> PathBuf {
    if snap {
        return home.join("snap/firefox/common/knightsight-desk");
    }
    data.map_or_else(|| home.join(".local/share"), Path::to_owned).join("knightsight/desk/firefox")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_in_the_bundle_are_left_out() {
        let bundle = Path::new("/tmp/.mount_Knight");
        let left = |value: &str| outside(OsStr::new(value), bundle);
        assert_eq!(left("/tmp/.mount_Knight/usr/bin:/usr/bin:/bin"), Some("/usr/bin:/bin".into()));
        assert_eq!(left("/tmp/.mount_Knight/usr/lib:"), Some("".into()));
        assert_eq!(left("/usr/bin:/bin"), None);
        assert_eq!(left("/tmp/.mount_KnightOther/lib"), None);
    }

    #[test]
    fn firefox_keeps_its_profile_where_it_may_write() {
        let home = Path::new("/home/ada");
        assert_eq!(firefox_profile(home, None, false), Path::new("/home/ada/.local/share/knightsight/desk/firefox"));
        assert_eq!(firefox_profile(home, Some(Path::new("/data")), false), Path::new("/data/knightsight/desk/firefox"));
        assert_eq!(firefox_profile(home, Some(Path::new("/data")), true), Path::new("/home/ada/snap/firefox/common/knightsight-desk"));
    }
}
