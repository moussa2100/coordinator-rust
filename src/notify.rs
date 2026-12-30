//! Desktop alerts for runs, and a check for whether Fleet is in front.
//!
//! Alerts use a PowerShell balloon tip. WinRT toasts need the app registered under its own
//! identity first, which this app does not do. The helper runs on its own thread, so the UI
//! never waits for it.

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::thread;

/// Why an alert is sent. Each kind has its own balloon icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlertKind {
    /// A run finished.
    Done,
    /// A run is waiting for the user's answer.
    NeedsInput,
}

/// The longest title the balloon tip takes. Longer titles are cut.
const TITLE_MAX_CHARS: usize = 60;

/// Keeps the PowerShell helper from opening a console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Shows a balloon tip for five seconds, then exits. Title, body and icon arrive as environment
/// variables, so a session name is never read as PowerShell code.
const BALLOON_SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
$icon = New-Object System.Windows.Forms.NotifyIcon; \
$icon.Icon = [System.Drawing.SystemIcons]::Application; \
$icon.Visible = $true; \
$icon.BalloonTipTitle = $env:FLEET_ALERT_TITLE; \
$icon.BalloonTipText = $env:FLEET_ALERT_BODY; \
$icon.BalloonTipIcon = $env:FLEET_ALERT_ICON; \
$icon.ShowBalloonTip(5000); \
Start-Sleep -Seconds 6; \
$icon.Dispose()";

/// Shows a desktop alert for a run. Returns at once: a helper thread starts the PowerShell
/// process. A failed start is printed in debug builds only, since release builds have no console.
pub(crate) fn alert(title: &str, body: &str, kind: AlertKind) {
    let title: String = title.chars().take(TITLE_MAX_CHARS).collect();
    let body = body.to_string();
    let icon = match kind {
        AlertKind::Done => "Info",
        AlertKind::NeedsInput => "Warning",
    };
    thread::spawn(move || {
        let result = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-STA", "-WindowStyle", "Hidden", "-Command", BALLOON_SCRIPT])
            .env("FLEET_ALERT_TITLE", title)
            .env("FLEET_ALERT_BODY", body)
            .env("FLEET_ALERT_ICON", icon)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        if let Err(e) = result {
            eprintln!("Could not show the alert: {e}");
        }
    });
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(hwnd: *mut c_void, process_id: *mut u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcessId() -> u32;
}

/// Whether one of Fleet's windows is in front. An alert about the tab the user is looking at
/// is noise, so the caller skips it.
pub(crate) fn app_focused() -> bool {
    // SAFETY: plain reads of the foreground window and the id of the process that owns it.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() {
            return false;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(foreground, &mut owner);
        owner == GetCurrentProcessId()
    }
}
