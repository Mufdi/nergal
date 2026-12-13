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
- **AND** on success, SHALL navigate the tab's page to the canonical URL through the backend command and nothing else
- **AND** `BrowserTab.url` SHALL change only when the backend reports the new URL in `browser:page-event`, so the page event and the navigation cannot loop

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
- **THEN** both frames SHALL render, because the navigation filter allows `about:srcdoc`, `blob:` and `data:` while still denying `file:`, `javascript:`, `chrome:`, `ftp:` and every other scheme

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
- **GIVEN** a webview labeled `browser-bt-1` that is a child inside window `main` (not a window of its own)
- **WHEN** it invokes the plugin command `plugin:app|version` with a request URL of the app origin
- **THEN** the runtime SHALL deny it, and the same call from the webview labeled `main` SHALL be allowed

#### Scenario: app command from a local origin shows the hole the navigation filter closes
- **GIVEN** a webview labeled `browser-bt-1` and a request URL of the app origin
- **WHEN** it invokes the app command `browser_validate_url`
- **THEN** the runtime allows it today (no app ACL manifest), which is why the navigation filter above refuses the app origin for every child

## ADDED Requirements

### Requirement: Child webview lifecycle and profile isolation
The backend SHALL create a child webview for a tab on `browser_webview_open`, and SHALL close it when the tab closes, when the session closes, or when the app exits. Each child webview SHALL use a profile directory under the app data directory, one per workspace, named by the workspace id. Cookies, local storage and cache of that profile SHALL NOT be visible to the main Nergal webview or to another workspace's profile. The backend SHALL derive the workspace id from the session id through the database, SHALL NOT accept it from the frontend, and SHALL accept it only when it contains letters, digits, `-` and `_`.

#### Scenario: Profile directory per workspace
- **GIVEN** workspace id `ws-7f3a` and the app data directory `D`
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

#### Scenario: Closing a tab closes its webview
- **GIVEN** tab `bt-1` owns a child webview
- **WHEN** the user closes tab `bt-1`
- **THEN** the backend SHALL close that webview and the registry SHALL hold no entry for `bt-1`

#### Scenario: Closing a session closes all its webviews
- **GIVEN** session `s1` has tabs `bt-1` and `bt-2` with child webviews
- **WHEN** session `s1` is closed
- **THEN** both child webviews SHALL be closed

#### Scenario: Closing a tab removes its layout widget
- **GIVEN** tab `bt-1` owns a child webview inside a `GtkFixed`
- **WHEN** the tab closes
- **THEN** the `GtkFixed` SHALL be removed from the overlay

#### Scenario: Pages keep state across session switches
- **GIVEN** session `s1` has a form half filled in a child webview
- **WHEN** the user switches to session `s2` and back to `s1`
- **THEN** the form SHALL still hold the typed values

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
The main window has no decorations, and tauri attaches its edge-resize handler only to a webview built as window content, which the `unstable` feature changes. Nergal SHALL attach its own edge-resize handler to the host webview that finds the toplevel window with `toplevel()` (the host sits inside a `GtkOverlay`), shows the resize cursor within the border band, and starts a resize drag on a primary-button press in that band.

#### Scenario: Drag the right edge
- **GIVEN** the app runs with a child webview present or not
- **WHEN** the user presses the primary button on the right window edge and drags 100 pixels left
- **THEN** the window width SHALL shrink by 100 pixels

#### Scenario: No panic on press
- **WHEN** the user clicks anywhere in the host webview
- **THEN** the handler SHALL NOT panic, even though the host is inside a `GtkOverlay`

### Requirement: Main window lookups survive child webviews
Once a child webview exists in window `main`, `get_webview_window("main")` returns nothing because the window no longer has only webviews that share its label. Every Nergal lookup of the main window SHALL therefore use `get_window("main")` or `get_webview("main")`.

#### Scenario: Notifications still check focus with a child open
- **GIVEN** the main window is focused and a child webview exists
- **WHEN** a desktop notification is considered
- **THEN** the focus check SHALL see the window as focused and the notification SHALL be suppressed according to policy

#### Scenario: Second instance raises the window
- **GIVEN** a child webview exists
- **WHEN** a second app instance starts
- **THEN** the first instance's main window SHALL be shown and focused

#### Scenario: Source scan
- **WHEN** the Rust sources are scanned
- **THEN** no non-test source SHALL call `get_webview_window("main")`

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
Because a child webview is a native widget, React elements cannot draw over it. While any visible overlay element intersects the slot rectangle, the panel SHALL hide the active child webview, and SHALL show it again within one animation frame after the last intersecting overlay closes. Overlays are modals, the command palette, the search modal, confirm dialogs, popovers, menus, floating panels other than the browser's own, and the which-key hint, identified by the selector list in `src/lib/browser/overlayBlock.ts`. Only elements inside the page slot and the floating panel with `panelId="browser"` are excluded from the scan; the toolbar and tab strip are scanned, because their menus open over the page. Tooltips of the toolbar and tab strip open upward and are not scanned, so hovering tabs never hides the page. Toasts are not scanned either; while any child webview is visible the toaster SHALL sit at the bottom-left, outside the right dock, and SHALL return to the bottom-right when none is visible. An overlay that does not intersect the slot SHALL NOT hide the page.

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
- **GIVEN** the browser is in floating mode
- **THEN** the child SHALL be visible while no other overlay intersects the slot

#### Scenario: Toasts stay visible beside the dock
- **GIVEN** a child webview is visible in the right dock
- **WHEN** a toast such as "Session closed" with an Undo button is shown
- **THEN** it SHALL render at the bottom-left of the window, not under the page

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
Keystrokes go to the widget that holds focus. The backend SHALL connect a key-press filter on each child webview that runs before the page sees the key. The frontend SHALL push the set of chords to intercept: the leader key, `Ctrl+K`, `Ctrl+L`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+1` to `Ctrl+9`, the two zone-focus chords, `Ctrl+}` (quake), `Ctrl+Shift+<key>` surface chords (except `Ctrl+Shift+R`, which is the browser's hard reload), and the chords resolved outside the registry loop (`toggle-quake`, `open-shell-pane`), each as `event.code` plus modifiers and following user rebinding. Every other chord, including `Ctrl+B`, `Ctrl+S`, `Ctrl+Enter`, `Alt+Arrow` and the editing chords `Ctrl+C/V/X/A/Z/Y` and `Ctrl+Shift+Z`, SHALL reach the page; this is a documented difference from the iframe path, which reserved seven chords. The browser's own chords (`Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `F5`, `Ctrl+R`, `Ctrl+Shift+R`, `Ctrl+Shift+0`) SHALL be intercepted too and SHALL map to browser actions (new tab, close tab, next and previous tab, reload, hard reload, toggle mode) when they arrive as `browser:child-key`, never to session or panel tab actions. An intercepted key is forwarded as `browser:child-key`. The frontend SHALL replay it as a `keydown` on `document.body`, never on `window`, and the shortcut handler SHALL NOT throw for a target that is not an element. Each pushed chord carries a kind. For `overlay` chords (the leader, `Ctrl+K`, `Ctrl+Shift+<key>` surfaces) the backend SHALL move GTK keyboard focus to the main webview before emitting the key and SHALL remember that the page had focus. For `move` chords (`Ctrl+L`, the zone-focus chords, `Ctrl+}`, `toggle-quake`, `open-shell-pane`) it SHALL move focus to the main webview and forget any remembered page focus. For `action` chords (the browser chords, `Ctrl+Tab` family, `Ctrl+1..9`) it SHALL NOT move focus, so the page keeps focus and typing continues in it. When a page that had focus is hidden because an overlay opened and shown again, the backend SHALL restore focus to it only if the remembered page focus survived: a click in the main webview, focus given to the URL bar, a hide for any other reason (panel closed, another tab or session) and a completed leader action each clear it. Exactly one module writes this state. `Ctrl+L` SHALL focus the URL bar through the handler of the URL bar. No OS-level global shortcut SHALL be registered for a child webview. The iframe fallback keeps the existing OS-level reserved shortcuts. A child SHALL be created unfocused, and creating one SHALL leave keyboard focus in the main webview.

#### Scenario: Palette shortcut from inside the page
- **GIVEN** the page has keyboard focus and `ctrl+k` is in the pushed set
- **WHEN** the user presses `Ctrl+K`
- **THEN** the page SHALL NOT receive the key, the command palette SHALL open, and typing into the palette input SHALL work because keyboard focus moved to the main webview

#### Scenario: Leader continuation after the hint appears
- **GIVEN** the leader is pending after `Ctrl+Space` pressed inside the page
- **WHEN** the user waits 400 milliseconds (the which-key hint is visible and the page is hidden) and presses `b`
- **THEN** the page SHALL NOT receive it and the frontend SHALL handle it as the leader continuation, because focus was already moved to the main webview when the leader was pressed

#### Scenario: Browser chords map to browser actions
- **GIVEN** the page has focus and the session's terminal zone is the focus zone
- **WHEN** the user presses `Ctrl+W`, `Ctrl+T` or `F5`
- **THEN** the active browser tab SHALL close, a new browser tab SHALL open, and the page SHALL reload, and the agent session SHALL stay open

#### Scenario: Page editing and rich-text chords reach the page
- **GIVEN** the page has keyboard focus
- **WHEN** the user presses `Ctrl+C`, `Ctrl+B` or `Ctrl+Enter`
- **THEN** the page SHALL receive each key

#### Scenario: Keys outside the set reach the page
- **WHEN** the user types the letter `a` with no leader pending
- **THEN** the page SHALL receive it

#### Scenario: Ctrl+L from inside the page
- **GIVEN** a child webview holds focus
- **WHEN** the user presses `Ctrl+L`
- **THEN** the URL bar SHALL receive focus with its text selected, and the child SHALL no longer hold keyboard focus

#### Scenario: Creating a child keeps focus in the host
- **GIVEN** the user is typing in the main webview
- **WHEN** a child webview is created
- **THEN** keyboard focus SHALL stay in the main webview

#### Scenario: Closing an overlay restores page focus only if it had it
- **GIVEN** the page had focus when the palette opened and hid it
- **WHEN** the palette closes and the page is shown again
- **THEN** the page SHALL have keyboard focus again
- **AND** when the user instead had focus in a toolbar input, that input SHALL keep focus

#### Scenario: Typing after a browser action stays in the page
- **GIVEN** a login page holds focus in a password field and the agent terminal is the default focus of the main webview
- **WHEN** the user presses `F5` and then types
- **THEN** the page SHALL reload and the typed characters SHALL go to the page, not to the agent prompt

#### Scenario: Keyboard tab activation focuses the new page
- **WHEN** the user presses `Ctrl+Tab` or `Ctrl+W` and another browser tab becomes active
- **THEN** the page of that tab SHALL receive keyboard focus

#### Scenario: Stale page focus does not leak to a later overlay
- **GIVEN** the user pressed `Ctrl+L` from inside the page and typed in the URL bar
- **WHEN** the user opens the command palette over the page and closes it
- **THEN** the URL bar SHALL keep focus

#### Scenario: A leader action that moves focus elsewhere is not undone
- **GIVEN** the leader was pressed from inside the page and the which-key hint hid the page
- **WHEN** the user presses a continuation that focuses the terminal
- **THEN** the page SHALL be shown again without taking focus from the terminal

#### Scenario: Activating a tab focuses its page
- **WHEN** the user clicks tab `bt-2` in the tab strip
- **THEN** the backend SHALL show the child webview of `bt-2` and call `set_focus` on it

### Requirement: Page events keep the panel state in step
The backend SHALL emit `browser:page-event` for each child webview with the tab id, the current URL, the page title, whether the page is loading, and whether the engine can go back and forward. The backend SHALL emit the event to the main webview only, and SHALL emit it for in-page navigation (`pushState`, `replaceState`, hash changes) as well as for document loads, from the engine's `uri` change and back-forward list signals. The frontend SHALL update `BrowserTab.url`, `BrowserTab.label` and the back and forward button state from those events. Downloads started by a page SHALL be refused once per download, attributed to the webview that started it (not once per open tab of the profile, and never to a closed tab), and the panel SHALL show the inline notice "Downloads are not supported in the browser panel" in the toolbar. The fallback notice SHALL also be inline in the toolbar. Neither SHALL be a toast, because a toast would sit under the native page. Pages that open an OAuth popup with `window.open` and rely on `window.opener` are not supported.

#### Scenario: Title updates the tab label
- **WHEN** the page in tab `bt-1` finishes loading with title "Example Domain" at `https://example.com`
- **THEN** the event payload SHALL carry `title: "Example Domain"` and `url: "https://example.com/"`
- **AND** the tab strip SHALL show the hostname label `example.com` and the tooltip "Example Domain"

#### Scenario: Download is refused
- **GIVEN** three tabs of one workspace are open and one tab was closed earlier
- **WHEN** a page starts a download
- **THEN** the backend SHALL refuse it, emit one event for the page's tab, and the toolbar SHALL show the inline notice "Downloads are not supported in the browser panel"
