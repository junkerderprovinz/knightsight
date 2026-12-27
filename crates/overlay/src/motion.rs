//! The motion engine's lively numbers. With client-area animation off in Windows every duration
//! is zero, so a change lands at once instead of being skipped.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    pub on: bool,
}

impl Motion {
    /// Whether Windows lets programs animate, read once per process.
    pub fn of_system() -> Motion {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        Motion { on: *ON.get_or_init(allowed) }
    }

    /// Milliseconds for a control's own change, such as a colour easing over.
    pub fn control(self) -> f32 {
        if self.on { 150.0 } else { 0.0 }
    }

    /// Milliseconds for content that moves or fades in.
    pub fn content(self) -> f32 {
        if self.on { 220.0 } else { 0.0 }
    }

    /// Runs from 0 to 1 and back over `period` milliseconds, and holds at 1 without motion.
    pub fn pulse(self, millis: u64, period: u64) -> f32 {
        if !self.on {
            return 1.0;
        }
        0.5 - 0.5 * (2.0 * std::f32::consts::PI * (millis % period) as f32 / period as f32).cos()
    }
}

/// Moves `from` towards `to` by the share of `duration` that has passed.
pub fn step(from: f32, to: f32, elapsed: f32, duration: f32) -> f32 {
    if duration <= 0.0 {
        return to;
    }
    let d = elapsed / duration;
    if from < to { to.min(from + d) } else { to.max(from - d) }
}

/// Fast at first and settling at the end.
pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

#[cfg(windows)]
fn allowed() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut value = windows::core::BOOL(1);
    let read = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut value as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    read.is_err() || value.as_bool()
}

#[cfg(target_os = "linux")]
fn allowed() -> bool {
    let asked = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "enable-animations"]).output();
    !asked.is_ok_and(|out| out.stdout.starts_with(b"false"))
}

#[cfg(target_os = "macos")]
fn allowed() -> bool {
    !objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn allowed() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_moves_by_the_share_of_time_passed_and_stops_at_the_goal() {
        assert_eq!(step(0.0, 1.0, 55.0, 220.0), 0.25);
        assert_eq!(step(0.9, 1.0, 55.0, 220.0), 1.0);
        assert_eq!(step(1.0, 0.0, 110.0, 220.0), 0.5);
    }

    #[test]
    fn without_motion_a_step_lands_at_once() {
        assert_eq!(step(0.0, 1.0, 1.0, Motion { on: false }.content()), 1.0);
    }

    #[test]
    fn easing_keeps_both_ends() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!(ease(0.5) > 0.5);
    }

    #[test]
    fn the_pulse_breathes_and_holds_still_without_motion() {
        let on = Motion { on: true };
        assert!(on.pulse(0, 1400) < 0.001);
        assert!((on.pulse(700, 1400) - 1.0).abs() < 0.001);
        assert_eq!(Motion { on: false }.pulse(0, 1400), 1.0);
    }
}
