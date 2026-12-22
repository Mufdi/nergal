## Context

The panel renders one `<iframe>` per tab inside a singleton `BrowserHost` that floats over a dock or floating slot (`src/components/browser/BrowserHost.tsx:228`, `BrowserPanel.tsx:51`). Two limits follow from the iframe. Nergal cannot run code in a cross-origin page, and sites that send `x-frame-options` or a frame CSP refuse to load. Both block FRI-691 phase 2, where an agent reads and operates the page.

The 2026-12-12 spike (WebKitGTK 2.50.4, tauri 2.11.1, wry 0.55.1) measured the replacement on this machine. A child webview built with `Window::add_child` loads `https://github.com/login`, which an iframe cannot. `data_directory` isolates cookies and storage. A distinct `data_directory` also starts its own `WebKitNetworkProcess` and `WebKitWebProcess`, so a page crash no longer grays the host (BUG-01, `lib.rs:871-884`). The spike also found that on Linux `add_child` ignores the requested position and size: every child goes into the window's `default_vbox` and shares the height. A `gtk::Overlay` with a `gtk::Fixed` fixes it (about 40 lines, verified). A child webview is a native widget, so no React element can draw over it. Creating a child steals focus, and reparenting drops it.

The branch also carries `agent-control-foundation` (FRI-687), `agent-control-sessions-layout` (FRI-688) and `agent-control-git-files` (FRI-689). They do not touch the browser panel code, but they share `lib.rs` (invoke handler list, state wiring), the Tauri command ledger (`ctl/coverage.rs`), the file-tool confinement (`ctl/confine.rs`), `shortcuts.ts` and `useKeyboardShortcuts.ts` with this change; the overlap is listed in `implementation.md`. Revision 1 at the end records what the landed work changed in this design.

## Goals / Non-Goals

**Goals:**
- Child webview per non-blank tab on Linux, with a per-workspace isolated profile, its own label and no capability.
- Correct geometry on Linux through a small GTK layout module, driven by bounds that React pushes.
- Hide the page while a React overlay intersects it, show it again after.
- Nergal shortcuts (including the leader) that keep working while the page has focus, without OS-level global grabs.
- Manual browsing keeps working. The iframe stays as the fallback.
- Pure, unit-tested seams for everything that is not a real widget.

**Non-Goals:**
- Any agent tool, snapshot script, permission or indicator (phase 2).
- A static snapshot placeholder while the page is hidden (follow-up).
- An app ACL manifest for app commands (follow-up).
- Removing the shim by upgrading tauri (follow-up spike on 2.13).
- Downloads, file uploads, print, find-in-page, extensions, per-page zoom.
- Windows and macOS child webviews. Both stay frozen and keep the iframe.

## Architecture

```mermaid
flowchart LR
  subgraph React["Main webview (React)"]
    P["BrowserPanel + toolbar + tab strip"]
    S["WebviewSlot (transparent div)"]
    H["BrowserHost: bbox poll, overlay scan, focus sync"]
  end
  subgraph Rust["Backend (src-tauri/src/browser_webview)"]
    C["commands: open / set_state / navigate / history / close"]
    R["Registry: tab id -> label, workspace, desired state"]
    B["pure: bounds clamp, profile path, nav policy"]
    L["layout (Linux): GtkOverlay + GtkFixed, main thread"]
    E["events: page-event, child-key, new-window"]
  end
  CW["page view (raw WebKitGTK WebView, own profile and processes)"]
  S -- "rect via ResizeObserver + rAF" --> H
  H -- "invoke" --> C
  P -- "invoke" --> C
  C --> R
  C --> B
  C -- "run_on_main_thread" --> L --> CW
  CW -- "decide-policy / load-changed / focus signals" --> E
  E -- "emit" --> H
  E --> P
```

```mermaid
stateDiagram-v2
  [*] --> NoWebview: blank tab
  NoWebview --> Visible: open(url) and bounds valid
  Visible --> HiddenInactive: another tab active
  Visible --> HiddenOverlay: overlay intersects slot
  Visible --> HiddenPanel: panel not shown or slot < 2 px
  HiddenInactive --> Visible: tab activated
  HiddenOverlay --> Visible: last overlay closed
  HiddenPanel --> Visible: panel shown and slot valid
  Visible --> Closed: tab or session closed
  HiddenInactive --> Closed: tab or session closed
  HiddenOverlay --> Closed: tab or session closed
  HiddenPanel --> Closed: tab or session closed
  Closed --> [*]
  Visible --> IframeFallback: creation error
  NoWebview --> IframeFallback: creation error
```

```mermaid
sequenceDiagram
  participant R as React (BrowserHost)
  participant C as browser_webview_open
  participant M as main thread
  participant W as page view (raw WebView)
  R->>C: open {session, tab, url, state{rect, visible}, seq}
  C->>C: insert Pending entry, validate url, workspace from the database, profile path
  C->>M: one closure: build WebView(profile WebContext, unfocused, decide-policy, load-changed, create) and add it to a Fixed in the Overlay (host already wrapped in setup)
  M->>W: create
  M->>M: apply the registry's latest desired state (show or hide); close itself if the entry is Closing or the epoch changed
  C-->>R: ok | superseded
  W-->>R: browser:page-event (loading, url, title, can_back, can_forward)
  R->>C: set_state {tab, rect, visible, seq} on every layout or overlay change
  R->>C: navigate / history / close (never filtered by seq)
```

## Decisions

### D1. Child webview per tab, created lazily, closed with the tab

*Superseded by Revision 2 in part: each non-blank tab gets one raw WebKit `WebView`, not one `add_child`. Lazy creation and teardown hold.*

One `add_child` per non-blank tab, created when the tab first has a real URL while its panel is shown. The registry maps `tab id` to the label `browser-<tab id>`. Closing a tab or session closes the webview. A blank tab owns none, so the blank homepage stays plain React.

- Alternative: one child webview shared by all tabs, navigated on tab switch. Rejected: loses scroll position and SPA state on every switch, which the iframe path keeps today.
- Alternative: create every tab's webview at app start. Rejected: each webview costs a process pair and memory for tabs the user may never open.
- Alternative: keep creating on the frontend through the JS `Webview` API. Rejected: it needs window and webview capabilities for the main webview, which widens the main capability for nothing.

### D2. The child cannot reach the app origin; the capability is scoped by webview label

*Revision 2: the navigation policy now runs in the WebKit `decide-policy` signal. The `webviews: ["main"]` scope stays as defense in depth, because a page no longer has a Tauri webview at all.*

Verified against tauri 2.11.1. `resolve_access` matches a capability's `webviews` against the webview label and `windows` against the window label (`tauri-2.11.1/src/ipc/authority.rs:459-460`), so `webviews: ["main"]` applies to the config-created `main` window and does not cover `browser-*` children. That closes the plugin-command path only. App commands behave differently: when the app has no ACL manifest (`src-tauri/build.rs` calls `tauri_build::build()` with no manifest), a request from a local origin skips the ACL check entirely (`tauri-2.11.1/src/webview/mod.rs:1823`, condition `plugin_command.is_some() || has_app_acl_manifest || !is_local`). `is_local_url` counts everything under `devUrl` and the `tauri` protocol as local (`webview/mod.rs:1698-1715`). So in a dev build a child that loads `http://localhost:1420/...` can invoke every Nergal command (PTY, git, trackers), and `BlankHomepage` even offers that port as a chip. The first version of this plan claimed the capability change mitigated this; it does not.

The fix is in the navigation filter. `on_navigation` for children refuses the app origin: the `devUrl` origin and everything under the `tauri` protocol (`is_app_origin(url, dev_url, is_dev)` in `policy.rs`; `dev_url` from `app.config().build.dev_url` and `is_dev` from `tauri::is_dev()`). Tauri uses `devUrl` as the app URL only in dev; a packaged build serves the `tauri` protocol (`tauri-2.11.1/src/manager/mod.rs:353-366`), so in a release build only the `tauri` protocol is refused and port 1420 stays usable for other projects. The ports chip filters the dev port in dev builds only. The capability still changes to `webviews: ["main"]` as defense in depth for plugin commands.

- Alternative: add an app ACL manifest so app commands are checked against capabilities. Rejected here: it touches every command and the build script, a change of its own. Recorded as a follow-up; with it the navigation filter becomes defense in depth.
- Alternative: leave `windows: ["main"]` and rely on remote-origin denial. Rejected: it does not stop the dev-URL case above.
- Alternative: create the child in a separate window. Rejected: the panel must stay inside the main window.
- Test plan: the capability test (static, no `remote`, no `windows`, `webviews == ["main"]`) is kept. The runtime test uses the real plugin command `plugin:app|version` (the core plugin is named `app`, `tauri-2.11.1/src/app/plugin.rs:124`), requires `browser-bt-1` to be a child webview inside window `main` (a webview window of its own would be denied by `windows: ["main"]` already and make the test meaningless), needs tauri's `test` feature in dev-dependencies, and is denied from the child while allowed from `main` (it fails with `windows: ["main"]`, which matches by window). A second test records that an app command from an app-origin request is allowed, to document the hole that `is_app_origin` closes. A pure test covers `is_app_origin` in both modes: dev refuses `http://localhost:1420/x` and `tauri://localhost/` and allows `http://localhost:5173/`; release refuses only the `tauri` protocol and allows `http://localhost:1420/x`.

### D3. Profile isolation: one `data_directory` per workspace, derived from the session

`<data_dir>/browser-profiles/<workspace id>`, where `<data_dir>` is `dirs::data_dir()/nergal`, the same value as `ConfinementDirs::from_process().data_dir` (`ctl/confine.rs:19`). That root is a protected root of the agent file tools (`ctl/confine.rs:43-53`), so `resolve_confined_with` refuses every path under it (`ctl/confine.rs:86-104`) and an agent cannot read page cookies through the file commands. The first version used the Tauri `app_data_dir()` (`~/.local/share/<identifier>`), which is not protected. The backend derives the workspace id from the session id through the database (`sessions.workspace_id`) and takes no workspace id from the frontend, so a session and its profile cannot disagree. This matters for the permissions of `browser-agent-tools`. The id is validated to `[A-Za-z0-9_-]+` before it joins a path. When `dirs::data_dir()` is `None` the open fails; the path is never relative. Sessions of one workspace share cookies, so a login survives across sessions of that project. Nergal's own webview never shares storage with any page.

- Alternative: one profile per session. Rejected: the user logs in again in every session.
- Alternative: one global profile. Rejected: pages of unrelated projects share cookies and storage.
- Alternative: an ephemeral profile per webview. Rejected: no login persistence.
- Alternative: trust the `workspace_id` that the frontend sends. Rejected: nothing keeps it aligned with the session.
- Alternative: keep Tauri `app_data_dir()` and add that root to `ConfinementDirs` and `protected_roots`. Not chosen (user decision): a second protected root changes a security module of FRI-689 for no gain, and `dirs::data_dir()/nergal` is already covered.
- Test: the profile root derives from `ConfinementDirs::from_process().data_dir`, and a Red test proves a path under it is refused by the confinement used by the ctl file tools.
- Trade-off stated: an agent in a workspace will later see the logins the user made in that workspace's browser (FRI-691 phase 2, gated by its permission).

### D4. Linux layout module: wrap the host once at startup, create and place in one main-thread step

*Superseded by Revision 2 in part: `add_child` and the move out of the vbox are gone. The host wrap, the `GtkFixed` placement and the single main-thread step hold, and Nergal adds the new `WebView` straight into the `GtkFixed`.*

`add_child` puts the child in the window's `default_vbox` with `pack_start(expand, fill)` (`wry-0.55.1/src/webkitgtk/mod.rs:596-600`). If creation and placement were two main-thread jobs, a GTK frame could run between them with the host webview at half height, which flickers and sends a resize (SIGWINCH) to the agent's terminal PTY. Two rules avoid it. First, at startup (in `setup`, Linux only) the host webview is wrapped once in a `gtk::Overlay`, so no host reparenting happens in the middle of a session. Second, `browser_webview_open` runs `add_child` and the move into a `gtk::Fixed` inside one `run_on_main_thread` closure. That is possible because the runtime executes a user message inline when already on the main thread (`tauri-runtime-wry-2.11.1/src/lib.rs:239-248`). A pure function clamps the rectangle to the window and maps "under 2 pixels" to hide. Everything GTK is behind `#[cfg(target_os = "linux")]` with a `#[cfg(not(target_os = "linux"))]` stub that returns `Unsupported`.

Teardown: closing a tab closes the webview and removes its `GtkFixed` from the overlay. Hiding a child also hides its Fixed (or sizes the Fixed to the child), so an empty Fixed never captures clicks meant for the UI below, including the overlay that caused the hide.

- Alternative: wrap the host on the first child. Rejected: reparents the UI webview mid-session (flicker, focus loss).
- Alternative: wait for tauri 2.13 child bounds on Linux. Rejected for now: untested and an upgrade is its own decision. The shim sits behind one module, so deleting it later is cheap.
- Alternative: patch wry. Rejected: forks a dependency for a 40-line workaround.
- Alternative: size children through `set_bounds`. Rejected: measured as a no-op in 2.11.1.
- Note: `set_overlay_pass_through` on the Fixed may swallow mouse input over the child; the spike used synthetic input only. If real clicks fail, the Fixed gets the child's exact allocation and pass-through goes off. The walk covers this.

### D5. React pushes the slot rectangle, Rust applies it; overlay rules live in React

The rectangle sent to the backend is the rectangle of the active `WebviewSlot` element, not the dock or floating container that `BrowserHost` polls today (`BrowserHost.tsx:60-104`), because that container also holds the tab strip and the toolbar. `BrowserHost` keeps its per-frame poll, reads the slot element's rectangle, and pushes it only on change, coalesced to one invoke per frame, with a per-tab sequence number (D9). A pure helper `computeChildState(input) -> {visible, rect}` carries the rules: hide when the panel is not shown, when the slot is under 2 pixels, for a non-active tab, or when an overlay intersects.

The overlay scan runs on a `MutationObserver` flag. It queries `[role="dialog"]`, `[role="menu"]`, `[role="listbox"]`, `[data-slot="popover-content"]`, `[data-slot="dialog-content"]` and `[data-nergal-overlay]` for visible elements that intersect the slot. Excluded: the slot subtree and the browser's own floating panel (`panelId="browser"`, `BrowserFloating.tsx:113`; the `WebviewSlot` is portaled to `body`, so the panel is not its ancestor and would otherwise always cover its own page). The toolbar and tab strip are scanned, because the ports menu (`BrowserToolbar.tsx:146`) has no role and opens over the page. The ports menu, every `FloatingPanel` except the browser's, the which-key hint, the fullscreen terminal container (`Workspace.tsx:423`, `fixed inset-0 z-[60]`, marker only while fullscreen), the quake terminal root (`src/components/quake/QuakeTerminal.tsx:180`, `z-[45]`, marker only while it is mounted open), the right panel `TabBar` overflow list (`src/components/ui/TabBar.tsx:205`) and the top bar editors dropdown (`TopBar.tsx:777`) get `data-nergal-overlay`. The iframe sat at z 40 below both terminals, so without these markers the native page would be a regression over the terminal. Tooltips are not scanned: the tab strip and toolbar tooltips change from `side="bottom"` to `side="top"`, so hovering tabs never flickers the page.

Toasts: `Toaster` is bottom-right (`Workspace.tsx:464`) and would sit under a docked page, hiding every app toast including the soft-close Undo. Decision: while any child is visible the toaster position is `bottom-left` (derived from a `browserChildVisibleAtom`), otherwise `bottom-right`. The two browser notices (download refused, fallback) are also inline toolbar notices. Alternatives: hide the page for each toast (rejected: flicker); a permanent move to bottom-left (rejected: an app-wide visual change for a browser-only problem); leave toasts under the page (rejected: loses Undo). Reversible; a walk row checks it.

- Alternative: a list of "overlay open" atoms. Rejected: needs an edit per new overlay and misses portal menus.
- Alternative: shrink the child to the free part. Rejected: a partly covered page is cut at an arbitrary line and reflows.
- Alternative: draw a screenshot behind the overlay. Deferred: needs `webkit_web_view_get_snapshot` and a place to draw it.
- Alternative: scan tooltips. Rejected: hover flicker; they open upward instead.

### D6. Keys: intercept in GTK on the child, no OS-level global grabs

Evaluated two options for keeping Nergal shortcuts alive while a native page has focus.

Option A, kept from the iframe era: register OS-level global shortcuts (`browser.rs:30-44`) while the child holds focus. It grabs chords from other applications, depends on the X11 backend of `global-hotkey`, needs focus tracking to register and release, and covers only a fixed list of chords, not the leader or the rebindable registry. The spec would regress on "nergal shortcuts continue to function".

Option B, chosen: a `key-press-event` handler on the child widget (all of this section was reviewed twice; the chord set and focus rules below are the final decision). GTK runs a user handler before the class handler that forwards the key to WebKit, so returning "stop" keeps the key from the page. The frontend pushes `browser_webview_set_key_intercepts({chords})` whenever the shortcut registry or keymap changes. The set is narrow on purpose: the leader, `Ctrl+K`, `Ctrl+L`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+1..9`, the four zone-focus chords (`focus-left` `Alt+ArrowLeft`, `focus-right` `Alt+ArrowRight`, `focus-terminal` `Ctrl+Ñ`, `focus-panel` `Ctrl+{`; `shortcuts.ts:576-579`), the `Ctrl+Shift+<key>` surface chords, and the chords resolved outside the registry loop (`toggle-quake`, `open-shell-pane`, `useKeyboardShortcuts.ts:306-330`), plus the browser's own chords below. Everything else (`Ctrl+B`, `Ctrl+S`, `Ctrl+Enter`, `Ctrl+C/V/X/A/Z/Y`, `Ctrl+Shift+Z`) reaches the page, so `Ctrl+Enter` sends a GitHub comment and `Ctrl+B` bolds text. `Alt+ArrowLeft` and `Alt+ArrowRight` are zone-focus chords, so they are intercepted and never reach the page (user decision; the first version let them through, which contradicted its own zone-focus entry). A page that wants browser history on `Alt+Arrow` loses it while it has focus; the toolbar buttons and the history commands stay. `Ctrl+Shift+R` is both `revise-or-resolve` (`shortcuts.ts:778`) and the browser hard reload; while a browser page has focus the browser kind wins, and the shadow is declared in `docs/shortcuts.md`. Chords the app resolves by `e.key` (`ctrl+}` and `alt+}`) are keyed by DOM `code` in the pushed set: `{ctrl, shift, BracketRight}` and `{alt, shift, BracketRight}`, because `key_filter.rs` matches `code` from the hardware keycode. An AltGr-typed `}` on another layout therefore reaches the page; only the physical key is intercepted. Chords outside the set are a declared difference: the registry offers them elsewhere in the app, but not while a native page has focus (use the leader or click out). A pure module `key_filter.rs` maps the GDK hardware keycode to a DOM `code` (evdev table), builds a chord and decides: intercept when the chord is in the set, or when capture-next is on and the key is mapped.

Browser chords. `Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `F5`, `Ctrl+R`, `Ctrl+Shift+R` (hard reload; the iframe path left it free only for OS-level globals, `browser.rs:39-42`, but the registry binds it to `revise-or-resolve`, `shortcuts.ts:778`) and `Ctrl+Shift+0` mean browser actions in `BrowserHost.tsx:182-226`, but replayed on `window` they would hit the registry (`close-tab` decides by `focusZoneAtom`, which does not change when GTK focus enters the child, so `Ctrl+W` could soft-close the agent session; `F5` and `Ctrl+R` are not in the registry and would be dead). So `browser:child-key` for these eight chords is mapped explicitly to the same atom actions as `browser:intercepted-shortcut` and is never replayed on `window`. They go in the pushed set unconditionally.

Focus state machine. Each pushed chord carries a kind: `overlay` (the leader, `Ctrl+K`, the `Ctrl+Shift+<key>` surfaces: something opens in the host and usually closes again), `move` (`Ctrl+L`, the four zone-focus chords including `Alt+Arrow`, `Ctrl+}`, `toggle-quake`, `open-shell-pane`: focus is meant to leave the page) and `action` (the eight browser chords, the `Ctrl+Tab` family, `Ctrl+1..9`: no host UI opens). Moving GTK focus to the host webview makes WebKit hand keys to the DOM element that was active there before the user clicked into the page, which is normally the agent terminal textarea (`Workspace.tsx:426`), so the move happens only for `overlay` and `move` chords, never for `action` chords: after `F5` on a login page the next keystrokes still go to the password field. A new pure module `focus.rs` owns one value per tab, `Page | Host | HostHoldingPage`, and `step(state, event) -> (state, effect)` is the only writer. Events and results:
- `Intercept(overlay)`: `Page` becomes `HostHoldingPage` and the effect is `MoveToHost`; from `Host` it stays `Host` with `MoveToHost`.
- `Intercept(move)`: any state becomes `Host`, effect `MoveToHost` (remembered page focus is dropped).
- `Intercept(action)`: no change, no effect.
- `BeginHide{overlay: true}`: `Page` becomes `HostHoldingPage` (the `focus-out` that the hide itself causes is ignored); the other states stay. `BeginHide{overlay: false}` (panel closed, tab inactive, session switch) becomes `Host`.
- `Show`: `HostHoldingPage` becomes `Page` with effect `RestoreFocus`; the others have no effect.
- `ChildFocusIn` becomes `Page`. `ChildFocusOut` outside a hide becomes `Host`.
- `HostClick` (a `button-press-event` on the host widget), `UrlBarFocus` and `ReleaseFocus` become `Host` when the state is `HostHoldingPage`.
`browser_webview_release_focus` is the only focus call the frontend makes besides `focus_host` and `focus`: the URL bar `onFocus` and the end of a leader sequence that ran an action (not Esc) send it, so a leader action that focuses the terminal is not undone when the which-key hint closes and the page is shown. Keyboard activation of another browser tab (`Ctrl+Tab`, `Ctrl+W`, `Ctrl+1..9` landing on a browser tab) calls `browser_webview_focus` on the newly active tab, as a click does. A chord can open host UI and also change what is visible; `BeginHide{overlay:false}` then clears the memory, which is the intended outcome.
An intercepted key is emitted as `browser:child-key {code, key, ctrl, shift, alt, meta}`. The eight browser chords call the browser atom actions directly. Every other chord is replayed as a synthetic `keydown` on `document.body`, which bubbles to the capture-phase `window` handler (`useKeyboardShortcuts.ts:407`; it reads `event.code` and does not check `isTrusted`). It is not dispatched on `window`, because the handler treats `e.target` as an element and calls `.closest` without a guard (`useKeyboardShortcuts.ts:90`, `:147-219`, `:292-302`), which throws for `window` before the registry loop runs; it is not dispatched on `document.activeElement`, because an active terminal textarea would make `shouldYieldToAgent` (`:388`) hand the chord to the PTY when `keyboard_ownership` is `agent`. Those `closest` calls also go through an `elementOf(target)` helper (`src/lib/dom.ts`) that returns `null` for a non-Element target. There is no capture-next mode: after a leader press focus is already in the host, so the continuation key (even a plain letter) reaches it. No global grabs are registered for children; the iframe fallback keeps the old mechanism untouched.


- Alternative: keep Option A only. Rejected for the reasons above.
- Alternative: let Rust decide from a hard-coded chord list. Rejected: users rebind shortcuts (`keymap.ts`), so the frontend is the source of truth.
- Alternative: intercept every Ctrl chord. Rejected: it breaks copy, paste and select-all in pages.
- Risk: the chord push is asynchronous, so a rebinding takes effect a few milliseconds late; accepted. A hardware keycode with no DOM code is never intercepted.
- Also replaced: the `mouseleave` blur trick (`BrowserPanel.tsx:71`) is not needed; the child never captures focus from the keyboard path because shortcuts are intercepted, and `leave-notify-event` is not used.

Focus rules: the child is built with `.focused(false)` (`tauri-2.11.1/src/webview/mod.rs:1029`). `set_focus` runs on user or keyboard activation of a tab and when the state machine says `RestoreFocus`. Child focus is tracked in Rust from `focus-in-event` and `focus-out-event`; no focus event goes to the frontend. Registry lock rule: the registry `Mutex` is taken by main-thread handlers (`key-press-event`, focus, `download-started`) and by commands, so no code path holds it across `run_on_main_thread`, `with_webview` or a blocking engine getter; methods copy what they need and release it first.

### D7. Navigation, history and URL sync run on the engine and its signals

*Revision 2: `on_navigation`, `on_page_load` and `on_new_window` map to the WebKit `decide-policy`, `load-changed` and `create` signals. The URL sync sources and the allowed-scheme list are unchanged.*

Navigation commands (`browser_webview_navigate`, `_history`) are the only way the page changes URL from React. A React effect never compares `tab.url` with the page and navigates, because `page-event` writes `tab.url` and that would loop on every redirect. Page events come from three engine sources: `on_page_load` (Started and Finished), the `notify::uri` signal of the `WebView`, and the `changed` signal of its back-forward list. The last two cover `pushState`, `replaceState` and hash changes, which `on_page_load` does not (`wry-0.55.1/src/webkitgtk/mod.rs:470-483`). `can_back` and `can_forward` are read from the engine at each event. Events go to the main webview with `emit_to("main", ...)`.

`on_navigation` runs for subframes as well as the main frame, and wry's `decide-policy` handler passes only the URI (`wry-0.55.1/src/webkitgtk/mod.rs:548-575`; the `webkit2gtk` 2.0.2 bindings expose a target frame name but no main-frame flag). The policy is therefore one list for both: allow `http`, `https`, `about:blank`, `about:srcdoc`, `blob:` and `data:`, refuse everything else (`file:`, `javascript:`, `chrome:`, `ftp:`) and the app origin (D2). The URL bar and agent navigation keep the stricter `validate_url` (`browser.rs:64`) before they reach the engine, so a user cannot type a `data:` URL. A page that navigates its top frame to a `data:` or `blob:` URL is a residual case, accepted: WebKit already restricts top-level navigation to `data:`.

`on_new_window` denies the native window and opens a new Nergal tab (OAuth popups that depend on `window.opener` do not work, and the spec says so). Downloads: wry connects `download-started` on the shared `WebContext` once per webview, and tauri shares one `WebContext` per `data_directory` (`wry-0.55.1/src/webkitgtk/web_context.rs:307-317`, `tauri-runtime-wry-2.11.1/src/lib.rs:4792-4810`). With N tabs of a workspace there would be N handlers, N notices and handlers of closed tabs. The `on_download` callback gets only `(url, path)` (`tauri-runtime-wry-2.11.1/src/lib.rs:5009-5025`) and cannot say which webview started the download, so it is not used. The layout module connects `download-started` once per profile directory directly on the WebKit `WebContext` (through `with_webview`), cancels the download, and resolves the tab from `download.web_view()`; a download whose view is unknown is cancelled without a notice, so a closed first tab can never receive it.

- Alternative: keep `back` and `forward` stacks as the source of truth. Rejected: in-page navigation drifts from them.
- Alternative: a custom `decide-policy` through `with_webview` for main-frame detection. Deferred: the bindings show no main-frame flag, so it would guess; revisit if page-initiated `data:` top-level navigation matters.

### D8. Backend choice is per tab with a safe fallback, and the color scheme follows the render path

`browser_webview_supported` is `true` only on Linux. The frontend asks once. A per-tab flag `render: "webview" | "iframe"` lives in the browser store. A creation error sets it to `iframe` for that tab and shows one inline toolbar notice. The iframe component is extracted from `BrowserPanel.tsx` unchanged, so manual browsing on frozen targets does not regress.

Color scheme decision. The iframe path sets CSS `color-scheme` on the element (`BrowserPanel.tsx:61`), which controls `prefers-color-scheme` inside that frame. A child webview has no equivalent: injecting `color-scheme` into `documentElement` does not change media queries and is lost on every navigation, and forcing dark through GtkSettings is process-wide and would also restyle Nergal's own UI. So for a tab in a child webview the Sun and Moon toggle is hidden and the page follows the desktop preference that WebKitGTK reports. The toggle stays for iframe-rendered tabs. This is a deliberate loss: a control that does not do what it says is worse than no control.

- Alternative: inject `color-scheme` on every load and keep the toggle. Rejected: it only restyles built-in controls and unstyled pages, not sites that use media queries, so the toggle would mislead.
- Alternative: GtkSettings dark preference per toggle. Rejected: process-wide.
- Alternative: remove the iframe. Rejected: Windows and macOS stay on it, and a failed creation needs a path.
- Alternative: a settings flag. Rejected: the fallback already covers failure.

### D9. Ordering, idempotency, orphans and a resource cap

Tauri commands are `async` and not ordered. The registry is the single source of truth. A tab entry exists before the webview does (state `Pending`), holding the tab URL, the desired state (rectangle and visibility together), the last sequence number and the Rust-only `restore_focus` flag.

- State, not fields. The frontend sends the complete desired state in one call, `set_state {tab, rect, visible, seq}`, with one sequence number per tab. An older state is dropped, and because every state is complete, a dropped one never loses a rectangle (separate `set_bounds` and `set_visible` with one counter would leave the child at an old rectangle when the later call overtakes the earlier one).
- Actions, not state. `navigate`, `history`, `close`, `close_session` and `close_all` are never filtered by sequence.
- Placeholder entries. A `set_state` for a tab with no entry (it overtook `open`, because async commands are not ordered) upserts a placeholder that holds the desired state and sequence; `open` fills session, workspace and URL and keeps the placeholder's state when its sequence is newer. A placeholder never creates a webview and is dropped by `close`, `close_session` and `close_all`.
- Pending entries. `navigate` replaces the URL that creation loads. A `close` marks the entry `Closing`, and the creation closure closes the webview it just made. The main-thread closure always applies the latest desired state from the registry, so `open` finishing late shows or hides the child according to the newest state.
- `close_all` bumps a registry epoch. An `open` that began before it closes its own webview and returns `superseded`. The frontend awaits `close_all` at startup before its first `open`, which keeps StrictMode and Fast Refresh (mount, unmount, mount) from killing a webview that a second `open` reported as created.
- `open` is idempotent (`AlreadyExists` returns success), which absorbs StrictMode's double effect run (`src/main.tsx:21`) that would otherwise fail with `WebviewLabelAlreadyExists` and leave the tab in the iframe forever.
- Orphans: the BUG-01 handler reloads the main webview (`lib.rs:871-884`) and an HMR full reload does the same, so React loses its tabs while native children stay visible. The frontend calls `browser_webview_close_all` at startup (awaited before the first `open`). `BrowserHost` and `WebviewSlot` only hide on unmount, because `WebviewSlot` unmounts on every session switch and closing there would lose "Pages keep state across session switches"; a webview is closed only by the store's close-tab action (`browserCloseTabAction`) and by `close_session`. An `ErrorBoundary` unmounting `Workspace` (`App.tsx:246`) leaves hidden children that the next startup `close_all` removes.
- Current URL. The entry keeps `current_url`, written from the same `notify::uri` and page-load events that feed `browser:page-event`; `data:` crash pages never replace it. Crash reload and `Dormant` recreation load `current_url` (checked with `allow_navigation`, not `validate_url`, with the main-frame rule: the main frame refuses `data:` and `blob:` except Nergal's crash page, decided in the WebKit response policy through `is_main_frame_main_resource`, since the navigation action carries no frame kind; subframes still load both). Page events are coalesced per tab to one per 100 ms with the last state flushed, and titles are cut to 512 characters.
- Cap. Hidden children keep their web process alive for every session's tabs. The registry keeps at most 12 live webviews. Opening a 13th closes the least recently shown hidden one and marks it `Dormant` (entry and URL kept). Showing a `Dormant` tab recreates the webview inside the backend from the stored URL, so the frontend needs no new call. A dormant page loses its in-page state (scroll, forms), which is the cost of the cap.
- Crash loop. After 3 reloads in 60 seconds the backend loads a generated `data:` page ("This page crashed repeatedly. Reload from the toolbar.") that the navigation filter allows. The page event for it reports the original `current_url`, so the URL bar and `BrowserTab.url` never show the `data:` text, and `history reload` on an entry in the crash state navigates to `current_url` instead of reloading the crash page.

- Alternative: let the frontend serialize its calls. Rejected: it cannot order against the late completion of `open` on the backend.
- Alternative: one counter with separate `set_bounds` and `set_visible`. Rejected: loses the last rectangle when calls reorder.
- Alternative: let a reload keep the children and re-adopt them. Rejected: the tab list lives in React state that a reload discards.
- Alternative: no cap, only a risk note. Rejected: twenty open tabs across sessions would mean twenty web process pairs with no bound.

### D10. Main window lookups move off `get_webview_window`

Superseded by Revision 2: without Tauri child webviews `get_webview_window("main")` keeps working, and the call sites keep it.

With a `browser-<tab>` webview inside `main`, `window.is_webview_window()` is false because it needs every webview label to equal the window label (`tauri-2.11.1/src/window/mod.rs:1160-1162`), and `get_webview_window("main")` then returns `None` (`tauri-2.11.1/src/lib.rs:576-585`). Today four call sites use it: `commands/config_misc.rs:69` (the focus check before a desktop notification, which would fall back to "allowed" and notify while the window is focused), `notify.rs:106` (the tracker variant) and `lib.rs:491` (the second instance raising the window), plus `lib.rs:855` in setup (runs before any child exists, migrated anyway). They move to `get_window("main")` or `get_webview("main")`. The setup site needs both: `set_icon` is a `Window` method and `with_webview` (the BUG-01 handler, `lib.rs:876`) is a `Webview` method, so it takes `get_window("main")` for the icon and `get_webview("main")` for the handler. A source scan test fails when a non-test source calls `get_webview_window("main")`, so the next call site cannot reintroduce the bug. `browser_webview_focus_host` uses `get_webview("main")`.

- Alternative: leave the call sites and avoid a child in `main`. Rejected: the panel must live in the main window.

### D11. Smaller decisions

*Superseded by Revision 2 for the `add_child` bullet: the main-thread step builds a raw `WebView`. The `spawn_blocking` rule stays, because that step still blocks on the main thread.*

- `add_child` blocks on a channel for the main thread, so the command runs it in `spawn_blocking` and keeps the tokio worker free.
- Web-process crash reload: at most 3 per 60 seconds per child, then an error page; a deterministic crash cannot loop.
- Events to the frontend use `emit_to("main", ...)`, not a global emit.

### D12. `tauri` gains `unstable`, and it costs the window-edge resize

*Restored by Revision 3: `unstable` stays in production and Nergal's own `toplevel()` handler provides the edge resize. Revision 2 had dropped both, and that panics.*

`Window::add_child` is behind `unstable` (`#[cfg(all(desktop, feature = "unstable"))]`). The spike used a manual `Window`, so it could not see the other effect: with `unstable`, tauri-runtime-wry builds the config-created window's webview as `WebviewKind::WindowChild` instead of `WindowContent` (`tauri-runtime-wry-2.11.1/src/lib.rs:4680-4691`), and the undecorated edge-resize handler is attached only for `WindowContent` (`:5269-5277`). Nergal has `decorations: false, resizable: true` and no resize handles of its own, so the window could no longer be resized by dragging its edges (the Windows branch of that block is lost too, a frozen target). Tauri's own handler also assumes `webview.parent().parent()` is the `gtk::Window` and unwraps the downcast (`undecorated_resizing.rs:540-545`), which would panic with the host inside a `GtkOverlay`, so it cannot be reused as is. Decision: `layout_linux.rs` attaches our own handler to the host webview (`button-press-event`, `motion-notify-event`), walks up with `toplevel()`, shows the resize cursor in a border band and starts `begin_resize_drag` on a primary press there. The gate (task 1.2) first confirms the loss on a dev build, and a walk row drags a window edge. The risk is also API drift in a minor. The lockfile pins tauri and wry, and the change adds a test that creates a child through the mock runtime where possible plus the walk. Each tauri bump re-runs both.

- Alternative: use the raw `wry` child API without `unstable`. Rejected: Nergal would then bypass tauri's webview bookkeeping (events, labels, capabilities).

### D13. Extension points for phase 2 are built here, without agent behaviour

`browser-agent-tools` (phase 2) lists what it needs from this layer (`browser-agent-tools/implementation.md:61-67`). Phase 2 cannot edit this change's files, so it would patch them in its own group 9 after this change lands. That ordering risks a second pass over the registry, the single creation function and the layout `apply`. This change builds the seams instead, each with a Red test, and phase 2 only fills them in. None of them changes what a user sees.

- Sequences and readers. `Entry` gains `load_seq`, `commit_seq`, `url_seq` (all `u64`) and `loading`. They live on the entry, so they survive `Dormant` recreation. `load_seq` and `loading` follow the page-load `Started` and `Finished` events. `commit_seq` is bumped by `registry.bump_commit(tab) -> u64`, which `layout_linux.rs` calls from the engine `load-changed` signal on `Committed`, because tauri's page-load event has no commit step. `url_seq` is bumped inside `set_current_url(tab, url) -> bool`, and only when the URL changes; a generated `data:` crash page never bumps it. `load_state(tab) -> Option<LoadState {loading, load_seq, commit_seq, url_seq}>` reads all four under one lock. `registry.epoch()` is a public reader of the `close_all` epoch, and `exists(tab)` is true only for a `Pending`, `Live` or `Dormant` entry (false after `close`, `close_session` and `close_all`, and for a placeholder).
- Hooks. `ChildHooks` is a trait with two methods, `on_new_window(tab, url) -> bool` (true means the agent handled it) and `on_close_all()`. A `NoHooks` default is managed state; phase 2 replaces it. In the `on_new_window` handler the order is fixed: copy the tab id and URL out of the registry, release the lock, call the hook, and only when it returns false emit `browser:new-window`. The lock is never held across the hook or the emit, because the handler runs on the main thread. In `browser_webview_close_all` the order is: `registry.drain_all()` (bumps the epoch, returns the labels, lock released), close the webviews, then `on_close_all()`.
- One creation function. `create_child` is the only code that calls `add_child` (through `ChildHost::create`). `browser_webview_open`, the backend recreation of a `Dormant` tab and phase 2's `ensure_live` all call it. It takes a `CreateSpec` with the tab, session, profile directory, URL, rectangle and visibility, and runs the whole main-thread step (build, place in the `GtkFixed`, apply the latest desired state, honor `Closing` and the epoch). Phase 2 adds its script and engine attach inside the same closure by adding an `on_created` method to `ChildHooks`; this change does not define it.
- Eviction protection. `Entry` gains `agent_leases: u32` and `agent_pin: bool`. `evict_candidate()` skips an entry with `agent_leases > 0` or `agent_pin`, and returns `None` when every live hidden entry is protected. A user `open` then proceeds above the cap of 12 and never fails because of it. Nothing in this change raises a lease, so the cap behaves as before.
- Parked placement. A pure `effective_visibility(desired_visible, leases) -> Visible | Hidden | Parked` decides what `layout_linux.rs::apply` does: `Visible` places the `GtkFixed` at the rectangle, `Hidden` hides it, `Parked` keeps the child shown at a negative offset so the engine keeps rendering it off screen. Parking and unparking send no event to `focus.rs`. With zero leases `Parked` is unreachable at runtime in this change; the pure function and the fake host cover it.
- Window state. `ChildHost::window_active()` is true when the main window exists and is not minimized (`get_webview_window("main")` with `is_minimized`).

- Alternative: leave the hooks to phase 2's group 9. Rejected: the user asked to fold them, and a second edit of the registry and `create_child` is a second review of the lock rules of D6 and D9.
- Alternative: build `ensure_live` and the agent behaviour here. Rejected: it needs the mirror, permissions and the indicator, which are phase 2.

## Risks / Trade-offs

- [Linux child layout is hand-rolled] → one module, pure bounds core, a walk row at three window sizes, and a follow-up spike on tauri 2.13 to delete it.
- [Real mouse input blocked by overlay pass-through] → fallback layout in D4, walk row "click a link and type in a field with the real mouse".
- [Main window is a `WebviewWindow` built from config; the spike used a manual `Window` and host webview] → task 1.2 exercised, on the real main window, the host wrap in `setup` and the `GtkFixed` placement (results (a) and (b) still hold under Revision 2).
- [`unstable` removes the undecorated edge resize] → Revision 3: Nergal's own host handler; walk row W7.
- [Live webviews keep one web process each] → a cap of 12 live children; the least recently shown hidden one is closed and marked `Dormant`, recreated at its stored URL when shown (spec "Live webview cap").
- [App commands from a local origin skip the ACL] → D2: children cannot load the app origin; pure and runtime tests.
- [`get_webview_window("main")` returns `None` once a child exists] → retired by Revision 2: pages are raw WebKit views, so the lookups keep working and no call site migrates.
- [Overlay scan misses an overlay that has no role and no marker] → the walk lists the known overlays (palette, settings, confirm, popovers); new overlays add `data-nergal-overlay`.
- [Focus is stolen or lost] → D6: children are created unfocused, `set_focus` only on activation or to restore prior focus.
- [Races between open, bounds and visibility] → D9: registry as source of truth, sequence numbers, idempotent open.
- [Orphan children after a main-webview reload] → D9: `close_all` at startup.
- [GDK keycode to DOM code table is incomplete] → unmapped keys are never intercepted; the walk checks the leader and `Ctrl+K` from inside a page.
- [Intercept set is pushed asynchronously] → accepted for a few milliseconds after a leader press.
- [A child page crashes its web process] → the process pair is separate from the host's, so the host stays up. The child connects `web-process-terminated` and reloads, like `lib.rs:871-884`.
- [WebKit `prefers-color-scheme` is not per webview] → D8: the toggle is hidden for webview tabs and the page follows the desktop preference.
- [Subframes share the navigation filter with the main frame] → D7: one permissive list for non-http schemes; a walk row with an `srcdoc` iframe.
- [Shared `WebContext` multiplies download handlers] → D7: one handler per profile directory.
- [Profile directories grow without bound] → out of scope; listed as a follow-up (a "clear browsing data" action).
- [Webview zoom or display scale changes the CSS pixel to GTK pixel ratio] → the app has no zoom feature that the panel reads today; implementation verifies this and multiplies by the scale factor if one exists.
- [`unstable` API drift] → Revision 3 keeps `unstable`; the lockfile pins tauri 2.11.1 and each bump re-runs the walk.
- [Profile cookies readable through the agent file tools] → D3: the profile root sits inside `ctl/confine.rs` protected roots; a Red test fails if the two ever diverge.
- [A new Tauri command breaks the ledger test] → each `browser_webview_*` command gets a `TAURI_COMMANDS` row in the same change (tasks 4.3 and 4.6).
- [`Ctrl+Shift+R` hard reload hides `revise-or-resolve` while a page has focus] → declared shadow in `docs/shortcuts.md`; the user clicks out of the page, uses the palette or `Ctrl+L` first.
- [`Alt+Arrow` never reaches a page that uses it for history] → accepted by the user; the toolbar buttons and `Ctrl+L` stay.
- [Phase-2 seams are dead code until phase 2 lands] → each seam has a Red test, and the lease and `Parked` paths are exercised only by pure and fake-host tests in this change.

## Migration Plan

- No data migration. Existing browser atoms are unchanged. The per-tab `render` flag is derived at runtime and not persisted.
- Profile directories are created on first use.
- Rollback: set the backend selector to `iframe` for all tabs (one line in the store), or revert the change. The iframe component is unchanged.

## Open Questions

- Should a "clear browsing data" action ship in this change? Default: no (follow-up).
- Should an app ACL manifest replace the navigation filter of D2 as the main guard? Default: no, follow-up change.
- Is the hidden color scheme toggle for webview tabs acceptable? Reversible: a later spike may find a per-view API.

## Revision 1: Re-validation after FRI-687, FRI-688 and FRI-689

The plan was written at commit 71d99d90. FRI-687, FRI-688 and FRI-689 landed on this branch afterwards, and the staleness check of 2026-12-14 found four findings that change the plan. Nothing was built yet, so no task is reverted.

- Profile location (D3). Profiles move from the Tauri `app_data_dir()` to `dirs::data_dir()/nergal/browser-profiles`. FRI-689 file tools confine paths with `ctl/confine.rs`, whose protected roots hold `dirs::data_dir()/nergal` (`:19`, `:43-53`) and not the Tauri identifier directory, so an agent could have read page cookies. User decision. A Red test proves the profile root sits inside `protected_roots` and that the confinement refuses a path under it.
- Command ledger. `ctl/coverage_tests.rs:15-30` requires one `TAURI_COMMANDS` row for every command in `generate_handler!`. The 13 `browser_webview_*` commands had none, so the first build would have failed that test. Each gets a `NotAgentFacing` row with a reason, the precedent being `browser_register_shortcuts` at `ctl/coverage.rs:496-503`. A Red test lists them. No `ui_actions` row is needed: `open-browser` and `browser-focus-url` already exist (`ctl/coverage.rs:627-631`).
- Shortcuts (D6). `Alt+ArrowLeft` and `Alt+ArrowRight` are the `focus-left` and `focus-right` zone-focus chords (`shortcuts.ts:576-577`), so they are `move` chords that never reach the page; the first version listed them both as intercepted and as reaching the page. `Ctrl+Shift+R` was called free, but it is `revise-or-resolve` (`shortcuts.ts:778`); the browser kind now wins in `buildIntercepts` while a page has focus, and the shadow is declared in `docs/shortcuts.md`. `ctrl+}` and `alt+}` are resolved by `e.key` (`useKeyboardShortcuts.ts:306-330`), so they are pushed as `{ctrl, shift, BracketRight}` and `{alt, shift, BracketRight}`. User decisions for the first two.
- Dev-dependency. `tauri` with `features = ["test"]` joins `[dev-dependencies]` (`src-tauri/Cargo.toml:164`), needed by the capability runtime test.
- Missing prerequisite. `workspace_for_session` does not exist; it wraps `Database::find_session` (`db/sessions.rs:47`) and `Session.workspace_id` (`models.rs:55`).
- Anchors. `lib.rs` moved by about 7 to 50 lines (handler list `:534`, browser block `:822-828`, setup `:855`, BUG-01 `:871-884`, single instance `:491`), so every anchor in `implementation.md` is refreshed. The single-instance anchor was cited as `:484` and `:489`; it is `:491`. The main-window call sites are `commands/config_misc.rs:69`, `notify.rs:106`, `lib.rs:491` and `lib.rs:855` (D10).
- Agent-control consumers. `src/lib/ctl/layoutHandlers.ts:39,121-126,376-388` read `browserSessionsAtom` and `mode`, and `browserToggleModeAction` drives floating mode. `BrowserTab` stays additive: no field is renamed or removed, and `mode` keeps its meaning.
- Overlay marker. `CommandPalette.tsx:170,177` has no dialog role, so it gets `data-nergal-overlay` (already planned in task 6.4). ZenMode, MentionPicker, VaultNoteFinder and VaultSearchModal carry a role. Agent-initiated panel opens (`openPanel(type,{focus})`, `runAgentInitiated`, `shortcuts.ts:178-212`) do not move focus, so they raise no `Intercept` event.
- Note for FRI-690. When `browser_webview_app_port` hides the dev port from the ports chips, the ctl commands `browser.ports` and `browser.port-info` of `agent-control-integrations` (tasks 4.9 and 4.10) need the same filter. That change owns the decision; this one exposes the helper.
- Phase-2 hooks (D13). The four hooks that `browser-agent-tools` requested, plus the unsatisfied items (one `create_child`, lease and pin eviction, `effective_visibility` with `Parked`, `window_active()`), are built here with Red tests. Phase 2 no longer needs to edit this change's files for them.

## Revision 2: Pages are raw WebKit views, not Tauri child webviews

2026-12-15, before the layout task 4.7. A security review found, and the orchestrator verified in tauri 2.11.1, a way for a hostile page to read terminal screens. This revision changes how a page is built. The goal of the change stays the same.

**What changed.** A page is a `webkit2gtk::WebView` widget that Nergal builds and places. The crate is `webkit2gtk = "=2.0.2"`, wry's version, already a Linux dependency. Nergal puts the widget in a `gtk::Fixed` inside the `gtk::Overlay` around the host. There is no `add_child` and no Tauri `WebviewBuilder`, so the page has no Tauri IPC. The registry label `browser-<tab id>` stays as Nergal's own key.

**Why.**
- Every webview that `Window::add_child` creates gets Tauri's IPC injected in its main frame (`tauri-2.11.1/src/manager/webview.rs:166-199`).
- The command `plugin:__TAURI_CHANNEL__|fetch` skips the ACL, even for a remote origin (`tauri-2.11.1/src/webview/mod.rs:1823-1826`).
- Its data queue, `ChannelDataIpcQueue`, is global to the app and uses sequential ids. `fetch` removes an item by id and does not check the webview (`tauri-2.11.1/src/ipc/channel.rs:42,170-176,319-334`).
- Terminal `GridUpdate` frames larger than 8192 bytes of JSON travel through that queue. A hostile page in the browser panel could race the main webview and read terminal screens.
- Narrowing the capability to `webviews: ["main"]` does not close this path, because the command skips the ACL.

**Mapping from the Tauri child API to WebKit.**

| Need | Tauri child API (Revision 1) | Raw WebKit (Revision 2) |
|---|---|---|
| Profile | `data_directory` | One `WebContext` per profile directory, built with a `WebsiteDataManager` rooted there; `download-started` connects once on it |
| Navigation policy | `on_navigation` | `decide-policy` for the main frame and subframes; the same `policy.rs` list |
| New window | `on_new_window` | `NewWindowAction` in `decide-policy` runs the `on_new_window` hook; the `create` signal then returns none |
| Page load | `on_page_load` | `load-changed` with Started, Committed and Finished |
| History and reload | `with_webview` | Direct calls on the `WebView` |
| Focus | `.focused(false)` | Never call `grab_focus` on creation |

**Alternatives considered.**
- Keep `add_child` and move the terminal off `Channel`. Rejected: it is fragile. Every future `Channel` use, and every tauri bump, reopens the hole, and the exemption lives inside tauri.
- Wait for tauri v3, which removes the special case. Rejected: no release date, and the exposure exists today.

**Effect on decisions.**
- D1: one raw `WebView` per tab instead of one `add_child`. Lifecycle rules hold.
- D2: the navigation policy moves to `decide-policy`. The capability narrowing stays as defense in depth.
- D4: no vbox removal. The host wrap and the `GtkFixed` placement hold. Gate 1.2 results (a) and (b) still hold. Its result (c), the resize loss, is moot.
- D11: the `add_child` bullet no longer applies. `spawn_blocking` stays.
- D12: restored by Revision 3 (below): `unstable` stays in `[dependencies]` and Nergal's own handler provides the edge resize.
- D13: the hooks and `create_child` keep their shape. `create_child` builds a `WebView` and no longer calls `add_child`.
- Guard: task 4.8 adds `no_tauri_ipc_tests.rs`, which fails when the non-test sources of `browser_webview/` use `add_child`, `WebviewBuilder` or `WebviewWindowBuilder`.

**Note for phase 2 (`browser-agent-tools`).** Phase 2 must use WebKit equivalents of three Tauri hooks. `initialization_script_for_all_frames` becomes a `UserContentManager` user script per world. `on_page_load` becomes `load-changed`. `with_webview` becomes direct access to the stored `WebView`. This change does not edit `browser-agent-tools`.

## Revision 3: `unstable` stays, and Nergal resizes the window edges itself

2026-12-15, after the second review. Revision 2 dropped `unstable` so that tauri keeps its edge-resize handler. The review showed this aborts the app on the first left click.

**Why.**
- Without `unstable` the main webview is `WebviewKind::WindowContent`, so tauri attaches `undecorated_resizing::attach_resize_handler` to the host (`tauri-runtime-wry-2.11.1/src/lib.rs:5269-5277`).
- Its button-press handler runs `webview.parent().parent()` and unwraps the `gtk::Window` downcast (`undecorated_resizing.rs:544-546`, also `:584`).
- `wrap_host_once` puts the host in a `GtkOverlay`, so the grandparent is the `GtkBox`. The unwrap panics, and `panic = "abort"` ends the process.

**Decision.** `unstable` returns to `[dependencies]`. With it the main webview is `WindowChild` and tauri attaches no handler. This setup passed gate 1.2(c) on the real window. Nergal attaches its own handler to the host in `layout_linux.rs`:
- `motion-notify-event` shows the resize cursor in an 8 px edge band.
- `button-press-event` starts `begin_resize_drag` on a primary press in the band.
- Both run only when the window is undecorated, resizable, not maximized and not fullscreen.
- The toplevel comes from a checked `downcast`, never an unwrap. The handler stops propagation only when it starts a resize.
- The band hit-test is the pure `edge_resize::edge_at`.

Pages stay raw `WebView`s with no `add_child`, so the IPC guard and `no_tauri_ipc_tests.rs` hold. A guard test fails if `unstable` leaves `tauri` in `[dependencies]`.

**Alternative rejected.** Keep tauri's handler and avoid the overlay. Rejected: the overlay is what lets a page sit over the host.


## Revision 4: Ctrl+Tab in the browser chrome and https for a bare host

**What changed.** The walk of 2026-12-21 found two gaps. `Ctrl+Tab` with focus in the browser panel switched the right-panel tabs: the global `next-tab` handler sends the `panel` focus zone to the right-panel cycle, and only a chord that arrives from the page (`browser:child-key`) reaches the browser cycle. Typing `github.com` in the URL bar opened `http://github.com`: the URL bar input normalizer prefixed `http://` to every bare host.

**Decisions.**
- With keyboard focus inside the browser panel chrome and two or more browser tabs, `Ctrl+Tab` and `Ctrl+Shift+Tab` cycle the browser tabs. With one browser tab they keep cycling the right-panel tabs, so the user can still leave the browser from the keyboard. A pure helper picks the target from the focus zone, the chrome focus and the tab count. The comment in `BrowserHost.tsx` about OS capture swallowing the panel's own `Ctrl+Tab` stays true: that case had focus outside the browser.
- A bare host gets `https://`. A bare port, a loopback host (`localhost`, `127.0.0.0/8`, `[::1]`), a `.localhost` name and a private-network address (10/8, 172.16/12, 192.168/16) get `http://`, since local dev servers rarely serve TLS. The normalizer moves to `src/lib/browser/` so it is testable.

**Alternatives considered.**
- `Ctrl+Tab` always cycles browser tabs while the browser is the panel view: a single-tab browser would then trap the keyboard cycle.
- Try `https://` and fall back to `http://` on failure: it needs a probe request before each navigation and hides a downgrade from the user.

**Floating page blank (D7).** The walk found the page blank in floating mode. `BrowserFloating.tsx` stores its geometry under the panel id `"browser-v4"`, while `FloatingPanel.tsx` and `overlayBlock.ts` exempt the literal `"browser"`. The browser's own floating card therefore carried `data-nergal-overlay`, covered its own slot and hid the page on every frame. The unit test used the literal too, so it never saw the real id. One exported constant now feeds the three places, and the tests read it.

## Revision 5: A confirmation dialog takes the keyboard from the page

**What changed.** The walk re-check of 2026-12-21 found that an agent's confirmation dialog that opens while a page holds GTK focus leaves the keyboard in the page: Tab moved focus inside GitHub, and Escape and Ctrl+Enter reached the page until the user clicked the dialog. The dialog opens without a key press, so no intercepted chord moves focus to the main webview, and a page hidden under the dialog is parked off screen, not unmapped, so it keeps GTK focus.

**Decisions.**
- A new command `browser_webview_hold_page_focus { tab_id } -> bool` applies the existing `Intercept(Overlay)` event of the focus machine: from `Page` it moves GTK focus to the main webview, keeps the page memory and returns `true`; from `Host` or `HostHoldingPage` (an overlay already holds the page) it moves nothing and returns `false`, so the dialog never hands back a hold it does not own. It reuses the transition the leader and `Ctrl+K` already take from inside the page, so the machine gains no state.
- `ConfirmHost` calls it when the first dialog of the queue opens, for the active browser tab when that tab renders as a webview, and when the queue empties it calls `browser_webview_release_page_focus { tab_id }` if the hold returned `true`. That command steps a new `DialogClosed` event: from `HostHoldingPage` it restores page focus (only while the window is active, like `Show`), from any other state it does nothing. So a click in the main webview or the URL bar during the dialog, which already cleared the memory, keeps its focus (verify finding VW3-1: the first build forced the page through `focus_tab`). The hand-back covers a dialog that does not intersect the slot (the page never hides, so no `Show` restores it); when the dialog did hide the page, whichever of `Show` and `DialogClosed` comes first restores it and the other finds `Page` and does nothing.
- The frontend chains each hold after the previous release, because the two commands run on blocking threads that do not keep call order.
- The command is panel plumbing, `NotAgentFacing` in the ctl coverage ledger like `browser_webview_focus_host`.

```mermaid
sequenceDiagram
  participant Agent
  participant ConfirmHost
  participant Backend as Focus machine
  participant Page
  Agent->>ConfirmHost: confirm() (page has GTK focus)
  ConfirmHost->>Backend: hold_page_focus(tab)
  Backend->>Backend: Page -> HostHoldingPage
  Backend-->>ConfirmHost: true (GTK focus to main webview)
  Note over ConfirmHost: Tab, Esc, Ctrl+Enter reach the dialog
  ConfirmHost->>ConfirmHost: last dialog closes
  ConfirmHost->>Backend: release_page_focus(tab)
  Backend->>Page: HostHoldingPage -> Page (focus)
```

**Alternatives considered.**
- Move focus to the host on every overlay hide (`BeginHide { overlay: true }` from `Page`): it fixes only dialogs that intersect the slot, and a centered dialog next to a docked page does not.
- Call `browser_webview_focus_host` from `ConfirmHost` and guess page focus from `document.hasFocus()`: the guess is also false while the window is inactive, and the URL bar would then lose its focus to the page after the dialog.

## Revision 6: Ctrl+Shift+0 toggles dock and floating, and the palette returns focus to the terminal

**What changed.** The close checks of 2026-12-21 (walk rows W7 and W10) showed two expectations in the original spec and walk table that the app no longer has, independent of this change:
- The requirement "Panel expansion via existing ctrl+shift+0" assumed a global right-panel expand chord. That chord moved to `leader 0` in the shortcut restructure; `Ctrl+Shift+0` survives only as the browser `ToggleMode` chord, intercepted from inside the page (the native key filter) or as an OS global for the iframe fallback (`docs/shortcuts.md`, browser-iframe reserved set). From the panel chrome no handler exists, so the chord does nothing there.
- Row W7 expected focus to return to the git panel after the command palette closes. Dismissing the palette sends focus to the terminal prompt on purpose (`CommandPalette.tsx`, from the 2026-07 focus sweep), with or without a browser: a control run on deb13 with the browser closed gave the same `focus_zone` `terminal`. What this change owns is that the page does not take the focus back, which holds.

**Decisions.**
- The requirement is removed and replaced by "Ctrl+Shift+0 on the page toggles dock and floating", which states the real behavior: from the page it toggles the mode and the page follows the new slot within one frame; from the chrome it does nothing. Alternative considered: add a chrome handler so the chord also works from the URL bar. Rejected: the chrome is ordinary DOM, the registry has no `Ctrl+Shift+0` binding, and adding one would revive a global chord the shortcut restructure retired.
- Row W7's palette clause now expects the terminal, not the page. Alternative considered: make the palette restore the previous focus zone. Rejected for this change: it alters a palette behavior shared by every zone and belongs to its own change if wanted.

## Revision 7: Worktree and resume requests move beside the dock like the toasts

**What changed.** The user found on 2026-12-21 that the card holding agents' worktree-session and session-resume requests stays at the bottom-right while a page is open, so the native page covers it: a child webview paints above every DOM element, whatever its `z-index`.

**Decisions.**
- The card takes its side from the same rule as the toaster: bottom-left while any child webview is visible, bottom-right otherwise. One pure helper holds the rule and both the toaster position and the card class derive from it, so they cannot drift apart.
- Alternative considered: list the card as an overlay so it hides the page while open. Rejected: a request can stay pending for minutes, and hiding the page that long blocks the user's browsing; the toasts already set the beside-the-dock pattern.
- Alternative considered: move the card only when it intersects the slot. Rejected: in the dock the bottom-right corner always meets the slot, and a floating page can sit anywhere, so the toaster's simpler count-based rule is kept for consistency.


## Revision 8: The page's own dialogs answer the mouse (walk finding, 2026-12-21)

The walk found that WebKit's in-page script dialog ("JavaScript - <origin>", "Close") ignores mouse clicks while Enter closes it; the user confirmed it with a real mouse. Root cause (proved with a standalone probe that mirrors the layout, report in the work folder): WebKitGTK 2.50 adds the dialog as a `GtkEventBox` child of the `WebView` (`WebKitWebViewDialog.cpp:39`, `WebKitWebViewBase.cpp:718-723`), so the dialog and its buttons have their own GdkWindows. GDK 3.24 computes the point under the pointer inside a pass-through window relative to that window, not to the `WebView`, before searching the `WebView`'s subwindows (`gdkwindow.c` `point_in_input_window` and `_gdk_window_find_descendant_at`), so every dialog subwindow is hit-tested at a point shifted by the `WebView`'s offset inside its `GtkFixed`. The click then lands on the `WebView`, whose `button_press` drops it while a dialog is up (`WebKitWebViewBase.cpp:1363`). Page content works because it has no subwindows. Nergal's `Fixed` fills the overlay with pass-through on and puts the `WebView` at the slot origin, which is exactly the shift; the same cause hits `confirm`, `prompt`, leave-page and HTTP sign-in dialogs.

The fix is the fallback D4 already named, without turning pass-through off: the `WebView` sits at (0,0) of its `Fixed`, and the overlay gives the `Fixed` the slot rectangle through `get-child-position`, so the shift is zero. `place` stores the new rectangle and queues a resize instead of `fixed.move_`. Pass-through stays on, so a hidden or empty `Fixed` still never captures host clicks; a parked rectangle at y = -10000 is expressible (margins are not, they cannot be negative). Probe: Nergal's layout lost the click (GDK reported the hit 300,150 off, the slot origin); pass-through off, the `WebView` at (0,0), and this fix all closed the dialog; a button-press handler or `grab_focus` changed nothing. The geometry rule lives in a pure function so a test can hold it without a display.

A side observation, not a defect: while a script dialog is open the web process waits for the answer, so a window shrink shows black in the slot until the dialog closes.
