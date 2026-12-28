# live-preview-browser Specification

## Purpose
TBD - created by archiving change live-preview-browser. Update Purpose after archive.

## Requirements

### Requirement: Browser tab as singleton tool panel
The right panel SHALL support a `"browser"` tab type categorized as a `tool` panel. Only one browser instance SHALL be active per session.

#### Scenario: Open browser via command palette
- **WHEN** user invokes Cmd+K and selects "Open browser"
- **THEN** a singleton `"browser"` tab SHALL open in the right panel for the active session
- **AND** invoking the same action again SHALL focus the existing tab, not create a duplicate

#### Scenario: Browser is session-scoped
- **WHEN** user has a browser tab open in session A and switches to session B
- **THEN** the browser URL and history of session A SHALL persist in atoms
- **AND** session B SHALL show its own browser state (or none if not opened)

#### Scenario: Browser closes when session ends
- **WHEN** user closes a session
- **THEN** the browser atoms (URL, history, mode) for that session SHALL be cleared

### Requirement: Dual-mode rendering (dock + floating)
The browser SHALL support two coexisting modes: persistent panel in the right dock, and floating popup. Mode-switch SHALL preserve URL, history, and page runtime state. The child webview SHALL NOT be destroyed or reloaded by a mode switch; only its bounds change.

#### Scenario: Switch from dock to floating
- **WHEN** browser is rendered in dock mode and user clicks the mode-switch button
- **THEN** the chrome SHALL change to FloatingPanel with `panelId="browser-v4"`
- **AND** the page runtime state (scroll position, form data, SPA in-memory state) SHALL persist because the same child webview is moved to the floating slot, not recreated
- **AND** the current URL and history SHALL persist

#### Scenario: Floating geometry persists
- **WHEN** user resizes or drags the floating browser
- **THEN** the geometry SHALL persist via SQLite keyed by `panelId="browser-v4"` (no schema migration)
- **AND** reopening the floating browser in a new session SHALL restore the last geometry

#### Scenario: Dock placeholder when in floating mode
- **WHEN** browser mode is `"floating"` and user has the browser tab active in the dock
- **THEN** the dock slot SHALL render a placeholder card "Browser is in floating mode"
- **AND** SHALL show a "Return to dock" button that switches mode back

### Requirement: Page content rendering
The browser content SHALL be rendered by a raw `webkit2gtk::WebView` that Nergal builds and places (a "child webview" in this spec), one per non-blank tab, on Linux. A tab whose URL is blank (`about:blank` or empty) SHALL render the React blank homepage and SHALL NOT own a child webview. On every other target, and for any tab whose child webview cannot be created, the browser SHALL render the content in an `<iframe>` with restrictive sandbox attributes (the fallback). The `<iframe>` fallback SHALL keep `sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"` and SHALL NOT have `allow-top-navigation` or `allow-pointer-lock`.

#### Scenario: Linux tab renders in a child webview
- **GIVEN** the app runs on Linux and the active session has a tab with URL `https://github.com/login`
- **WHEN** the browser panel becomes visible
- **THEN** the backend SHALL own one child webview labeled `browser-<tab id>` for that tab
- **AND** the panel SHALL NOT render an `<iframe>` for that tab

#### Scenario: Blank tab owns no webview
- **WHEN** a tab has URL `about:blank`
- **THEN** the panel SHALL render the blank homepage and the backend SHALL hold no child webview for that tab

#### Scenario: Non-Linux target uses the iframe
- **GIVEN** the backend reports `browser_webview_supported` as `false` (any target other than Linux)
- **WHEN** a tab has URL `http://localhost:5173`
- **THEN** the panel SHALL render an `<iframe>` with `sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"` and no `allow-top-navigation`

#### Scenario: Color scheme toggle follows the render path
- **GIVEN** a tab renders in a child webview
- **THEN** the Sun and Moon toggle SHALL be hidden for that tab and the page SHALL use the desktop color scheme
- **AND** for a tab in the iframe fallback the toggle SHALL work as today

#### Scenario: Child creation failure falls back to the iframe
- **GIVEN** the backend returns an error from `browser_webview_open` for tab `bt-1`
- **WHEN** the panel handles the error
- **THEN** tab `bt-1` SHALL render in an `<iframe>` for the rest of its life
- **AND** the toolbar SHALL show one inline notice "Browser engine unavailable for this tab, using the basic view"
- **AND** other tabs SHALL keep using child webviews

#### Scenario: Iframe sandbox attributes are restrictive but functional
- **WHEN** the panel renders the `<iframe>` fallback
- **THEN** the iframe SHALL have `sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"`
- **AND** SHALL NOT have `allow-top-navigation` or `allow-pointer-lock`

#### Scenario: React modals render above iframe
- **GIVEN** the active tab renders in the `<iframe>` fallback
- **WHEN** user opens the command palette (Cmd+K) or any other React modal
- **THEN** the modal SHALL render above the iframe (DOM-natural z-order)
- **AND** for a tab in a child webview the page SHALL be hidden while the modal intersects it (see "React overlays hide the page")

#### Scenario: nergal shortcuts continue to function
- **GIVEN** the active tab renders in the `<iframe>` fallback
- **WHEN** user presses Cmd+K, alt+left/right, or ctrl+shift+0
- **THEN** the shortcuts SHALL behave as in any other tab (the iframe SHALL NOT capture global focus)
- **AND** for a tab in a child webview the shortcuts SHALL work through the key filter, with no OS-level registration (see "Nergal shortcuts work while a native page widget has focus")

#### Scenario: Child cannot navigate to the app origin
- **GIVEN** the dev build serves the UI at `http://localhost:1420` and the packaged build serves it from the `tauri` protocol only
- **WHEN** a child webview is asked to navigate to `http://localhost:1420/index.html`, `tauri://localhost/`, or to a URL under either, by the URL bar, a link or a redirect
- **THEN** the navigation SHALL be refused and the child SHALL stay on its current page
- **AND** in a dev build the blank homepage port chips SHALL NOT offer the dev-server port of the app itself

#### Scenario: Packaged build allows port 1420
- **GIVEN** a packaged build (not dev) and another project's dev server on `http://localhost:1420`
- **WHEN** the user opens that URL in a tab
- **THEN** the page SHALL load and the port chip SHALL be offered

### Requirement: URL bar with navigation controls
The browser toolbar SHALL provide URL bar, back, forward, reload, and mode-switch controls. Input with no scheme SHALL get `https://`, except a bare port and a loopback, `.localhost` or private-network (10/8, 172.16/12, 192.168/16) host, which SHALL get `http://`. URL navigation SHALL be validated against an allowed-scheme list via the backend before the page is navigated. The same list SHALL apply to every navigation the page starts itself (link clicks, redirects, `location` changes), enforced in the backend before the navigation begins.

#### Scenario: Navigate via URL bar
- **WHEN** user types a URL with `http://` or `https://` scheme in the URL bar and presses Enter
- **THEN** the frontend SHALL invoke `browser_validate_url` to verify the scheme
- **AND** on success, SHALL navigate the tab's page to the canonical URL through the backend command and nothing else
- **AND** `BrowserTab.url` SHALL change only when the backend reports the new URL in `browser:page-event`, so the page event and the navigation cannot loop

#### Scenario: A bare host opens over https
- **WHEN** the user types a URL with no scheme in the URL bar and presses Enter
- **THEN** `github.com` SHALL navigate to `https://github.com` and `example.com/docs?q=1` to `https://example.com/docs?q=1`
- **AND** `5173` and `:5173` SHALL navigate to `http://localhost:5173`, `localhost:5173` to `http://localhost:5173`, `127.0.0.1:8765` to `http://127.0.0.1:8765`, `[::1]:8080` to `http://[::1]:8080`, `app.localhost:3000` to `http://app.localhost:3000` and `192.168.1.20:3000` to `http://192.168.1.20:3000`
- **AND** `http://example.com` SHALL stay `http://example.com`

#### Scenario: Reject disallowed schemes
- **WHEN** user types a URL with scheme `file://`, `javascript:`, `data:`, `chrome://`, or `about:` (other than `about:blank`)
- **THEN** the backend `browser_validate_url` SHALL return an error
- **AND** the page SHALL NOT navigate
- **AND** the URL bar SHALL show a non-blocking error indicator

#### Scenario: Page-initiated navigation to a blocked scheme
- **GIVEN** the page in tab `bt-1` contains a link to `file:///etc/hosts`
- **WHEN** the user clicks that link
- **THEN** the backend SHALL cancel the navigation and the page SHALL stay on its current URL

#### Scenario: Subframe documents still load
- **GIVEN** a page embeds an `<iframe srcdoc="<p>hi</p>">` and an iframe whose source is a `blob:` URL
- **WHEN** the page loads
- **THEN** both frames SHALL render, because the navigation filter allows `about:srcdoc`, `blob:` and `data:` in subframes while still denying `file:`, `javascript:`, `chrome:`, `ftp:` and every other scheme

#### Scenario: The main frame refuses data and blob documents
- **GIVEN** a page on `https://a.test/`
- **WHEN** the page navigates its main frame to `data:text/html,fake-login` or to a `blob:` URL
- **THEN** the backend SHALL cancel the navigation and the page SHALL stay on its current URL
- **AND** the generated crash page, which Nergal itself loads, SHALL still load in the main frame

#### Scenario: Single-page navigation updates the URL bar and history
- **GIVEN** the page in tab `bt-1` is a React app at `http://localhost:5173/`
- **WHEN** the app calls `history.pushState(null, "", "/settings")` with no document load
- **THEN** the URL bar and `BrowserTab.url` SHALL read `http://localhost:5173/settings` and the back button SHALL be enabled

#### Scenario: Page-initiated navigation updates the URL bar
- **GIVEN** the page in tab `bt-1` is `https://example.com/a`
- **WHEN** the user clicks a link to `https://example.com/b` and the load finishes
- **THEN** the URL bar and `BrowserTab.url` SHALL read `https://example.com/b`
- **AND** the back button SHALL be enabled

#### Scenario: Back/forward navigate history
- **GIVEN** the tab's page has a previous history entry
- **WHEN** user clicks back
- **THEN** the page SHALL navigate to the previous entry using the engine's own history
- **AND** the forward button SHALL become enabled

#### Scenario: Reload current page
- **WHEN** user clicks the reload button
- **THEN** the page SHALL re-fetch the current URL
- **AND** a hard reload SHALL bypass the HTTP cache

#### Scenario: Link that opens a new window
- **WHEN** a page link with `target="_blank"` to `https://example.com/new` is clicked
- **THEN** the backend SHALL deny the native window
- **AND** the panel SHALL open `https://example.com/new` in a new Nergal tab

### Requirement: Localhost port auto-detection
The backend SHALL run a port scanner that probes a predefined list of localhost ports every 3 seconds and emits state-change events to the frontend. Port presence SHALL apply hysteresis to avoid chip flicker.

#### Scenario: New port detected (single-scan add)
- **WHEN** a new localhost port becomes reachable via TCP connect on one scan
- **THEN** the backend SHALL emit `localhost:ports-changed` with the updated active list
- **AND** the StatusBar SHALL render a chip for that port

#### Scenario: Port flap absorbed (hysteresis)
- **WHEN** a previously active port stops responding for ONE scan only and resumes on the next
- **THEN** the port SHALL remain visible without flicker
- **AND** no `localhost:ports-changed` event SHALL be emitted for transient unavailability

#### Scenario: Port becomes truly unreachable (two-scan remove)
- **WHEN** a previously active port stops responding for TWO consecutive scans (~6 seconds total)
- **THEN** the backend SHALL emit `localhost:ports-changed` with the port removed
- **AND** the StatusBar chip SHALL disappear

#### Scenario: Click port chip opens browser
- **WHEN** user clicks a localhost port chip in the StatusBar
- **THEN** the browser tab SHALL open (or focus if already open) in dock mode
- **AND** SHALL navigate to `http://localhost:<port>`

### Requirement: Cmd+L focuses URL bar
The browser SHALL expose a keyboard shortcut to focus the URL bar when the browser is **visible** in either dock mode (active tab) OR floating mode (window open).

#### Scenario: Cmd+L focuses URL bar when browser tab is active in dock
- **WHEN** the browser tab is the active tab in the right panel and user presses Cmd+L (Ctrl+L on Linux)
- **THEN** the dock browser's URL bar input SHALL receive focus
- **AND** the current URL text SHALL be selected for easy replacement

#### Scenario: Cmd+L focuses URL bar when floating browser is open
- **WHEN** the floating browser window is open (regardless of which dock tab is active) and user presses Cmd+L
- **THEN** the floating browser's URL bar input SHALL receive focus
- **AND** the current URL text SHALL be selected

#### Scenario: Cmd+L is no-op when no browser is visible
- **WHEN** no browser is visible (no browser tab active in dock AND floating browser closed)
- **THEN** Cmd+L SHALL NOT trigger any browser-related action
- **AND** other panels' shortcuts SHALL behave as before

### Requirement: No new Tauri capabilities
The change SHALL NOT add any permission to `src-tauri/capabilities/default.json`. The child webview SHALL have its own label, SHALL match no capability, and SHALL NOT be listed in any `remote` URL scope. The existing capability SHALL be scoped to the main webview by label, so a webview created later inside the main window does not inherit it for plugin commands. Because a request from a local origin skips the ACL for app commands when the app has no ACL manifest, a child webview SHALL also be unable to load the app origin (the `tauri` protocol always, the `devUrl` origin in dev builds); other local pages such as `http://localhost:5173` still load.

#### Scenario: capabilities file unchanged
- **WHEN** the change is implemented and reviewed
- **THEN** the set of permissions in `src-tauri/capabilities/default.json` SHALL equal its pre-change set
- **AND** the only edit SHALL be the scope key (`windows: ["main"]` becomes `webviews: ["main"]`)

#### Scenario: capabilities grant nothing to browser labels
- **WHEN** the capability files are parsed
- **THEN** no capability SHALL contain a `remote` key
- **AND** every capability SHALL scope by `webviews` containing only `"main"` and SHALL NOT scope by `windows`
- **AND** the set of permissions SHALL equal the set before this change

#### Scenario: plugin command from a browser label is denied even with a local origin
- **GIVEN** the capability set and the page of tab `bt-1`, which is a raw WebKit view with no Tauri label
- **WHEN** the runtime resolves the plugin command `plugin:app|version` for a webview labeled `browser-bt-1` with a request URL of the app origin
- **THEN** no capability SHALL match that label, the runtime SHALL deny it, and the same call from the webview labeled `main` SHALL be allowed

#### Scenario: app command from a local origin shows the hole the navigation filter closes
- **GIVEN** a webview labeled `browser-bt-1` in the mock runtime and a request URL of the app origin
- **WHEN** it invokes the app command `browser_validate_url`
- **THEN** the runtime allows it today (no app ACL manifest), which is why the navigation filter above refuses the app origin for every page

### Requirement: Ctrl+Shift+0 on the page toggles dock and floating
`Ctrl+Shift+0` pressed while a browser page has keyboard focus SHALL toggle the browser between the dock and floating modes. Pressed while focus is in the browser panel chrome (URL bar, tab strip, toolbar), the chord SHALL do nothing, because no global panel-expand shortcut exists. The panel SHALL push the new slot rectangle to the backend after every layout change, because a child webview does not follow CSS layout.

#### Scenario: Window resize moves the child
- **GIVEN** a visible child webview at slot rectangle `{x:600, y:80, w:500, h:700}`
- **WHEN** the window shrinks so the slot becomes `{x:400, y:80, w:380, h:700}`
- **THEN** the backend SHALL receive that rectangle and the child webview viewport SHALL be 380 by 700

#### Scenario: Ctrl+Shift+0 on the page moves it to the floating slot
- **GIVEN** a browser tab in the dock whose page has keyboard focus
- **WHEN** the user presses `Ctrl+Shift+0`
- **THEN** the browser SHALL switch to floating mode
- **AND** within one animation frame after the floating slot rectangle settles, the backend SHALL receive that rectangle and the child webview SHALL cover exactly the slot
- **AND** pressing `Ctrl+Shift+0` again on the page SHALL return the page to the dock slot

#### Scenario: Ctrl+Shift+0 in the toolbar does nothing
- **GIVEN** a browser tab in the dock with keyboard focus on the URL bar
- **WHEN** the user presses `Ctrl+Shift+0`
- **THEN** the browser mode SHALL stay dock and the slot rectangle SHALL not change

### Requirement: Child webview lifecycle
The backend SHALL create a child webview for a tab on `browser_webview_open`, and SHALL close it when the tab closes, when the session closes, or when the app exits.

#### Scenario: Closing a tab closes its webview
- **GIVEN** tab `bt-1` owns a child webview
- **WHEN** the user closes tab `bt-1`
- **THEN** the backend SHALL close that webview and the registry SHALL hold no entry for `bt-1`

#### Scenario: Closing a session closes all its webviews
- **GIVEN** session `s1` has tabs `bt-1` and `bt-2` with child webviews
- **WHEN** session `s1` is closed
- **THEN** both child webviews SHALL be closed

#### Scenario: Pages keep state across session switches
- **GIVEN** session `s1` has a form half filled in a child webview
- **WHEN** the user switches to session `s2` and back to `s1`
- **THEN** the form SHALL still hold the typed values

### Requirement: Profile directory per workspace
Each child webview SHALL use the profile directory `dirs::data_dir()/nergal/browser-profiles/<workspace id>`, one per workspace. Cookies, local storage and cache of that profile SHALL NOT be visible to the main Nergal webview or to another workspace's profile. The backend SHALL derive the workspace id from the session id through the database, SHALL NOT accept it from the frontend, and SHALL accept it only when it contains letters, digits, `-` and `_`. The backend SHALL create `browser-profiles/` and each profile directory with mode `0700`, tightening an existing looser directory, so another system user cannot read the cookies.

#### Scenario: Profile directories are private
- **WHEN** the backend creates the profile `D/browser-profiles/ws-7f3a`, or finds it with mode `0755`
- **THEN** `D/browser-profiles` and the profile directory SHALL have mode `0700`

#### Scenario: Profile directory per workspace
- **GIVEN** workspace id `ws-7f3a` and the data directory `D` = `dirs::data_dir()/nergal`
- **WHEN** the backend opens a child webview for a tab of that workspace
- **THEN** the child SHALL use the profile directory `D/browser-profiles/ws-7f3a`

#### Scenario: Storage does not leak across profiles
- **GIVEN** a page in workspace `ws-a` sets `localStorage.k = "1"` on `http://127.0.0.1:8765`
- **WHEN** a page in workspace `ws-b` reads `localStorage.k` on the same origin
- **THEN** it SHALL read `null`

#### Scenario: Path traversal in a workspace id is refused
- **GIVEN** the database holds workspace id `../../etc` for session `s9`
- **WHEN** `browser_webview_open` runs for session `s9`
- **THEN** it SHALL return an error and SHALL NOT create a directory

#### Scenario: Workspace comes from the session
- **GIVEN** session `s1` belongs to workspace `ws-7f3a`
- **WHEN** the frontend calls `browser_webview_open` for session `s1`
- **THEN** the profile SHALL be `browser-profiles/ws-7f3a` regardless of any other value the frontend sends

#### Scenario: Missing data directory fails the open
- **GIVEN** `dirs::data_dir()` returns `None`
- **WHEN** `browser_webview_open` runs
- **THEN** it SHALL return an error and SHALL NOT use a relative path

### Requirement: Browser profiles are out of reach of the agent file tools
The profile root SHALL be a path inside a protected root of `ctl/confine.rs` (`dirs::data_dir()/nergal`), derived from the same value as `ConfinementDirs::from_process().data_dir`. The ctl file commands SHALL refuse every read and write under the profile root.

#### Scenario: Profile root is a protected path
- **GIVEN** data directory `D` and profile `D/browser-profiles/ws-7f3a`
- **WHEN** `protected_roots_from` is computed for `D`
- **THEN** the profile directory SHALL start with one of the protected roots

#### Scenario: File tools refuse a profile file
- **GIVEN** a profile directory `D/browser-profiles/ws-7f3a` containing `cookies.sqlite`
- **WHEN** `resolve_confined_with` resolves that file for read or write from a workspace root that contains `D`
- **THEN** it SHALL return `path_denied`

### Requirement: Webview operations are ordered, idempotent and cleaned up
The backend SHALL keep one registry entry per tab, created before the webview exists, holding the desired state (rectangle and visibility together), the URL to load, the current URL tracked from the page, and a state (`Pending`, `Live`, `Dormant`, `Closing`). The frontend SHALL send the complete desired state (`browser_webview_set_state {tab_id, rect, visible, seq}`) on every change, with one sequence number per tab, and the backend SHALL ignore a state older than the last applied. A state for a tab that has no entry yet (it overtook `open`) SHALL be stored as the desired state of a placeholder entry that `open` later fills without discarding a newer state. Actions are not state and SHALL NOT be filtered by sequence: `navigate`, `history`, `close`, `close_session` and `close_all` always apply. After a webview is created, the backend SHALL apply the latest desired state from the registry, not the state it received when `open` started. `browser_webview_open` for a tab that already has an entry SHALL succeed without creating a second webview. `navigate` on a `Pending` entry SHALL replace the URL that creation will load. A close that lands on a `Pending` entry SHALL mark it `Closing`, and the creation step SHALL close the new webview when it finishes. Every `close_all` SHALL bump a registry epoch, and an `open` that started before it SHALL close its own webview and report `superseded`. The frontend SHALL await `close_all` at startup before its first `open`. Closing a webview SHALL be triggered only by the store's close-tab action (and by session close); unmounting the browser host or its slot, which happens on every session switch, SHALL only hide the children. A web-process crash reload SHALL back off: at most 3 reloads per 60 seconds per child, after which the backend SHALL load a generated page that says the page crashed and to reload from the toolbar. While that page is shown, the event and the URL bar SHALL keep the original URL, and the toolbar reload SHALL navigate to the original URL. The backend SHALL keep at most 12 live child webviews; opening one more SHALL close the least recently shown hidden child and mark it `Dormant`, and showing a `Dormant` tab SHALL recreate its webview at the current URL tracked from the page (checked with the navigation filter, not `validate_url`). The registry lock SHALL never be held across a dispatch to the main thread or a blocking engine call.

#### Scenario: Older state is ignored
- **GIVEN** the backend applied state with sequence 7 for tab `bt-1`
- **WHEN** state with sequence 6 arrives afterwards
- **THEN** the applied rectangle and visibility SHALL stay those of sequence 7

#### Scenario: Rectangle and visibility arrive together
- **GIVEN** the frontend sends sequence 6 `{rect:R2, visible:true}` and then sequence 7 `{rect:R2, visible:true}` in one frame
- **WHEN** sequence 7 reaches the backend first
- **THEN** the child SHALL use `R2` and sequence 6 SHALL be dropped without losing the rectangle

#### Scenario: Navigate is not filtered
- **GIVEN** state sequence 9 was applied for `bt-1`
- **WHEN** `navigate` to `https://example.com/` arrives after a later state sequence 10
- **THEN** the navigation SHALL run

#### Scenario: Navigate while pending
- **GIVEN** `open` for `bt-1` with URL `https://a.test/` is creating the webview
- **WHEN** `navigate` to `https://b.test/` arrives
- **THEN** the webview SHALL load `https://b.test/` once created

#### Scenario: Hide requested while the child is being created
- **GIVEN** `browser_webview_open` for `bt-1` is running
- **WHEN** state `{visible:false}` arrives before creation finishes
- **THEN** after creation the child SHALL be hidden and unfocused

#### Scenario: Close while pending leaves no orphan
- **GIVEN** `open` for `bt-1` is creating the webview
- **WHEN** `close {tab_id:"bt-1"}` arrives
- **THEN** after creation the new webview SHALL be closed and the registry SHALL hold no entry for `bt-1`

#### Scenario: close_all against an open in progress
- **GIVEN** `open` for `bt-1` started before `close_all`
- **WHEN** the open finishes
- **THEN** it SHALL close its own webview and report `superseded`, and `close_all` SHALL leave no live child

#### Scenario: Set state before open arrives
- **GIVEN** `browser_webview_set_state` for `bt-1` reaches the backend before `browser_webview_open`
- **WHEN** `open` then completes
- **THEN** the child SHALL end at the rectangle and visibility of that state

#### Scenario: Open twice
- **WHEN** `browser_webview_open` runs twice for `bt-1` (React StrictMode runs effects twice in development)
- **THEN** one child webview SHALL exist and the second call SHALL return success

#### Scenario: Frontend reload leaves no orphans
- **GIVEN** child webviews exist for tabs `bt-1` and `bt-2`
- **WHEN** the main webview reloads
- **THEN** the frontend SHALL call `browser_webview_close_all` on start, await it, and the registry SHALL be empty before the first `open`

#### Scenario: Crash loop is bounded
- **WHEN** a child web process terminates 4 times within 60 seconds
- **THEN** the backend SHALL reload it 3 times and the fourth time SHALL load the generated crash page
- **AND** pressing reload SHALL navigate to the URL the page had before the crash

#### Scenario: Live webview cap
- **GIVEN** 12 live child webviews and tab `bt-13` becomes visible for the first time
- **WHEN** the backend opens it
- **THEN** the least recently shown hidden child SHALL be closed and marked `Dormant`
- **AND** showing that tab later SHALL recreate its webview at the URL the page had navigated to, not the URL it was opened with

### Requirement: The undecorated window keeps resizing from its edges
The main window has no decorations. Nergal enables the `tauri` `unstable` feature, so tauri attaches no edge-resize handler to the main webview, and tauri's own handler would panic on a host wrapped in a `GtkOverlay`. Nergal SHALL attach its own handler to the host: a primary press in the edge band starts a window resize drag, only when the window is undecorated, resizable, not maximized and not fullscreen, and the window SHALL resize from its edges whether a browser page exists or not.

#### Scenario: Drag the right edge
- **GIVEN** the app runs with a child webview present or not
- **WHEN** the user presses the primary button on the right window edge and drags 100 pixels left
- **THEN** the window width SHALL shrink by 100 pixels

#### Scenario: No panic on press
- **WHEN** the user clicks anywhere in the host webview
- **THEN** no handler SHALL panic, even though the host is inside a `GtkOverlay`, and `unstable` SHALL stay in the `tauri` entry of `[dependencies]`

### Requirement: A browser page has no Tauri IPC
Each browser page SHALL render in a raw `webkit2gtk::WebView` that Nergal builds and places. Nergal SHALL NOT create a page with `Window::add_child`, `WebviewBuilder` or `WebviewWindowBuilder`, because tauri injects its IPC into every webview it builds and a page could then read app-global channel data.

#### Scenario: A page gets no Tauri IPC
- **GIVEN** a page open in a browser tab
- **WHEN** its script reads `window.__TAURI_INTERNALS__`
- **THEN** the value SHALL be `undefined`
- **AND** a request from the page to the `ipc://` scheme SHALL NOT be served

#### Scenario: Browser sources never use a Tauri webview builder
- **GIVEN** the non-test sources of `src-tauri/src/browser_webview/`, which are the files that do not end in `_tests.rs`
- **WHEN** the guard test in `no_tauri_ipc_tests.rs` scans them
- **THEN** the test SHALL fail if any file contains `add_child`, `WebviewBuilder` or `WebviewWindowBuilder`
- **AND** the test SHALL pass on the current sources

### Requirement: Bounds pushed from React and applied on the main thread
The panel SHALL push, inside the complete desired state, the rectangle of the active page slot element (not the dock or floating container that also holds the tab strip and toolbar), as `x`, `y`, `w`, `h` in CSS pixels relative to the window content, to the backend whenever it changes. The backend SHALL clamp the rectangle to the window, SHALL treat a rectangle with width or height under 2 pixels as "hide", and SHALL apply the position and size to the native widget on the main thread. On Linux the backend SHALL position each child with a `GtkOverlay` and `GtkFixed` layout, because the runtime ignores child bounds there. The host webview SHALL be wrapped in the overlay once at startup, and a child SHALL be created and placed in one main-thread step, so the host never shows a half-height intermediate layout. Closing a tab SHALL remove its `GtkFixed`, and a hidden child SHALL NOT leave a Fixed that captures clicks.

#### Scenario: Rectangle is clamped to the window
- **GIVEN** a window content size of 1000 by 700
- **WHEN** the panel pushes `{x:900, y:50, w:300, h:900}`
- **THEN** the applied rectangle SHALL be `{x:900, y:50, w:100, h:650}`

#### Scenario: Collapsed slot hides the child
- **WHEN** the panel pushes the rectangle `{x:600, y:80, w:0, h:700}` (right panel collapsed)
- **THEN** the child webview SHALL be hidden and its page SHALL stay loaded

#### Scenario: Inactive tabs are hidden
- **GIVEN** tabs `bt-1` (active) and `bt-2` with child webviews
- **WHEN** the panel applies visibility
- **THEN** only `bt-1` SHALL be visible

#### Scenario: Browser not shown hides every child
- **GIVEN** the right panel shows the Git panel instead of the browser and mode is `dock`
- **WHEN** the panel applies visibility
- **THEN** every child webview of every session SHALL be hidden

### Requirement: React overlays hide the page
Because a child webview is a native widget, React elements cannot draw over it. While any visible overlay element intersects the slot rectangle, the panel SHALL hide the active child webview, and SHALL show it again within one animation frame after the last intersecting overlay closes. Overlays are modals, the command palette, the search modal, confirm dialogs, popovers, menus, floating panels other than the browser's own, and the which-key hint, identified by the selector list in `src/lib/browser/overlayBlock.ts`. Only elements inside the page slot and the browser's own floating panel, whatever id it stores its geometry under, are excluded from the scan; the toolbar and tab strip are scanned, because their menus open over the page. Tooltips of the toolbar and tab strip open upward and are not scanned, so hovering tabs never hides the page. Toasts are not scanned either; while any child webview is visible, toasts and the card of agents' worktree and session-resume requests SHALL sit at the browser corner setting (default bottom-left, outside the right dock), and SHALL return to the other corner setting (default bottom-right) when none is visible. An overlay that does not intersect the slot SHALL NOT hide the page.

#### Scenario: Command palette hides the page
- **GIVEN** the browser panel is visible with an active child webview
- **WHEN** the user opens the command palette over the slot
- **THEN** the child webview SHALL be hidden
- **AND** after the palette closes the child webview SHALL be visible again with its scroll position unchanged

#### Scenario: Toolbar port menu hides the page
- **GIVEN** a visible child under the toolbar
- **WHEN** the user opens the ports menu of the toolbar and it overlaps the slot
- **THEN** the child webview SHALL be hidden until the menu closes

#### Scenario: The browser's own floating panel does not hide the page
- **GIVEN** the browser is in floating mode with its floating window at `{x:100, y:40, w:1200, h:800}` and a loaded page in the slot inside it
- **WHEN** no other overlay is open
- **THEN** the child SHALL be visible and its floating window SHALL NOT count as an overlay
- **AND** a scratchpad floating panel opened over the same slot SHALL hide the child

#### Scenario: Toasts stay visible beside the dock
- **GIVEN** a child webview is visible in the right dock and the corner settings have their defaults
- **WHEN** a toast such as "Session closed" with an Undo button is shown
- **THEN** it SHALL render at the bottom-left of the window, not under the page

#### Scenario: Worktree and resume requests stay visible beside the dock
- **GIVEN** a child webview is visible in the right dock and the corner settings have their defaults
- **WHEN** an agent asks for a new worktree session or to resume a session
- **THEN** the request card SHALL render at the bottom-left of the window, not under the page
- **AND** with no visible child webview the card SHALL render at the bottom-right

#### Scenario: Tab strip tooltip does not hide the page
- **WHEN** the mouse rests on a tab and its tooltip shows
- **THEN** the child webview SHALL stay visible

#### Scenario: Fullscreen terminal and quake cover the page
- **GIVEN** a visible child in the right dock
- **WHEN** the user toggles the fullscreen terminal or opens the quake terminal
- **THEN** the child webview SHALL be hidden until it closes

#### Scenario: Tab overflow and editors dropdown cover the page
- **WHEN** the user opens the "Show all tabs" overflow of the right panel tab bar or the editors dropdown of the top bar over the slot
- **THEN** the child webview SHALL be hidden until it closes

#### Scenario: Floating panel over the page hides it
- **GIVEN** the scratchpad or quick capture floating panel overlaps the slot
- **THEN** the child webview SHALL be hidden

#### Scenario: Overlay outside the slot is ignored
- **GIVEN** a visible child at `{x:600, y:80, w:500, h:700}`
- **WHEN** a popover opens at `{x:10, y:10, w:200, h:150}`
- **THEN** the child webview SHALL stay visible

#### Scenario: Nested overlays keep it hidden
- **GIVEN** a modal and a menu both intersect the slot
- **WHEN** the menu closes while the modal stays open
- **THEN** the child webview SHALL stay hidden

### Requirement: Nergal shortcuts work while a native page widget has focus
A key-press filter on each child webview SHALL swallow a key before the page sees it when its chord is in the pushed set. The backend SHALL forward it as `browser:child-key`, and the frontend SHALL replay it as a `keydown` on `document.body`, never on `window`. The shortcut handler SHALL NOT throw for a target that is not an element. No OS-level global shortcut SHALL be registered for a child webview.

#### Scenario: Palette shortcut from inside the page
- **GIVEN** the page has keyboard focus and `ctrl+k` is in the pushed set
- **WHEN** the user presses `Ctrl+K`
- **THEN** the page SHALL NOT receive the key, the command palette SHALL open, and typing into the palette input SHALL work because keyboard focus moved to the main webview

#### Scenario: Leader continuation after the hint appears
- **GIVEN** the leader is pending after `Ctrl+Space` pressed inside the page
- **WHEN** the user waits 400 milliseconds (the which-key hint is visible and the page is hidden) and presses `b`
- **THEN** the page SHALL NOT receive it and the frontend SHALL handle it as the leader continuation, because focus was already moved to the main webview when the leader was pressed

#### Scenario: Replay target is the document body
- **GIVEN** an intercepted chord that is not a browser chord
- **WHEN** the frontend replays it
- **THEN** the `keydown` SHALL be dispatched on `document.body`, and the shortcut handler SHALL read the target through `elementOf` and SHALL NOT throw for `window`, `document` or `null`

### Requirement: The pushed chord set is narrow and follows rebinding
The frontend SHALL push chords as `event.code` plus modifiers, each with a kind, and push again on a keymap change. The set SHALL hold the leader, `Ctrl+K`, `Ctrl+L`, the `Ctrl+Tab` family, `Ctrl+1` to `Ctrl+9`, the four zone-focus chords (`Alt+ArrowLeft`, `Alt+ArrowRight`, `Ctrl+Ñ`, `Ctrl+{`), `Ctrl+}`, `Alt+}`, the `Ctrl+Shift+<key>` surfaces and the browser chords. `Ctrl+}` and `Alt+}` SHALL be keyed as `BracketRight` with Shift.

#### Scenario: Alt+Arrow moves zone focus and never reaches the page
- **GIVEN** the page has keyboard focus and `focus-left` is bound to `alt+arrowleft`
- **WHEN** the user presses `Alt+ArrowLeft`
- **THEN** the page SHALL NOT receive the key, the focus zone SHALL move one zone left, and keyboard focus SHALL be in the main webview

#### Scenario: Chords resolved by key use the physical code
- **GIVEN** `toggle-quake` and `open-shell-pane` keep their default chords
- **WHEN** the intercept set is built
- **THEN** it SHALL contain `{ctrl:true, shift:true, alt:false, code:"BracketRight"}` and `{ctrl:false, shift:true, alt:true, code:"BracketRight"}`, both of kind `move`
- **AND** after the user rebinds `toggle-quake` to `ctrl+shift+q` the set SHALL contain the new chord and SHALL NOT contain the `BracketRight` chord for it

#### Scenario: A rebound shortcut appears under its new chord
- **GIVEN** the user rebinds `open-git` from `ctrl+shift+g` to `ctrl+shift+y`
- **WHEN** the intercept set is built
- **THEN** it SHALL contain `ctrl+shift+y` and SHALL NOT contain `ctrl+shift+g`

### Requirement: Chords outside the set reach the page
Every chord outside the pushed set, including `Ctrl+B`, `Ctrl+S`, `Ctrl+Enter` and the editing chords `Ctrl+C/V/X/A/Z/Y` and `Ctrl+Shift+Z`, SHALL reach the page. This is a documented difference from the iframe path, which reserved seven chords. `Alt+ArrowLeft` and `Alt+ArrowRight` are in the pushed set and do not reach the page.

#### Scenario: Page editing and rich-text chords reach the page
- **GIVEN** the page has keyboard focus
- **WHEN** the user presses `Ctrl+C`, `Ctrl+B` or `Ctrl+Enter`
- **THEN** the page SHALL receive each key

#### Scenario: Keys outside the set reach the page
- **WHEN** the user types the letter `a` with no leader pending
- **THEN** the page SHALL receive it

### Requirement: Browser chords map to browser actions
The browser chords (`Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `F5`, `Ctrl+R`, `Ctrl+Shift+R`, `Ctrl+Shift+0`) SHALL map, when they arrive as `browser:child-key`, to browser actions (new tab, close tab, next and previous tab, reload, hard reload, toggle mode), never to session or panel tab actions. While keyboard focus is in the browser panel chrome (URL bar, tab strip, toolbar) and the browser session has two or more tabs, `Ctrl+Tab` and `Ctrl+Shift+Tab` SHALL cycle the browser tabs, not the right-panel tabs; with one browser tab they SHALL cycle the right-panel tabs as before. While a browser page has focus, `Ctrl+Shift+R` SHALL be the hard reload and SHALL NOT run `revise-or-resolve`. `docs/shortcuts.md` SHALL declare this shadow.

#### Scenario: Browser chords map to browser actions
- **GIVEN** the page has focus and the session's terminal zone is the focus zone
- **WHEN** the user presses `Ctrl+W`, `Ctrl+T` or `F5`
- **THEN** the active browser tab SHALL close, a new browser tab SHALL open, and the page SHALL reload, and the agent session SHALL stay open

#### Scenario: Ctrl+Shift+R hard reloads while the page has focus
- **GIVEN** the page has focus and `revise-or-resolve` is bound to `ctrl+shift+r`
- **WHEN** the user presses `Ctrl+Shift+R`
- **THEN** the page SHALL hard reload bypassing its cache and `revise-or-resolve` SHALL NOT run
- **AND** the intercept set SHALL carry `ctrl+shift+r` once, with the browser kind, not as a surface chord

#### Scenario: Ctrl+Tab in the browser chrome cycles the browser tabs
- **GIVEN** the docked browser panel has tabs `bt-1` (active) and `bt-2`, the right panel also holds a file tab, and keyboard focus is in the URL bar
- **WHEN** the user presses `Ctrl+Tab`
- **THEN** `bt-2` SHALL be the active browser tab and the right panel SHALL still show the browser
- **AND** `Ctrl+Shift+Tab` SHALL make `bt-1` active again, and with only one browser tab `Ctrl+Tab` SHALL move the right panel to its next tab

#### Scenario: Keyboard tab activation focuses the new page
- **WHEN** the user presses `Ctrl+Tab` or `Ctrl+W` and another browser tab becomes active
- **THEN** the page of that tab SHALL receive keyboard focus

#### Scenario: Activating a tab focuses its page
- **WHEN** the user clicks tab `bt-2` in the tab strip
- **THEN** the backend SHALL show the child webview of `bt-2` and move GTK focus to its `WebView` with `grab_focus`

### Requirement: Focus follows the kind of the intercepted chord
For `overlay` chords (the leader, `Ctrl+K`, the surfaces) the backend SHALL move GTK focus to the main webview before emitting the key and remember that the page had focus. For `move` chords (`Ctrl+L`, the zone-focus chords, `Ctrl+}`, `Alt+}`) it SHALL move focus and forget that memory. For `action` chords (the browser chords, `Ctrl+Tab` family, `Ctrl+1` to `Ctrl+9`) it SHALL NOT move focus.

#### Scenario: Ctrl+L from inside the page
- **GIVEN** a child webview holds focus
- **WHEN** the user presses `Ctrl+L`
- **THEN** the URL bar SHALL receive focus with its text selected, and the child SHALL no longer hold keyboard focus

#### Scenario: Typing after a browser action stays in the page
- **GIVEN** a login page holds focus in a password field and the agent terminal is the default focus of the main webview
- **WHEN** the user presses `F5` and then types
- **THEN** the page SHALL reload and the typed characters SHALL go to the page, not to the agent prompt

### Requirement: Page focus is restored only when it was held
When a page that had focus is hidden because an overlay opened and shown again, the backend SHALL restore focus to it only if the remembered page focus survived. A click in the main webview, focus given to the URL bar, a hide for another reason (panel closed, another tab or session) and a completed leader action each clear it. Exactly one module writes this state. A child SHALL be created unfocused, and creating one SHALL leave keyboard focus in the main webview. A confirmation dialog that opens while a page has keyboard focus, with no key pressed (an agent's request), SHALL move keyboard focus to the main webview and remember the page focus, whether or not the dialog hides the page; when the last queued dialog closes, the page SHALL get keyboard focus back unless the remembered page focus was cleared meanwhile (a click in the main webview, focus given to the URL bar). A dialog that opens while the page does not have focus, or while an overlay already holds the page focus, SHALL NOT give focus to the page when it closes.

#### Scenario: A confirmation dialog takes the keyboard from the page and gives it back
- **GIVEN** a page holds keyboard focus and the dialog does not intersect the page slot
- **WHEN** an agent's confirmation dialog opens, and later closes
- **THEN** while the dialog is open the page SHALL NOT receive key presses
- **AND** after the dialog closes the page SHALL have keyboard focus again

#### Scenario: A click in Nergal during the dialog keeps focus there
- **GIVEN** a page held keyboard focus when an agent's confirmation dialog opened
- **WHEN** the user clicks in the main webview outside the dialog, which closes it
- **THEN** the page SHALL NOT take keyboard focus back

#### Scenario: A dialog opened from the URL bar leaves the page unfocused
- **GIVEN** the URL bar has keyboard focus
- **WHEN** a confirmation dialog opens and closes
- **THEN** the page SHALL NOT receive keyboard focus

#### Scenario: Creating a child keeps focus in the host
- **GIVEN** the user is typing in the main webview
- **WHEN** a child webview is created
- **THEN** keyboard focus SHALL stay in the main webview

#### Scenario: Closing an overlay restores page focus only if it had it
- **GIVEN** the page had focus when the palette opened and hid it
- **WHEN** the palette closes and the page is shown again
- **THEN** the page SHALL have keyboard focus again
- **AND** when the user instead had focus in a toolbar input, that input SHALL keep focus

#### Scenario: Stale page focus does not leak to a later overlay
- **GIVEN** the user pressed `Ctrl+L` from inside the page and typed in the URL bar
- **WHEN** the user opens the command palette over the page and closes it
- **THEN** the URL bar SHALL keep focus

#### Scenario: A leader action that moves focus elsewhere is not undone
- **GIVEN** the leader was pressed from inside the page and the which-key hint hid the page
- **WHEN** the user presses a continuation that focuses the terminal
- **THEN** the page SHALL be shown again without taking focus from the terminal

### Requirement: Page events keep the panel state in step
The backend SHALL emit `browser:page-event` for each child webview with the tab id, the current URL, the page title, whether the page is loading, and whether the engine can go back and forward. The backend SHALL emit the event to the main webview only, and SHALL emit it for in-page navigation (`pushState`, `replaceState`, hash changes) as well as for document loads, from the engine's `uri` change and back-forward list signals. The frontend SHALL update `BrowserTab.url`, `BrowserTab.label` and the back and forward button state from those events. Downloads started by a page SHALL be refused once per download, attributed to the webview that started it (not once per open tab of the profile, and never to a closed tab), and the panel SHALL show the inline notice "Downloads are not supported in the browser panel" in the toolbar. The fallback notice SHALL also be inline in the toolbar. Neither SHALL be a toast, because a toast would sit under the native page. Pages that open an OAuth popup with `window.open` and rely on `window.opener` are not supported.

#### Scenario: Title updates the tab label
- **WHEN** the page in tab `bt-1` finishes loading with title "Example Domain" at `https://example.com`
- **THEN** the event payload SHALL carry `title: "Example Domain"` and `url: "https://example.com/"`
- **AND** the tab strip SHALL show the hostname label `example.com` and the tooltip "Example Domain"

#### Scenario: A page that rewrites its title in a loop does not flood the UI
- **GIVEN** the page in tab `bt-1` sets `document.title` 1000 times in one second, the last value being 600 characters long
- **WHEN** the events reach the backend
- **THEN** the backend SHALL emit at most one `browser:page-event` for `bt-1` per 100 ms, the last emitted state SHALL be the final one, and its title SHALL hold at most 512 characters

#### Scenario: Download is refused
- **GIVEN** three tabs of one workspace are open and one tab was closed earlier
- **WHEN** a page starts a download
- **THEN** the backend SHALL refuse it, emit one event for the page's tab, and the toolbar SHALL show the inline notice "Downloads are not supported in the browser panel"

### Requirement: Load and URL sequences are readable per tab
The entry SHALL carry `loading`, `load_seq`, `commit_seq` and `url_seq` and keep them across `Dormant` recreation. `commit_seq` SHALL grow on each engine `Committed` event. `url_seq` SHALL grow only when the tracked URL changes, never for a crash page. `load_state(tab)` SHALL return the four values in one read. `registry.epoch()` SHALL return the `close_all` epoch. `exists(tab)` SHALL be true only for a `Pending`, `Live` or `Dormant` entry.

#### Scenario: Commit and URL sequences move independently
- **GIVEN** tab `bt-1` at `https://example.com/` with `commit_seq` 1 and `url_seq` 1
- **WHEN** the page calls `history.pushState` to `/settings`
- **THEN** `url_seq` SHALL be 2 and `commit_seq` SHALL stay 1
- **AND** a full navigation to `https://example.com/b` SHALL make `commit_seq` 2 and `url_seq` 3

#### Scenario: A crash page leaves the URL sequence alone
- **GIVEN** tab `bt-1` with `url_seq` 4 that crashed 4 times in 60 seconds
- **WHEN** the backend loads the generated crash page
- **THEN** `url_seq` SHALL stay 4 and the tracked URL SHALL stay the original

#### Scenario: Sequences survive Dormant recreation
- **GIVEN** tab `bt-1` with `commit_seq` 3, evicted to `Dormant`
- **WHEN** the tab is shown and recreated
- **THEN** `commit_seq` SHALL be at least 3 and SHALL NOT restart at 0

#### Scenario: A closed tab no longer exists
- **GIVEN** tab `bt-1` is `Live`
- **WHEN** the store closes it or `close_all` runs
- **THEN** `exists("bt-1")` SHALL be false, and the epoch after `close_all` SHALL be greater than before

### Requirement: Window hooks run outside the registry lock
`ChildHooks` SHALL offer `on_new_window(tab, url) -> bool` and `on_close_all()`, with a default that does nothing. For `target=_blank` the backend SHALL call `on_new_window` first and SHALL emit `browser:new-window` only when it returns false. `browser_webview_close_all` SHALL drain the registry (bumping the epoch), close the webviews, and then call `on_close_all()`. Neither hook SHALL run while the registry lock is held.

#### Scenario: A handled new window emits no event
- **GIVEN** a hook whose `on_new_window` returns true
- **WHEN** a page opens `https://example.com/popup` with `target=_blank`
- **THEN** the hook SHALL receive the tab id and that URL and no `browser:new-window` event SHALL be emitted

#### Scenario: An unhandled new window opens a Nergal tab
- **GIVEN** the default hook that returns false
- **WHEN** a page opens `https://example.com/popup` with `target=_blank`
- **THEN** exactly one `browser:new-window` event SHALL be emitted with that URL

#### Scenario: Hooks never hold the registry lock
- **GIVEN** a fake host and hooks that call `try_lock` on the registry
- **WHEN** `on_new_window` and `on_close_all` run
- **THEN** both `try_lock` calls SHALL succeed

#### Scenario: Close all notifies after the drain
- **GIVEN** two live tabs
- **WHEN** `browser_webview_close_all` runs
- **THEN** both webviews SHALL be closed before `on_close_all` is called once, and the registry SHALL hold no entry

### Requirement: Every child is created by one function
`create_child` SHALL be the only code that asks the host for a new child webview. `browser_webview_open` and the backend recreation of a `Dormant` tab SHALL both call it, and so SHALL a later `ensure_live`. It SHALL create the child unfocused, place it, apply the latest desired state and honor `Closing` and the epoch.

#### Scenario: Open and Dormant recreation share one path
- **GIVEN** a fake host that records create calls
- **WHEN** `browser_webview_open` creates tab `bt-1` and a visible `set_state` recreates `Dormant` tab `bt-2`
- **THEN** both creations SHALL go through `create_child` and the recorded specs SHALL carry `focused: false`

### Requirement: Eviction and parking honor agent leases
`Entry` SHALL carry `agent_leases: u32` and `agent_pin: bool`. `evict_candidate()` SHALL skip a leased or pinned entry and return `None` when all are protected; a user `open` SHALL then exceed the cap of 12. `effective_visibility(desired_visible, leases)` SHALL return `Visible`, `Parked` (not desired, `leases > 0`) or `Hidden`. A `Parked` child SHALL stay shown off screen and SHALL send no focus event. `window_active()` SHALL be false when the main window is minimized.

#### Scenario: A leased entry is never evicted
- **GIVEN** 12 live hidden entries where the least recently shown has `agent_leases` 1 and the next has `agent_pin` true
- **WHEN** a 13th tab opens
- **THEN** `evict_candidate()` SHALL return the third least recently shown entry

#### Scenario: All entries protected lets the open proceed
- **GIVEN** 12 live hidden entries, all with `agent_leases` 1
- **WHEN** a 13th tab opens
- **THEN** `evict_candidate()` SHALL return `None` and the open SHALL create a 13th live child

#### Scenario: Effective visibility
- **WHEN** `effective_visibility` runs for `(true, 0)`, `(false, 1)` and `(false, 0)`
- **THEN** it SHALL return `Visible`, `Parked` and `Hidden`

#### Scenario: Window state
- **GIVEN** a fake host whose main window is minimized
- **WHEN** `window_active()` runs
- **THEN** it SHALL return false

### Requirement: The page's own dialogs answer the mouse
When a browser page that the user sees shows one of the engine's own dialogs (a script `alert`, `confirm` or `prompt`, a leave-page confirmation, or an HTTP sign-in dialog), its buttons and fields SHALL respond to the mouse wherever the page sits in the window, docked or floating, exactly as they respond to the keyboard. Clicks outside the page SHALL keep reaching the Nergal UI below.

#### Scenario: An alert closes with a click
- **GIVEN** a page docked in the right panel, away from the window's top-left corner, shows `alert("x")`
- **WHEN** the user clicks the dialog's "Close" button with the mouse
- **THEN** the dialog SHALL close and the page script SHALL continue after `alert`

#### Scenario: The UI beside the page still takes clicks
- **GIVEN** a page is shown in the dock
- **WHEN** the user clicks a session in the sidebar
- **THEN** the session SHALL open as it does with no page shown
