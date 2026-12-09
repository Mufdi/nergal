## MODIFIED Requirements

### Requirement: Desktop notifications via Tauri notification plugin

The system SHALL send desktop notifications through a single shared helper. The three existing `notify-send` call sites (general `send_notification` in `commands.rs`, Linear assignment in `linear/mod.rs`, ClickUp assignment in `clickup/poller.rs`) SHALL route through this helper and SHALL NOT spawn `notify-send` directly.

On **macOS** the helper SHALL use `tauri_plugin_notification::NotificationExt::notification().show()` exclusively; no `notify-send` invocation SHALL appear.

On **Linux** the helper's implementation SHALL be chosen from an empirical verification of whether the plugin's `.show()` actually displays a notification on the supported WebKitGTK build (the historical regression was a *silent* failure — `.show()` returned `Ok(())` while displaying nothing, which is not detectable at runtime):
- If the plugin is verified to display, the helper SHALL use the plugin and no `notify-send` SHALL remain.
- If the plugin still fails silently, the helper SHALL use a `#[cfg(target_os = "linux")]`-gated `notify-send` spawn as the primary Linux path (the prior behavior), and the plugin SHALL NOT be relied upon on Linux.

A runtime `Ok`/`Err` toggle SHALL NOT be used as the silent-failure guard. Any residual `notify-send` SHALL exist only inside the gated helper, never at the three call sites.

#### Scenario: General notification on macOS

- **WHEN** `send_notification` is called with a title and body on macOS
- **THEN** the OS SHALL display a native notification via the notification plugin without spawning `notify-send`

#### Scenario: General notification on Linux

- **WHEN** `send_notification` is called with a title and body on Linux
- **THEN** the OS SHALL display a native notification via the shared helper (mechanism — plugin or gated `notify-send` — per the empirical-verification scenario)

#### Scenario: Linear assignment notification

- **WHEN** the Linear poller detects a new issue assigned to the user
- **THEN** the system SHALL emit a desktop notification titled "Linear" through the shared helper only when `notification_level` is `all` and the Nergal window is unfocused (see desktop-notification-policy) (and still emit the `linear:assigned` Tauri event for the in-app toast)

#### Scenario: ClickUp assignment notification

- **WHEN** the ClickUp poller detects a new task assigned to the user
- **THEN** the system SHALL emit a desktop notification through the shared helper only when `notification_level` is `all` and the Nergal window is unfocused (see desktop-notification-policy) (and still emit the `clickup:changed` Tauri event for the in-app toast)

#### Scenario: Notification plugin failure is non-fatal

- **WHEN** the notification plugin call fails (e.g., permission denied on macOS Sandbox)
- **THEN** the system SHALL log a warning at `tracing::warn!` level and continue; it SHALL NOT panic or return an error to the caller

#### Scenario: Linux helper implementation chosen by empirical verification

- **WHEN** the Linux notification path is implemented and the plugin's `.show()` has been verified against the supported WebKitGTK build
- **THEN** if the plugin was observed to display, the helper SHALL use the plugin and retain no `notify-send`
- **AND** if the plugin was observed to fail silently, the helper SHALL use a `#[cfg(target_os = "linux")]`-gated `notify-send` spawn as the primary Linux path
- **AND** the three notification call sites SHALL NOT spawn `notify-send` directly (any residual `notify-send` lives only inside the gated helper)

#### Scenario: macOS notification permission

- **WHEN** notifications are first used on macOS and permission has not yet been granted or denied
- **THEN** the system SHALL request notification permission via the plugin (`request_permission`)
- **AND** a denied permission SHALL flow through the non-fatal warn path without panicking or erroring to the caller
