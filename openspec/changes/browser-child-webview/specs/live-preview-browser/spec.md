## RENAMED Requirements

- FROM: `### Requirement: Iframe-based content rendering`
- TO: `### Requirement: Page content rendering`

## MODIFIED Requirements

### Requirement: Page content rendering
The browser content SHALL be rendered by a Tauri child webview, one per non-blank tab, on Linux. A tab whose URL is blank (`about:blank` or empty) SHALL render the React blank homepage and SHALL NOT own a child webview. On every other target, and for any tab whose child webview cannot be created, the browser SHALL render the content in an `<iframe>` with restrictive sandbox attributes (the fallback). The `<iframe>` fallback SHALL keep `sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"` and SHALL NOT have `allow-top-navigation` or `allow-pointer-lock`.

#### Scenario: Linux tab renders in a child webview
- **GIVEN** the app runs on Linux and the active session has a tab with URL `https://github.com/login`
- **WHEN** the browser panel becomes visible
- **THEN** the backend SHALL own one child webview labeled `browser-<tab id>` for that tab
- **AND** the panel SHALL NOT render an `<iframe>` for that tab

#### Scenario: Site that refuses framing loads
- **GIVEN** `https://github.com/login` answers with `x-frame-options: deny`
- **WHEN** the user opens that URL in a tab on Linux
- **THEN** the page SHALL load and render in the child webview

#### Scenario: Blank tab owns no webview
- **WHEN** a tab has URL `about:blank`
- **THEN** the panel SHALL render the blank homepage and the backend SHALL hold no child webview for that tab

#### Scenario: Non-Linux target uses the iframe
- **GIVEN** the backend reports `browser_webview_supported` as `false` (any target other than Linux)
- **WHEN** a tab has URL `http://localhost:5173`
- **THEN** the panel SHALL render an `<iframe>` with `sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"` and no `allow-top-navigation`

#### Scenario: Child creation failure falls back to the iframe
- **GIVEN** the backend returns an error from `browser_webview_open` for tab `bt-1`
- **WHEN** the panel handles the error
- **THEN** tab `bt-1` SHALL render in an `<iframe>` for the rest of its life
- **AND** the panel SHALL show one notice "Browser engine unavailable for this tab, using the basic view"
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
- **AND** for a tab in a child webview the reserved shortcuts SHALL work through the OS-level registration (see "Focus and reserved shortcuts with a native page widget")

#### Scenario: Remote page cannot invoke commands
- **GIVEN** a child webview labeled `browser-bt-1` loaded `https://example.com`
- **WHEN** that page calls `window.__TAURI_INTERNALS__.invoke("browser_validate_url", { url: "https://a.test" })`
- **THEN** the call SHALL be rejected and the command SHALL NOT run

### Requirement: Dual-mode rendering (dock + floating)
The browser SHALL support two coexisting modes: persistent panel in the right dock, and floating popup. Mode-switch SHALL preserve URL, history, and page runtime state. The child webview SHALL NOT be destroyed or reloaded by a mode switch; only its bounds change.

#### Scenario: Switch from dock to floating
- **WHEN** browser is rendered in dock mode and user clicks the mode-switch button
- **THEN** the chrome SHALL change to FloatingPanel with `panelId="browser"`
- **AND** the page runtime state (scroll position, form data, SPA in-memory state) SHALL persist because the same child webview is moved to the floating slot, not recreated
- **AND** the current URL and history SHALL persist

#### Scenario: Floating geometry persists
- **WHEN** user resizes or drags the floating browser
- **THEN** the geometry SHALL persist via SQLite keyed by `panelId="browser"` (no schema migration)
- **AND** reopening the floating browser in a new session SHALL restore the last geometry

#### Scenario: Dock placeholder when in floating mode
- **WHEN** browser mode is `"floating"` and user has the browser tab active in the dock
- **THEN** the dock slot SHALL render a placeholder card "Browser is in floating mode"
- **AND** SHALL show a "Return to dock" button that switches mode back

### Requirement: URL bar with navigation controls
The browser toolbar SHALL provide URL bar, back, forward, reload, and mode-switch controls. URL navigation SHALL be validated against an allowed-scheme list via the backend before the page is navigated. The same list SHALL apply to every navigation the page starts itself (link clicks, redirects, `location` changes), enforced in the backend before the navigation begins.

#### Scenario: Navigate via URL bar
- **WHEN** user types a URL with `http://` or `https://` scheme in the URL bar and presses Enter
- **THEN** the frontend SHALL invoke `browser_validate_url` to verify the scheme
- **AND** on success, SHALL update `browserUrlAtom[sessionId]` with the canonical URL and navigate the tab's page to it
- **AND** SHALL push the previous URL to history.back

#### Scenario: Reject disallowed schemes
- **WHEN** user types a URL with scheme `file://`, `javascript:`, `data:`, `chrome://`, or `about:` (other than `about:blank`)
- **THEN** the backend `browser_validate_url` SHALL return an error
- **AND** the page SHALL NOT navigate
- **AND** the URL bar SHALL show a non-blocking error indicator

#### Scenario: Page-initiated navigation to a blocked scheme
- **GIVEN** the page in tab `bt-1` contains a link to `file:///etc/hosts`
- **WHEN** the user clicks that link
- **THEN** the backend SHALL cancel the navigation and the page SHALL stay on its current URL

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

### Requirement: Panel expansion via existing ctrl+shift+0
The browser panel SHALL integrate with nergal's existing `ctrl+shift+0` shortcut for expanding right panels. The panel SHALL push the new slot rectangle to the backend after every layout change, because a child webview does not follow CSS layout.

#### Scenario: ctrl+shift+0 expands the browser panel like other right panels
- **WHEN** the browser tab is the active tab in the right panel and user presses ctrl+shift+0
- **THEN** the right panel SHALL expand following the same behavior as for diff, git, or plan panels
- **AND** within one animation frame after the slot rectangle settles, the backend SHALL receive the new rectangle and the child webview SHALL cover exactly the slot

#### Scenario: Window resize moves the child
- **GIVEN** a visible child webview at slot rectangle `{x:600, y:80, w:500, h:700}`
- **WHEN** the window shrinks so the slot becomes `{x:400, y:80, w:380, h:700}`
- **THEN** the backend SHALL receive that rectangle and the child webview viewport SHALL be 380 by 700

### Requirement: No new Tauri capabilities
The change SHALL NOT add any permission to `src-tauri/capabilities/default.json`. The child webview SHALL have its own label, SHALL match no capability, and SHALL NOT be listed in any `remote` URL scope. The existing capability SHALL be scoped to the main webview by label, so a webview created later inside the main window does not inherit it.

#### Scenario: capabilities file unchanged
- **WHEN** the change is implemented and reviewed
- **THEN** the set of permissions in `src-tauri/capabilities/default.json` SHALL equal its pre-change set
- **AND** the only edit SHALL be the scope key (`windows: ["main"]` becomes `webviews: ["main"]`)

#### Scenario: capabilities grant nothing to browser labels
- **WHEN** the capability files are parsed
- **THEN** no capability SHALL contain a `remote` key
- **AND** every capability SHALL scope by `webviews` containing only `"main"` and SHALL NOT scope by `windows`
- **AND** the set of permissions SHALL equal the set before this change

#### Scenario: remote origin is denied
- **GIVEN** a child webview labeled `browser-bt-1`
- **WHEN** a request to invoke any registered command arrives with origin `https://example.com`
- **THEN** the runtime SHALL deny it

## ADDED Requirements

### Requirement: Child webview lifecycle and profile isolation
The backend SHALL create a child webview for a tab on `browser_webview_open`, and SHALL close it when the tab closes, when the session closes, or when the app exits. Each child webview SHALL use a profile directory under the app data directory, one per workspace, named by the workspace id. Cookies, local storage and cache of that profile SHALL NOT be visible to the main Nergal webview or to another workspace's profile. The workspace id SHALL be accepted only when it contains letters, digits, `-` and `_`.

#### Scenario: Profile directory per workspace
- **GIVEN** workspace id `ws-7f3a` and the app data directory `D`
- **WHEN** the backend opens a child webview for a tab of that workspace
- **THEN** the child SHALL use the profile directory `D/browser-profiles/ws-7f3a`

#### Scenario: Storage does not leak across profiles
- **GIVEN** a page in workspace `ws-a` sets `localStorage.k = "1"` on `http://127.0.0.1:8765`
- **WHEN** a page in workspace `ws-b` reads `localStorage.k` on the same origin
- **THEN** it SHALL read `null`

#### Scenario: Path traversal in a workspace id is refused
- **WHEN** `browser_webview_open` receives workspace id `../../etc`
- **THEN** it SHALL return an error and SHALL NOT create a directory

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

### Requirement: Bounds pushed from React and applied on the main thread
The panel SHALL push the page slot rectangle (`x`, `y`, `w`, `h` in CSS pixels relative to the window content) to the backend whenever it changes. The backend SHALL clamp the rectangle to the window, SHALL treat a rectangle with width or height under 2 pixels as "hide", and SHALL apply the position and size to the native widget on the main thread. On Linux the backend SHALL position each child with a `GtkOverlay` and `GtkFixed` layout, because the runtime ignores child bounds there.

#### Scenario: Rectangle is clamped to the window
- **GIVEN** a window content size of 1000 by 700
- **WHEN** the panel pushes `{x:900, y:50, w:300, h:900}`
- **THEN** the applied rectangle SHALL be `{x:900, y:50, w:100, h:650}`

#### Scenario: Collapsed slot hides the child
- **WHEN** the panel pushes `{x:600, y:80, w:0, h:700}` (right panel collapsed)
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
Because a child webview is a native widget, React elements cannot draw over it. While any visible overlay element intersects the slot rectangle, the panel SHALL hide the active child webview, and SHALL show it again within one animation frame after the last intersecting overlay closes. Overlays are modals, the command palette, the search modal, confirm dialogs, popovers, menus and the which-key hint, identified by the selector list in `src/lib/browser/overlayBlock.ts`. An overlay that does not intersect the slot SHALL NOT hide the page.

#### Scenario: Command palette hides the page
- **GIVEN** the browser panel is visible with an active child webview
- **WHEN** the user opens the command palette over the slot
- **THEN** the child webview SHALL be hidden
- **AND** after the palette closes the child webview SHALL be visible again with its scroll position unchanged

#### Scenario: Overlay outside the slot is ignored
- **GIVEN** a visible child at `{x:600, y:80, w:500, h:700}`
- **WHEN** a popover opens at `{x:10, y:10, w:200, h:150}`
- **THEN** the child webview SHALL stay visible

#### Scenario: Nested overlays keep it hidden
- **GIVEN** a modal and a menu both intersect the slot
- **WHEN** the menu closes while the modal stays open
- **THEN** the child webview SHALL stay hidden

### Requirement: Focus and reserved shortcuts with a native page widget
Keystrokes go to the widget that holds focus, so Nergal's shortcut layer does not see keys while a child webview is focused. The backend SHALL report child focus changes to the frontend (`browser:child-focus`). The reserved OS-level shortcuts SHALL be registered while a child webview holds focus and the app window is focused, and SHALL be released otherwise. The reserved set SHALL be `Ctrl+T`, `Ctrl+W`, `Ctrl+Shift+0`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `F5`, `Ctrl+R` and `Ctrl+L`. `Ctrl+L` SHALL focus the URL bar. Creating or showing a child webview SHALL NOT leave the toolbar without a way to regain focus: the panel SHALL call `set_focus` on the child when the user activates the tab, and SHALL return focus to the host webview when the URL bar is focused.

#### Scenario: Child focus registers the reserved shortcuts
- **GIVEN** the app window is focused and the child webview gains focus
- **WHEN** the backend emits `browser:child-focus` with `{ focused: true }`
- **THEN** the frontend SHALL invoke `browser_register_shortcuts`

#### Scenario: Blur releases the reserved shortcuts
- **GIVEN** the reserved shortcuts are registered
- **WHEN** the backend emits `browser:child-focus` with `{ focused: false }` or the app window loses focus
- **THEN** the frontend SHALL invoke `browser_unregister_shortcuts`

#### Scenario: Ctrl+L from inside the page
- **GIVEN** a child webview holds focus
- **WHEN** the user presses `Ctrl+L`
- **THEN** the URL bar SHALL receive focus with its text selected, and the child SHALL no longer hold keyboard focus

#### Scenario: Activating a tab focuses its page
- **WHEN** the user clicks tab `bt-2` in the tab strip
- **THEN** the backend SHALL show the child webview of `bt-2` and call `set_focus` on it

### Requirement: Page events keep the panel state in step
The backend SHALL emit `browser:page-event` for each child webview with the tab id, the current URL, the page title, whether the page is loading, and whether the engine can go back and forward. The frontend SHALL update `BrowserTab.url`, `BrowserTab.label` and the back and forward button state from those events. Downloads started by a page SHALL be refused, and the panel SHALL show the toast "Downloads are not supported in the browser panel".

#### Scenario: Title updates the tab label
- **WHEN** the page in tab `bt-1` finishes loading with title "Example Domain" at `https://example.com`
- **THEN** the event payload SHALL carry `title: "Example Domain"` and `url: "https://example.com/"`
- **AND** the tab strip SHALL show the hostname label `example.com` and the tooltip "Example Domain"

#### Scenario: Download is refused
- **WHEN** a page starts a download
- **THEN** the backend SHALL refuse it and the frontend SHALL show the toast "Downloads are not supported in the browser panel"
