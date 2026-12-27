## ADDED Requirements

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

## MODIFIED Requirements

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
