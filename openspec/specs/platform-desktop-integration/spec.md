# platform-desktop-integration Specification

## Purpose
TBD - created by archiving change platform-desktop. Update Purpose after archive.

## Requirements

### Requirement: Open file or URL via Tauri opener plugin

The system SHALL open files and URLs using `tauri-plugin-opener` (`opener::open_path` for filesystem paths, `opener::open_url` for URLs and custom-scheme URIs). Direct subprocess invocations of `xdg-open` and `gtk-launch` SHALL NOT appear in any non-test source file outside `migrate_legacy.rs`, with ONE documented exception: the Linux "Open log file" path (see its scenario below), where the opener plugin resolves the handler-less `.log` extension to `text/x-log` and exits without opening anything, so a `text/plain`-handler workaround is required and gated `#[cfg(target_os = "linux")]`.

The only custom address the app SHALL open for a link is an Obsidian open: scheme `obsidian`, action `open`, no user, port or path, one `vault` parameter, at most one `file` parameter, no other parameter, and an optional heading or block fragment. The app SHALL build the dispatched address again from those decoded values. It SHALL refuse every other address before any open call, a value or fragment that is not UTF-8 included, and SHALL show the notice `Link not opened`. A click on a `nergal://` link, on any other custom-scheme link or on a refused `obsidian://` link in any letter case SHALL show that notice, and so SHALL a failed `Open vault in Obsidian` in Settings. `javascript:`, `data:` and `file:` links SHALL stay without an address, and relative links SHALL stay silent. This way the app only ever asks Obsidian to open a note. If the note does not exist, Obsidian may create an empty one, as with any wikilink today.

#### Scenario: Open log file on macOS

- **WHEN** the user triggers "Open log file" from the About panel on macOS
- **THEN** the system SHALL open the log file with the OS-default text handler via the opener plugin without spawning `xdg-open` or `gtk-launch` (macOS LaunchServices resolves `.log` to a real handler)

#### Scenario: Open log file on Linux

- **WHEN** the user triggers "Open log file" from the About panel on Linux
- **THEN** the system SHALL resolve the `text/plain` default application (`xdg-mime query default text/plain`) and launch it on the log file with `gtk-launch`, because `xdg-open`/the opener plugin resolve `.log` by extension to a handler-less `text/x-log` and exit without opening anything
- **AND** when no `text/plain` handler (or `gtk-launch`) is available, the system SHALL fall back to revealing the log's containing directory with `xdg-open <dir>`, since directories always have a file-manager handler

#### Scenario: Open custom-scheme URI

- **WHEN** the app is asked to open `obsidian://open?vault=My%20Vault&file=Projects%2Ffoo`
- **THEN** it dispatches exactly that address through `opener::open_url`

#### Scenario: Links the app writes itself are accepted

- **GIVEN** `obsidian://open?vault=V`, `obsidian://open?vault=V&file=ProjectNotes`, `obsidian://open?vault=V&file=ProjectNotes#Architecture%20notes`, `obsidian://open?vault=V&file=ProjectNotes#^abc123` and `obsidian://open?vault=V&file=Projects%2Ffoo`
- **WHEN** the app is asked to open each one
- **THEN** each is dispatched unchanged

#### Scenario: Wikilinks still open from a markdown view

- **GIVEN** a vault named `V` and the text `[[ProjectNotes#Architecture]]` in a rendered markdown view
- **WHEN** the user clicks the link
- **THEN** the app is asked to open `obsidian://open?vault=V&file=ProjectNotes#Architecture`

#### Scenario: Other actions and forms are refused

- **GIVEN** each of `obsidian://new?vault=v&name=x&content=y&overwrite=true`, `OBSIDIAN://NEW?vault=v`, `obsidian://OPEN?vault=v`, `obsidian://%6Eew?vault=v`, `obsidian://open/../new?vault=v`, `obsidian:///open?vault=v`, `obsidian:new?vault=v`, `obsidian://user@open?vault=v`, `obsidian://open:1?vault=v`, `nergal://session/new?prompt=hi` and `https://example.com`
- **WHEN** the app is asked to open it
- **THEN** nothing is dispatched and the call returns an error

#### Scenario: Extra parameters and callbacks are refused

- **GIVEN** each of `obsidian://open?vault=v&file=a&x-success=https%3A%2F%2Fexample.com`, `obsidian://open?vault=v&file=a&x%2Derror=nergal%3A%2F%2Fx`, `obsidian://open?vault=v&file=a&append=true`, `obsidian://open?vault=v&vault=w`, `obsidian://open?vault=v&File=a` and `obsidian://open?file=a`
- **WHEN** the app is asked to open it
- **THEN** nothing is dispatched and the call returns an error

#### Scenario: Encoded separators stay inside the value

- **GIVEN** `OBSIDIAN://open?vault=v&file=a%26x-success%3Dfoo#&x-error=bar`
- **WHEN** the app is asked to open it
- **THEN** it dispatches `obsidian://open?vault=v&file=a%26x-success%3Dfoo#%26x-error%3Dbar`

#### Scenario: A refused link in a file shows a notice

- **GIVEN** a markdown view with the text `[docs](obsidian://new?vault=v&file=x)`
- **WHEN** the user clicks `docs` and the app refuses the address
- **THEN** an error notice `Link not opened` shows

#### Scenario: A refused custom link shows a notice

- **GIVEN** a markdown view with `[docs](nergal://session/new?prompt=hi)`, and the same with `NERGAL://x` and `irc://example.com/a`
- **WHEN** the user clicks `docs`
- **THEN** the notice `Link not opened` shows and nothing opens

#### Scenario: An uppercase Obsidian link is checked like a lowercase one

- **GIVEN** `[docs](OBSIDIAN://open?vault=V&file=a)`
- **WHEN** the user clicks `docs`
- **THEN** the app is asked to open that address and no notice shows
- **GIVEN** `[docs](Obsidian://new?vault=v)` and the app refuses it
- **THEN** the notice `Link not opened` shows

#### Scenario: Stripped and relative links stay silent

- **GIVEN** links to `javascript:alert(1)`, `data:text/html,x`, `file:///etc/hosts`, `./other.md` and `#top`
- **WHEN** the user clicks each one
- **THEN** nothing opens and no notice shows

#### Scenario: Open vault shows a notice when it fails

- **GIVEN** Settings with the vault `V` and an open call that fails
- **WHEN** the user presses `Open vault in Obsidian`
- **THEN** the notice `Link not opened` shows

#### Scenario: Values that are not UTF-8 are refused

- **GIVEN** `obsidian://open?vault=v&file=a%FF`, `obsidian://open?vault=%C3&file=a` and `obsidian://open?vault=v&file=a#%FF`
- **WHEN** the app is asked to open each one
- **THEN** nothing is dispatched and the call returns an error

### Requirement: Resolve downloads directory without a subprocess

The system SHALL resolve the user's downloads directory using `dirs::download_dir()` instead of spawning `xdg-user-dir DOWNLOAD`. When `dirs::download_dir()` returns `None` the system SHALL fall back to `$HOME/Downloads`.

#### Scenario: Downloads directory resolved on macOS

- **WHEN** the updater needs to determine the download destination on macOS
- **THEN** the system SHALL return the OS-standard downloads path (`~/Downloads` or the user-customized equivalent) without spawning any subprocess

#### Scenario: Downloads directory resolved on Linux

- **WHEN** the updater needs to determine the download destination on Linux
- **THEN** the system SHALL return the path that `dirs::download_dir()` resolves, or `$HOME/Downloads` as fallback, without spawning `xdg-user-dir`

#### Scenario: Fallback when dirs returns None

- **WHEN** `dirs::download_dir()` returns `None`
- **THEN** the system SHALL use `$HOME/Downloads` as the download destination

### Requirement: Reveal file in file manager via Tauri opener plugin

The system SHALL reveal files in the native file manager using `opener::reveal_item_in_dir` (for the downloaded-file case, whose argument is a file). The `show_items_via_dbus` function (D-Bus `org.freedesktop.FileManager1` `ShowItems`, now `#[cfg(target_os = "linux")]`) and its `xdg-open <dir>` fallback in `reveal_in_downloads` SHALL be removed. The Linux-gated `zbus` dependency under `[target.'cfg(target_os = "linux")'.dependencies]` in `Cargo.toml` SHALL be removed once confirmed unused outside the replaced call sites (note: the `keyring` crate retains its own transitive D-Bus stack on Linux).

#### Scenario: Reveal downloaded file on macOS

- **WHEN** the user clicks "Reveal in Downloads" after an update download completes on macOS
- **THEN** the system SHALL open Finder with the downloaded file highlighted, without any D-Bus call or `xdg-open` subprocess

#### Scenario: Reveal downloaded file on Linux

- **WHEN** the user clicks "Reveal in Downloads" after an update download completes on Linux
- **THEN** the system SHALL open the native file manager with the downloaded file highlighted using `opener::reveal_item_in_dir`

#### Scenario: Reveal fallback when file no longer exists

- **WHEN** `reveal_in_downloads` is called for a path that no longer exists on disk
- **THEN** the system SHALL return an error (`"downloaded file no longer exists"`) without attempting any open or reveal call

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

### Requirement: System health check reflects new platform model

The system SHALL remove `xdg-open` and `xdg-user-dir` from the `missing_binaries` health check in `check_system_health`. Neither binary is required when the opener plugin handles all open/reveal calls. `git` SHALL remain in the check (it is used directly by the version-control paths, not replaced by any plugin).

#### Scenario: Health check on macOS

- **WHEN** `check_system_health` is called on macOS where `xdg-open` is absent
- **THEN** the result SHALL NOT list `xdg-open` or `xdg-user-dir` as missing binaries
- **AND** the result SHALL still list `git` as missing if `git` is not installed

#### Scenario: Health check on Linux without xdg-utils

- **WHEN** `check_system_health` is called on a minimal Linux install without `xdg-open`
- **THEN** the result SHALL NOT list `xdg-open` as a missing binary

### Requirement: Desktop integration works on Windows via the cross-platform plugins

The open/reveal/downloads/notification/health-check surfaces SHALL function on Windows through the same `tauri-plugin-opener`, `tauri-plugin-notification`, and `dirs`-crate abstractions used on macOS, with no Windows-specific subprocess calls and no reintroduced `xdg-*`/D-Bus path. Native toast notifications and the `nergal://` deep link additionally depend on install-time registration (an AppUserModelID and a scheme registry entry) provided by the Windows installer (`windows-bundle-ci`).

#### Scenario: Open, reveal, and downloads resolve on Windows

- **WHEN** the user opens the log file or an accepted `obsidian://open` address, reveals a downloaded file, or the updater resolves the downloads directory on Windows
- **THEN** the open/URL SHALL dispatch via `tauri-plugin-opener` (`open_path`/`open_url`; `ShellExecute` honours the Windows file/scheme association), the reveal SHALL open Explorer with the file selected via `opener::reveal_item_in_dir`, and the downloads dir SHALL resolve via `dirs::download_dir()` — none spawning a subprocess or a D-Bus call

#### Scenario: Notifications display on Windows when the AUMID is registered

- **WHEN** `send_notification` (or a Linear/ClickUp assignment) fires on Windows and the app's AppUserModelID has been registered by the installer
- **THEN** the OS SHALL display a WinRT toast via `tauri-plugin-notification` (no `notify-send`), and a plugin failure SHALL flow through the non-fatal `tracing::warn!` path without panicking

#### Scenario: Health check does not require xdg binaries on Windows

- **WHEN** `check_system_health` runs on Windows
- **THEN** the result SHALL NOT list `xdg-open`/`xdg-user-dir` as missing, and `git` SHALL still be listed if absent

#### Scenario: Notification + deep-link install prerequisites are recorded

- **WHEN** the Windows bundle is produced (`windows-bundle-ci`)
- **THEN** it SHALL register the AppUserModelID (for toast notifications) and the `nergal://` scheme (for the deep link); this change documents that dependency, and the runtime code SHALL degrade gracefully (warn-and-continue) if the registration is absent

### Requirement: The app window stays on the app

On Linux the app window SHALL NOT replace the app with any other page. It SHALL allow only the app page, at the root or `index.html` of the app origin (in a dev build also of the dev server), and `about:blank`, `about:srcdoc` and `blob:` documents. Frames embedded in the app SHALL load as before. A middle click on a link in a markdown view SHALL do nothing. A load of any other page that fails SHALL NOT replace the app with an error page.

#### Scenario: Loads away from the app page are refused

- **GIVEN** the app window on the app page
- **WHEN** a load of `https://example.com/`, `tauri://localhost/other.md`, `file:///etc/hosts`, `data:text/html,x` or `nergal://session/new` targets the window itself
- **THEN** the app page stays

#### Scenario: A link that cannot be reached leaves the app

- **GIVEN** the app window on the app page
- **WHEN** a load of `https://example.invalid/page` in the window itself fails because the host does not resolve
- **THEN** the app page stays, with its state

#### Scenario: A failed load of the app page shows its error

- **GIVEN** a dev build whose dev server is `http://localhost:1420/`
- **WHEN** the load of `http://localhost:1420/` fails
- **THEN** the window shows the load error

#### Scenario: The app page and its reload are allowed

- **GIVEN** the app window
- **WHEN** it loads `tauri://localhost` or `tauri://localhost?nergal-reload=crash`
- **THEN** the load proceeds

#### Scenario: The dev server page is allowed only in a dev build

- **GIVEN** a dev server at `http://localhost:1420/`
- **WHEN** the window loads it
- **THEN** a dev build allows the load and a release build refuses it

#### Scenario: Embedded frames keep loading

- **GIVEN** a frame inside the app
- **WHEN** it loads `https://example.com/`, `http://localhost:3000/page` or an inline document
- **THEN** the load proceeds

#### Scenario: A middle click on a link does nothing

- **GIVEN** a markdown view with a link to `https://example.com`, `./other.md`, `nergal://x` or `obsidian://open?vault=V`
- **WHEN** the user middle-clicks it
- **THEN** the default action is prevented and nothing opens

### Requirement: Detached docker-compose stop

The system SHALL spawn the docker-compose stop command detached, so it outlives the GUI process. On Unix it SHALL use `setsid`. On Windows it SHALL use `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`.

#### Scenario: App close stops only the compose projects of its folders

- **GIVEN** a workspace folder `/srv/repo` and two running compose projects: `demo` under `/srv/repo` and `other` under `/srv/elsewhere`
- **WHEN** the app closes
- **THEN** exactly one stop SHALL run, for `demo`

#### Scenario: Docker-compose stop completes after Nergal exits on Windows

- **WHEN** Nergal is quitting on Windows and a docker-compose stop is dispatched
- **THEN** the stop command SHALL be spawned detached so it stops every service although Nergal exits mid-stop

#### Scenario: Unix docker stop stays detached

- **WHEN** the docker-compose stop is spawned on Linux or macOS
- **THEN** it SHALL run in its own session through `setsid`
