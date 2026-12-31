use super::*;
use std::path::Path;

const SID: &str = "S-1-5-21-1004336348-1177238915-682003330-1001";

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_helper_serves_unless_told_otherwise() {
    assert_eq!(Mode::parse(args(&[])), Ok(Mode::Serve));
    assert_eq!(Mode::parse(args(&["serve"])), Ok(Mode::Serve));
}

#[test]
fn enabling_names_the_user_it_is_for() {
    assert_eq!(Mode::parse(args(&["enable", SID])), Ok(Mode::Enable(Sid::parse(SID).unwrap())));
    assert!(Mode::parse(args(&["enable"])).is_err());
    assert!(Mode::parse(args(&["enable", "S-1-5-21;(A;;GA;;;WD)"])).is_err());
    assert!(Mode::parse(args(&["enable", SID, "extra"])).is_err());
}

#[test]
fn disabling_takes_no_arguments() {
    assert_eq!(Mode::parse(args(&["disable"])), Ok(Mode::Disable));
    assert!(Mode::parse(args(&["disable", SID])).is_err());
    assert!(Mode::parse(args(&["format"])).is_err());
}

#[test]
fn the_logon_task_runs_the_helper_for_that_user_in_every_session() {
    let xml = logon_task_xml(&Sid::parse(SID).unwrap(), r"C:\Program Files\KnightSight\knightsight-desk-helper.exe");
    assert!(xml.contains(&format!("<LogonTrigger><Enabled>true</Enabled><UserId>{SID}</UserId></LogonTrigger>")));
    assert!(xml.contains(&format!("<UserId>{SID}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>")));
    assert!(xml.contains("<MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>"));
    assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
    assert!(xml.contains(r"<Command>C:\Program Files\KnightSight\knightsight-desk-helper.exe</Command><Arguments>serve</Arguments>"));
}

#[test]
fn a_helper_path_cannot_break_out_of_the_task_xml() {
    let xml = logon_task_xml(&Sid::parse(SID).unwrap(), r#"C:\a&b\<x>"q'.exe"#);
    assert!(xml.contains(r"<Command>C:\a&amp;b\&lt;x&gt;&quot;q&apos;.exe</Command>"));
}

#[test]
fn firefox_gets_its_own_profile_and_no_remote() {
    let profile = Path::new(r"C:\Users\me\AppData\Local\KnightSight\desk\firefox");
    assert_eq!(
        firefox_args(profile, "https://example.org"),
        args(&["-no-remote", "-profile", r"C:\Users\me\AppData\Local\KnightSight\desk\firefox", "https://example.org"])
    );
}

// Backslashes only part a path on Windows.
#[cfg(windows)]
#[test]
fn firefox_is_looked_for_in_the_user_install_first() {
    let found = firefox_candidates(Some(Path::new(r"C:\Users\me\AppData\Local")), Some(Path::new(r"C:\Program Files")));
    assert_eq!(
        found,
        vec![
            PathBuf::from(r"C:\Users\me\AppData\Local\Mozilla Firefox\firefox.exe"),
            PathBuf::from(r"C:\Program Files\Mozilla Firefox\firefox.exe"),
        ]
    );
    assert_eq!(firefox_candidates(None, None), Vec::<PathBuf>::new());
}

#[test]
fn a_parked_host_sits_just_past_the_right_edge_of_the_screens() {
    let screens = Rect { left: -1920, top: -200, width: 4480, height: 1640 };
    let size = Size { width: 1280, height: 800 };
    let parked = park(screens, size);
    assert_eq!(parked, Rect { left: 2560, top: 640, width: 1280, height: 800 });
    assert!(parked.left >= screens.left + screens.width as i32, "overlaps the screens");
}

const SESSION: Size = Size { width: 1280, height: 800 };
const TITLE_BAR: Size = Size { width: 6, height: 29 };

#[test]
fn a_shown_host_is_centred_with_its_title_bar_around_the_whole_session() {
    let area = Rect { left: 0, top: 0, width: 1920, height: 1032 };
    assert_eq!(fit(area, TITLE_BAR, SESSION), Rect { left: 317, top: 101, width: 1286, height: 829 });
}

#[test]
fn a_shown_host_stays_on_the_screen_it_was_asked_from() {
    let area = Rect { left: -1920, top: -200, width: 1920, height: 1032 };
    assert_eq!(fit(area, TITLE_BAR, SESSION), Rect { left: -1603, top: -99, width: 1286, height: 829 });
}

#[test]
fn a_shown_host_shrinks_in_proportion_to_stay_on_a_small_screen() {
    let low = Rect { left: 0, top: 0, width: 1366, height: 720 };
    assert_eq!(fit(low, TITLE_BAR, SESSION), Rect { left: 127, top: 0, width: 1111, height: 720 });
    let narrow = Rect { left: 0, top: 0, width: 1024, height: 768 };
    assert_eq!(fit(narrow, TITLE_BAR, SESSION), Rect { left: 0, top: 51, width: 1024, height: 665 });
}

#[test]
fn a_page_needs_a_scheme_so_it_cannot_pass_for_a_firefox_option() {
    for url in ["https://example.org", "http://localhost:5173/", "about:blank", "file:///tmp/page.html"] {
        assert!(is_url(url), "{url} refused");
    }
    for url in ["", "example.org", "-headless", "--profile", "//example.org", "1http://example.org", ":blank"] {
        assert!(!is_url(url), "{url} passed");
    }
}

#[test]
fn the_desk_firefox_keeps_drawing_off_screen_and_skips_its_welcome() {
    let prefs = firefox_prefs();
    for line in [
        r#"user_pref("widget.windows.window_occlusion_tracking.enabled", false);"#,
        r#"user_pref("browser.aboutwelcome.enabled", false);"#,
        r#"user_pref("browser.shell.checkDefaultBrowser", false);"#,
    ] {
        assert!(prefs.lines().any(|l| l == line), "missing {line}");
    }
}

#[test]
fn a_run_entry_names_its_program_quoted_or_not() {
    assert_eq!(run_program(r#""C:\Program Files\Goose\goose.exe" --tray"#).as_deref(), Some(r"c:\program files\goose\goose.exe"));
    assert_eq!(run_program(r"C:\Program Files\Sir Booh\SirBooh.EXE -minimized").as_deref(), Some(r"c:\program files\sir booh\sirbooh.exe"));
    assert_eq!(run_program(r"C:\Program Files\Tools\tray.exe").as_deref(), Some(r"c:\program files\tools\tray.exe"));
    assert_eq!(run_program(r#"rundll32.exe "C:\Windows\shell.dll",Start"#).as_deref(), Some("rundll32.exe"));
    assert_eq!(run_program("C:/Program Files/Corsair/cuepkg.exe").as_deref(), Some(r"c:\program files\corsair\cuepkg.exe"));
    assert_eq!(run_program("   "), None);
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns:desktop="d" xmlns:uap3="u3" xmlns:uap5="u5">
  <Applications>
    <Application Id="Cloud" Executable="bin\cloud.exe">
      <Extensions>
        <uap3:Extension Category="windows.appExecutionAlias" Executable="bin\cloudcmd.exe" />
        <desktop:Extension Category="windows.startupTask" Executable="bin\Start &amp; Sync.exe">
          <desktop:StartupTask TaskId="cloud.sync" Enabled="true" DisplayName="Cloud" />
        </desktop:Extension>
      </Extensions>
    </Application>
    <Application Id="Notes" Executable="Notes.exe">
      <Extensions>
        <uap5:Extension Category="windows.startupTask">
          <uap5:StartupTask TaskId="notes.start"></uap5:StartupTask>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>"#;

#[test]
fn a_store_app_names_the_program_of_its_startup_task() {
    assert_eq!(startup_task_program(MANIFEST, "cloud.sync").as_deref(), Some(r"bin\Start & Sync.exe"));
    assert_eq!(startup_task_program(&format!("\u{feff}{MANIFEST}"), "cloud.sync").as_deref(), Some(r"bin\Start & Sync.exe"));
}

#[test]
fn a_startup_task_without_a_program_starts_the_app_it_belongs_to() {
    assert_eq!(startup_task_program(MANIFEST, "notes.start").as_deref(), Some("Notes.exe"));
}

#[test]
fn a_manifest_without_the_startup_task_names_no_program() {
    assert_eq!(startup_task_program(MANIFEST, "gone"), None);
    assert_eq!(startup_task_program("<Package><Applications>", "gone"), None);
}

#[test]
fn a_sign_in_over_remote_desktop_is_told_from_the_own_desk() {
    assert!(is_remote_desktop("RDP-Tcp#12"));
    assert!(is_remote_desktop("rdp-tcp#0"));
    assert!(!is_remote_desktop("7a78855482a04fa781dc#0"));
    assert!(!is_remote_desktop(""));
}

const HELPER: u32 = 100;
const EXPLORER: u32 = 200;
const SCHEDULER: u32 = 300;

const TRAY: &str = r"C:\Program Files\Tools\tray.exe";
const POWERTOYS: &str = r"C:\Users\me\AppData\Local\PowerToys\PowerToys.exe";

fn process(pid: u32, parent: u32, started: u64, image: &str) -> Process {
    Process { pid, parent, started, image: image.to_lowercase() }
}

fn sign_in(programs: &[&str]) -> SignIn {
    let programs = programs.iter().map(|p| p.to_lowercase()).collect();
    SignIn::new(programs, HELPER, r"C:\Windows")
}

#[test]
fn a_program_from_the_sign_in_is_ended_and_others_run_on() {
    let mut sign_in = sign_in(&[r"C:\Program Files (x86)\hide.me VPN\Hide.me.exe"]);
    let running = [
        process(EXPLORER, 1, 5, r"C:\Windows\explorer.exe"),
        process(10, EXPLORER, 20, r"C:\Program Files (x86)\hide.me VPN\Hide.me.exe"),
        process(11, EXPLORER, 21, r"C:\Program Files\Mozilla Firefox\firefox.exe"),
    ];
    assert_eq!(sign_in.unwanted(&running), [10]);
}

#[test]
fn what_a_sign_in_program_starts_is_ended_after_it() {
    let mut sign_in = sign_in(&[POWERTOYS]);
    let running = [
        process(12, 11, 22, r"C:\Users\me\AppData\Local\PowerToys\PowerToys.Settings.exe"),
        process(11, 10, 21, r"C:\Users\me\AppData\Local\PowerToys\PowerToys.FancyZones.exe"),
        process(10, SCHEDULER, 20, POWERTOYS),
    ];
    assert_eq!(sign_in.unwanted(&running), [10, 11, 12]);
}

#[test]
fn a_child_that_turns_up_after_its_parent_has_gone_is_ended_too() {
    let mut sign_in = sign_in(&[r"C:\Program Files\Discord\Update.exe"]);
    assert_eq!(sign_in.unwanted(&[process(10, EXPLORER, 20, r"C:\Program Files\Discord\Update.exe")]), [10]);
    assert_eq!(sign_in.unwanted(&[process(11, 10, 21, r"C:\Program Files\Discord\app\Discord.exe")]), [11]);
}

#[test]
fn a_process_older_than_its_parent_is_not_that_parents_child() {
    let mut sign_in = sign_in(&[TRAY]);
    let running = [process(10, EXPLORER, 20, TRAY), process(11, 10, 15, r"C:\Program Files\Tools\other.exe")];
    assert_eq!(sign_in.unwanted(&running), [10]);
}

#[test]
fn a_process_id_handed_on_does_not_carry_its_fate_along() {
    let mut sign_in = sign_in(&[TRAY]);
    assert_eq!(sign_in.unwanted(&[process(10, EXPLORER, 20, TRAY)]), [10]);
    let running = [process(10, EXPLORER, 30, r"C:\Program Files\Tools\editor.exe"), process(11, 10, 31, r"C:\Program Files\Tools\preview.exe")];
    assert_eq!(sign_in.unwanted(&running), [] as [u32; 0]);
}

#[test]
fn what_the_agent_starts_runs_on_with_all_it_starts() {
    let mut sign_in = sign_in(&[r"C:\Program Files\Steam\steam.exe"]);
    let running = [
        process(10, HELPER, 20, r"C:\Program Files\Steam\launcher.exe"),
        process(11, 10, 21, r"C:\Program Files\Steam\steam.exe"),
        process(12, 11, 22, r"C:\Program Files\Steam\steamwebhelper.exe"),
    ];
    assert_eq!(sign_in.unwanted(&running), [] as [u32; 0]);
}

#[test]
fn a_program_the_agent_started_may_come_back_through_the_shell() {
    let mut sign_in = sign_in(&[POWERTOYS]);
    sign_in.wanted(&process(10, HELPER, 20, POWERTOYS));
    assert_eq!(sign_in.unwanted(&[process(11, EXPLORER, 21, POWERTOYS)]), [] as [u32; 0]);
}

#[test]
fn windows_itself_and_knightsight_are_never_ended() {
    let mut sign_in = sign_in(&[
        r"C:\Windows\System32\SecurityHealthSystray.exe",
        r"C:\Program Files\KnightSight\KnightSight.exe",
        r"C:\Users\me\AppData\Local\KnightSight\desk\knightsight-desk-helper.exe",
        TRAY,
    ]);
    let running = [
        process(10, EXPLORER, 20, r"C:\Windows\System32\SecurityHealthSystray.exe"),
        process(11, EXPLORER, 21, r"C:\Program Files\KnightSight\KnightSight.exe"),
        process(12, SCHEDULER, 22, r"C:\Users\me\AppData\Local\KnightSight\desk\knightsight-desk-helper.exe"),
        process(13, EXPLORER, 23, TRAY),
        process(14, 13, 24, r"C:\Windows\System32\conhost.exe"),
        process(15, 13, 25, r"C:\Program Files\KnightSight\KnightSight.exe"),
    ];
    assert_eq!(sign_in.unwanted(&running), [13]);
}

#[test]
fn a_vendors_tray_in_the_driver_store_does_not_count_as_windows() {
    let tray = r"C:\Windows\System32\DriverStore\FileRepository\realtekservice.inf_amd64_1\RtkAudUService64.exe";
    let mut sign_in = sign_in(&[tray]);
    assert_eq!(sign_in.unwanted(&[process(10, EXPLORER, 20, tray)]), [10]);
}

#[test]
fn a_folder_that_only_begins_like_windows_is_not_windows() {
    let tray = r"C:\WindowsTools\tray.exe";
    let mut sign_in = sign_in(&[tray]);
    assert_eq!(sign_in.unwanted(&[process(10, EXPLORER, 20, tray)]), [10]);
}
