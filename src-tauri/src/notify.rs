//! Shared desktop-notification helper.
//!
//! The Linux branch keeps `notify-send` as the primary path because
//! `tauri_plugin_notification`'s `.show()` was observed to return `Ok(())`
//! while displaying nothing under WebKitGTK (Decision 3/3a). Silent failure
//! is NOT runtime-detectable, so the branch is chosen at build time by the
//! task 6.0 empirical gate. Until a human GUI session confirms the plugin
//! displays reliably on this build's WebKitGTK, `notify-send` stays primary.
//!
//! macOS always uses the plugin (no `notify-send` there).
//!
//! Task 6.0 observation: DEFERRED — could not run `pnpm tauri dev` (no
//! display in the builder session). Conservative/non-regressive branch taken.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::Manager;

use crate::config::{Config, NotificationLevel};

#[cfg(target_os = "linux")]
pub(crate) fn escape_notify_body(body: &str) -> String {
    body.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(target_os = "linux")]
pub(crate) fn notify_send_args(title: &str, body: &str) -> Vec<std::ffi::OsString> {
    vec![
        "--app-name=nergal".into(),
        "--expire-time=4000".into(),
        "--urgency=normal".into(),
        "--".into(),
        title.into(),
        escape_notify_body(body).into(),
    ]
}

/// Fire a desktop notification. Non-fatal: failures are `tracing::warn!`-ed
/// and callers do not need to inspect the result.
pub fn send(app: &tauri::AppHandle, title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        // notify-send is the primary Linux path; the plugin is NOT used here
        // because its Ok(()) is indistinguishable from a silent no-display
        // under WebKitGTK (Decision 3a). If this build ever empirically
        // confirms the plugin displays, replace this block with the macOS
        // branch below.
        let _ = app;
        use crate::platform_spawn::SpawnReaped;
        if let Err(e) = std::process::Command::new("notify-send")
            .args(notify_send_args(title, body))
            .spawn_reaped()
        {
            tracing::warn!("notify-send failed: {e}");
        }
    }

    // macOS and Windows both use the Tauri notification plugin. The WebKitGTK
    // silent-no-display caveat (Decision 3a) is Linux-only; on macOS (Cocoa) and
    // Windows (WinRT toasts via the bundle AUMID `com.nergal.app`) the plugin
    // displays reliably.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        use tauri_plugin_notification::NotificationExt;
        if let Err(e) = app.notification().builder().title(title).body(body).show() {
            tracing::warn!("notification plugin failed: {e}");
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = app;
        tracing::warn!(
            title,
            body,
            "desktop notification not implemented on this platform"
        );
    }
}

const TRACKER_WINDOW: Duration = Duration::from_secs(300);

pub fn tracker_should_send(
    level: NotificationLevel,
    focused: Option<bool>,
    last_sent: Option<Instant>,
    now: Instant,
) -> bool {
    if level != NotificationLevel::All || focused == Some(true) {
        return false;
    }
    last_sent.is_none_or(|t| now.saturating_duration_since(t) >= TRACKER_WINDOW)
}

static TRACKER_LAST_SENT: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

/// Tracker pollers fire in bursts after a sync; the shared window keeps one
/// notification per tracker instead of one per poll.
pub fn send_tracker(app: &tauri::AppHandle, tracker: &str, title: &str, body: &str) {
    let level = Config::load_read_only().notification_level;
    let focused = app
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok());
    let now = Instant::now();
    let Ok(mut map) = TRACKER_LAST_SENT
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    else {
        tracing::warn!("tracker notification window poisoned; dropping {tracker} notification");
        return;
    };
    if !tracker_should_send(level, focused, map.get(tracker).copied(), now) {
        return;
    }
    map.insert(tracker.to_string(), now);
    drop(map);
    tracing::info!(title, ?focused, tracker, "notification sent");
    send(app, title, body);
}

#[cfg(test)]
#[path = "notify_policy_tests.rs"]
mod notify_policy_tests;

#[cfg(all(test, target_os = "linux"))]
#[path = "notify_args_tests.rs"]
mod notify_args_tests;
