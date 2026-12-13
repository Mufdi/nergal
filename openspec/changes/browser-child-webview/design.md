## Context

The panel renders one `<iframe>` per tab inside a singleton `BrowserHost` that floats over a dock or floating slot (`src/components/browser/BrowserHost.tsx:228`, `BrowserPanel.tsx:51`). Two limits follow from the iframe. Nergal cannot run code in a cross-origin page, and sites that send `x-frame-options` or a frame CSP refuse to load. Both block FRI-691 phase 2, where an agent reads and operates the page.

The 2026-12-12 spike (WebKitGTK 2.50.4, tauri 2.11.1, wry 0.55.1) measured the replacement on this machine. A child webview built with `Window::add_child` loads `https://github.com/login`, which an iframe cannot. `data_directory` isolates cookies and storage. A distinct `data_directory` also starts its own `WebKitNetworkProcess` and `WebKitWebProcess`, so a page crash no longer grays the host (BUG-01, `lib.rs:841`). The spike also found that on Linux `add_child` ignores the requested position and size: every child goes into the window's `default_vbox` and shares the height. A `gtk::Overlay` with a `gtk::Fixed` fixes it (about 40 lines, verified). A child webview is a native widget, so no React element can draw over it. Creating a child steals focus, and reparenting drops it.

The branch also carries `agent-control-foundation` (FRI-687). It does not touch the browser panel. It shares `lib.rs` (invoke handler list, state wiring) with this change; the overlap is listed in `implementation.md`.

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
    C["commands: open / set_bounds / set_visible / navigate / close"]
    R["Registry: tab id -> label, workspace, desired state"]
    B["pure: bounds clamp, profile path, nav policy"]
    L["layout (Linux): GtkOverlay + GtkFixed, main thread"]
    E["events: page-event, child-key, new-window"]
  end
  CW["child webview (WebKitGTK, own profile and processes)"]
  S -- "rect via ResizeObserver + rAF" --> H
  H -- "invoke" --> C
  P -- "invoke" --> C
  C --> R
  C --> B
  C -- "run_on_main_thread" --> L --> CW
  CW -- "on_navigation / on_page_load / focus signals" --> E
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
  participant W as child webview
  R->>C: open {session, tab, workspace, url, rect}
  C->>C: validate url, workspace id, profile path
  C->>M: add_child(label, data_directory, on_navigation, on_page_load, on_new_window, on_download)
  M->>W: create
  M->>M: layout: wrap host in Overlay (first child), move child into Fixed at rect
  M->>W: set_focus (restores focus lost by reparent)
  C-->>R: ok
  W-->>R: browser:page-event (loading, url, title, can_back, can_forward)
  R->>C: set_bounds {tab, rect} on every layout change
  R->>C: set_visible {tab, visible} when overlay or tab state changes
```

## Decisions

### D1. Child webview per tab, created lazily, closed with the tab

One `add_child` per non-blank tab, created when the tab first has a real URL while its panel is shown. The registry maps `tab id` to the label `browser-<tab id>`. Closing a tab or session closes the webview. A blank tab owns none, so the blank homepage stays plain React.

- Alternative: one child webview shared by all tabs, navigated on tab switch. Rejected: loses scroll position and SPA state on every switch, which the iframe path keeps today.
- Alternative: create every tab's webview at app start. Rejected: each webview costs a process pair and memory for tabs the user may never open.
- Alternative: keep creating on the frontend through the JS `Webview` API. Rejected: it needs window and webview capabilities for the main webview, which widens the main capability for nothing.

### D2. The child cannot reach the app origin; the capability is scoped by webview label

Verified against tauri 2.11.1. `resolve_access` matches a capability's `webviews` against the webview label and `windows` against the window label (`tauri-2.11.1/src/ipc/authority.rs:459-460`), so `webviews: ["main"]` applies to the config-created `main` window and does not cover `browser-*` children. That closes the plugin-command path only. App commands behave differently: when the app has no ACL manifest (`src-tauri/build.rs` calls `tauri_build::build()` with no manifest), a request from a local origin skips the ACL check entirely (`tauri-2.11.1/src/webview/mod.rs:1823`, condition `plugin_command.is_some() || has_app_acl_manifest || !is_local`). `is_local_url` counts everything under `devUrl` and the `tauri` protocol as local (`webview/mod.rs:1698-1715`). So in a dev build a child that loads `http://localhost:1420/...` can invoke every Nergal command (PTY, git, trackers), and `BlankHomepage` even offers that port as a chip. The first version of this plan claimed the capability change mitigated this; it does not.

The fix is in the navigation filter. `on_navigation` for children refuses the app origin: the `devUrl` origin and everything under the `tauri` protocol (`is_app_origin(url, dev_url)` in `policy.rs`, `dev_url` from `app.config().build.dev_url`). The ports chip filters the same port. The capability still changes to `webviews: ["main"]` as defense in depth for plugin commands.

- Alternative: add an app ACL manifest so app commands are checked against capabilities. Rejected here: it touches every command and the build script, a change of its own. Recorded as a follow-up; with it the navigation filter becomes defense in depth.
- Alternative: leave `windows: ["main"]` and rely on remote-origin denial. Rejected: it does not stop the dev-URL case above.
- Alternative: create the child in a separate window. Rejected: the panel must stay inside the main window.
- Test plan: the capability test (static, no `remote`, no `windows`, `webviews == ["main"]`) is kept. The runtime test is rewritten to fail before the change: a plugin command from a `browser-bt-1` webview with an app-origin request URL must be denied while the same call from `main` is allowed (this fails with `windows: ["main"]`, which matches by window). A second test records that an app command from an app-origin request is allowed, to document the hole that `is_app_origin` closes. A pure test covers `is_app_origin` for `http://localhost:1420/x`, `tauri://localhost/`, `http://localhost:5173/`, and `https://example.com`.

### D3. Profile isolation: one `data_directory` per workspace, derived from the session

`D/browser-profiles/<workspace id>` under the app data directory. The backend derives the workspace id from the session id through the database (`sessions.workspace_id`) and takes no workspace id from the frontend, so a session and its profile cannot disagree. This matters for the permissions of `browser-agent-tools`. The id is validated to `[A-Za-z0-9_-]+` before it joins a path. Sessions of one workspace share cookies, so a login survives across sessions of that project. Nergal's own webview never shares storage with any page.

- Alternative: one profile per session. Rejected: the user logs in again in every session.
- Alternative: one global profile. Rejected: pages of unrelated projects share cookies and storage.
- Alternative: an ephemeral profile per webview. Rejected: no login persistence.
- Alternative: trust the `workspace_id` that the frontend sends. Rejected: nothing keeps it aligned with the session.
- Trade-off stated: an agent in a workspace will later see the logins the user made in that workspace's browser (FRI-691 phase 2, gated by its permission).

### D4. Linux layout module: wrap the host once at startup, create and place in one main-thread step

`add_child` puts the child in the window's `default_vbox` with `pack_start(expand, fill)` (`wry-0.55.1/src/webkitgtk/mod.rs:596-600`). If creation and placement were two main-thread jobs, a GTK frame could run between them with the host webview at half height, which flickers and sends a resize (SIGWINCH) to the agent's terminal PTY. Two rules avoid it. First, at startup (in `setup`, Linux only) the host webview is wrapped once in a `gtk::Overlay`, so no host reparenting happens in the middle of a session. Second, `browser_webview_open` runs `add_child` and the move into a `gtk::Fixed` inside one `run_on_main_thread` closure. That is possible because the runtime executes a user message inline when already on the main thread (`tauri-runtime-wry-2.11.1/src/lib.rs:239-248`). A pure function clamps the rectangle to the window and maps "under 2 pixels" to hide. Everything GTK is behind `#[cfg(target_os = "linux")]` with a `#[cfg(not(target_os = "linux"))]` stub that returns `Unsupported`.

Teardown: closing a tab closes the webview and removes its `GtkFixed` from the overlay. Hiding a child also hides its Fixed (or sizes the Fixed to the child), so an empty Fixed never captures clicks meant for the UI below, including the overlay that caused the hide.

- Alternative: wrap the host on the first child. Rejected: reparents the UI webview mid-session (flicker, focus loss).
- Alternative: wait for tauri 2.13 child bounds on Linux. Rejected for now: untested and an upgrade is its own decision. The shim sits behind one module, so deleting it later is cheap.
- Alternative: patch wry. Rejected: forks a dependency for a 40-line workaround.
- Alternative: size children through `set_bounds`. Rejected: measured as a no-op in 2.11.1.
- Note: `set_overlay_pass_through` on the Fixed may swallow mouse input over the child; the spike used synthetic input only. If real clicks fail, the Fixed gets the child's exact allocation and pass-through goes off. The walk covers this.

### D5. React pushes the slot rectangle, Rust applies it; overlay rules live in React

The rectangle sent to the backend is the rectangle of the active `WebviewSlot` element, not the dock or floating container that `BrowserHost` polls today (`BrowserHost.tsx:65-82`), because that container also holds the tab strip and the toolbar. `BrowserHost` keeps its per-frame poll, reads the slot element's rectangle, and pushes it only on change, coalesced to one invoke per frame, with a per-tab sequence number (D9). A pure helper `computeChildState(input) -> {visible, rect}` carries the rules: hide when the panel is not shown, when the slot is under 2 pixels, for a non-active tab, or when an overlay intersects.

The overlay scan runs on a `MutationObserver` flag. It queries `[role="dialog"]`, `[role="menu"]`, `[role="listbox"]`, `[role="tooltip"]`, `[data-slot="popover-content"]`, `[data-slot="dialog-content"]`, `[data-slot="tooltip-content"]` and `[data-nergal-overlay]` for visible elements that intersect the slot. Only the slot subtree is excluded; the toolbar, tab strip and host wrapper are scanned, because the ports menu of the toolbar (`BrowserToolbar.tsx:145`) has no role and opens over the page, and the tab strip tooltips use `side="bottom"`. The ports menu, `FloatingPanel` (scratchpad, quick capture, tracker details) and the which-key hint get `data-nergal-overlay`. Toasts are not scanned (`Toaster` is bottom-right, `Workspace.tsx:434`); the two notices this change needs (download refused, fallback) are inline toolbar notices instead of toasts, so they stay visible.

- Alternative: a list of "overlay open" atoms. Rejected: needs an edit per new overlay and misses portal menus.
- Alternative: shrink the child to the free part. Rejected: a partly covered page is cut at an arbitrary line and reflows.
- Alternative: draw a screenshot behind the overlay. Deferred: needs `webkit_web_view_get_snapshot` and a place to draw it.
- Alternative: hide the page for every toast. Rejected: it would flicker the page.

### D6. Keys: intercept in GTK on the child, no OS-level global grabs

Evaluated two options for keeping Nergal shortcuts alive while a native page has focus.

Option A, kept from the iframe era: register OS-level global shortcuts (`browser.rs:30-44`) while the child holds focus. It grabs chords from other applications, depends on the X11 backend of `global-hotkey`, needs focus tracking to register and release, and covers only a fixed list of chords, not the leader or the rebindable registry. The spec would regress on "nergal shortcuts continue to function".

Option B, chosen: a `key-press-event` handler on the child widget. GTK runs a user handler before the class handler that forwards the key to WebKit, so returning "stop" keeps the key from the page. The frontend pushes `browser_webview_set_key_intercepts({chords, page_editing_deny})` whenever the shortcut registry or keymap changes. A pure module `key_filter.rs` maps the GDK hardware keycode to a DOM `code` (evdev table), builds a chord and decides: intercept when the chord is in the set and not in the editing deny list (`Ctrl+C/V/X/A/Z/Y`, `Ctrl+Shift+Z`), or when capture-next is on. While `leaderPendingAtom` is set (`src/stores/leader.ts:20`) the frontend asks for capture-next so the continuation key, even a plain letter, is intercepted. An intercepted key is emitted as `browser:child-key {code, key, ctrl, shift, alt, meta}` and the frontend replays it as a synthetic `keydown` on `window`, which `useKeyboardShortcuts.ts:407` already handles in capture phase with `event.code` and no `isTrusted` check. `Ctrl+L` is a chord in the set whose handler also moves GTK focus to the host. No global grabs are registered for children; the iframe fallback keeps the old mechanism untouched.

- Alternative: keep Option A only. Rejected for the reasons above.
- Alternative: let Rust decide from a hard-coded chord list. Rejected: users rebind shortcuts (`keymap.ts`), so the frontend is the source of truth.
- Alternative: intercept every Ctrl chord. Rejected: it breaks copy, paste and select-all in pages.
- Risk: the push is asynchronous. A key typed in the few milliseconds after a leader press may escape capture-next; accepted. A hardware keycode with no DOM code is never intercepted.
- Also replaced: the `mouseleave` blur trick (`BrowserPanel.tsx:71`) is not needed; the child never captures focus from the keyboard path because shortcuts are intercepted, and `leave-notify-event` is not used.

Focus rules: the child is built with `.focused(false)` (`tauri-2.11.1/src/webview/mod.rs:1029`). `set_focus` runs only when the user activates the tab, or to restore focus after a hide when the child held focus before it. Focus changes are tracked from `focus-in-event` and `focus-out-event` on the child widget.

### D7. Navigation, history and URL sync run on the engine and its signals

Navigation commands (`browser_webview_navigate`, `_history`) are the only way the page changes URL from React. A React effect never compares `tab.url` with the page and navigates, because `page-event` writes `tab.url` and that would loop on every redirect. Page events come from three engine sources: `on_page_load` (Started and Finished), the `notify::uri` signal of the `WebView`, and the `changed` signal of its back-forward list. The last two cover `pushState`, `replaceState` and hash changes, which `on_page_load` does not (`wry-0.55.1/src/webkitgtk/mod.rs:470-483`). `can_back` and `can_forward` are read from the engine at each event. Events go to the main webview with `emit_to("main", ...)`.

`on_navigation` runs for subframes as well as the main frame, and wry's `decide-policy` handler passes only the URI (`wry-0.55.1/src/webkitgtk/mod.rs:548-575`; the `webkit2gtk` 2.0.2 bindings expose a target frame name but no main-frame flag). The policy is therefore one list for both: allow `http`, `https`, `about:blank`, `about:srcdoc`, `blob:` and `data:`, refuse everything else (`file:`, `javascript:`, `chrome:`, `ftp:`) and the app origin (D2). The URL bar and agent navigation keep the stricter `validate_url` (`browser.rs:64`) before they reach the engine, so a user cannot type a `data:` URL. A page that navigates its top frame to a `data:` or `blob:` URL is a residual case, accepted: WebKit already restricts top-level navigation to `data:`.

`on_new_window` denies the native window and opens a new Nergal tab (OAuth popups that depend on `window.opener` do not work, and the spec says so). Downloads: wry connects `download-started` on the shared `WebContext` once per webview, and tauri shares one `WebContext` per `data_directory` (`wry-0.55.1/src/webkitgtk/web_context.rs:307-317`, `tauri-runtime-wry-2.11.1/src/lib.rs:4792-4810`). With N tabs of a workspace there would be N handlers, N notices and handlers of closed tabs. The handler is registered once per profile directory and routes by the webview that started the download.

- Alternative: keep `back` and `forward` stacks as the source of truth. Rejected: in-page navigation drifts from them.
- Alternative: a custom `decide-policy` through `with_webview` for main-frame detection. Deferred: the bindings show no main-frame flag, so it would guess; revisit if page-initiated `data:` top-level navigation matters.

### D8. Backend choice is per tab with a safe fallback, and the color scheme follows the render path

`browser_webview_supported` is `true` only on Linux. The frontend asks once. A per-tab flag `render: "webview" | "iframe"` lives in the browser store. A creation error sets it to `iframe` for that tab and shows one inline toolbar notice. The iframe component is extracted from `BrowserPanel.tsx` unchanged, so manual browsing on frozen targets does not regress.

Color scheme decision. The iframe path sets CSS `color-scheme` on the element (`BrowserPanel.tsx:61`), which controls `prefers-color-scheme` inside that frame. A child webview has no equivalent: injecting `color-scheme` into `documentElement` does not change media queries and is lost on every navigation, and forcing dark through GtkSettings is process-wide and would also restyle Nergal's own UI. So for a tab in a child webview the Sun and Moon toggle is hidden and the page follows the desktop preference that WebKitGTK reports. The toggle stays for iframe-rendered tabs. This is a deliberate loss: a control that does not do what it says is worse than no control.

- Alternative: inject `color-scheme` on every load and keep the toggle. Rejected: it only restyles built-in controls and unstyled pages, not sites that use media queries, so the toggle would mislead.
- Alternative: GtkSettings dark preference per toggle. Rejected: process-wide.
- Alternative: remove the iframe. Rejected: Windows and macOS stay on it, and a failed creation needs a path.
- Alternative: a settings flag. Rejected: the fallback already covers failure.

### D9. Ordering, idempotency and orphans

Tauri commands are `async` and not ordered, so two `set_bounds` can apply in reverse and `open` can finish after the user opened the palette. The registry is the single source of truth. A tab entry exists before the webview does (state `Pending`), holding the desired rectangle, visibility, focus-restore flag and the last sequence number. Every command carries a per-tab sequence number from the frontend and is dropped when older than the last applied. The main-thread closure that applies layout reads the latest desired state from the registry, never the argument it was called with, so `open` finishing late shows or hides the child according to the newest state. `open` is idempotent: an entry that exists returns success, which also absorbs React StrictMode's double effect run in development (`src/main.tsx:21`), where a second `add_child` would otherwise fail with `WebviewLabelAlreadyExists` and leave the tab in the iframe forever.

Orphans: the BUG-01 handler reloads the main webview (`lib.rs:849-855`) and an HMR full reload does the same, so React loses its tabs while native children stay visible over the new UI. The frontend calls `browser_webview_close_all` at startup, and `BrowserHost` hides every child on unmount, which also covers an `ErrorBoundary` unmounting `Workspace` (`App.tsx:246`).

- Alternative: let the frontend serialize its calls. Rejected: it cannot order against the late completion of `open` on the backend.
- Alternative: let a reload keep the children and re-adopt them. Rejected: the tab list lives in React state that a reload discards.

### D10. Main window lookups move off `get_webview_window`

With a `browser-<tab>` webview inside `main`, `window.is_webview_window()` is false because it needs every webview label to equal the window label (`tauri-2.11.1/src/window/mod.rs:1160-1162`), and `get_webview_window("main")` then returns `None` (`tauri-2.11.1/src/lib.rs:576-585`). Today three call sites use it: `commands/config_misc.rs:67` (the focus check before a desktop notification, which would fall back to "allowed" and notify while the window is focused), `notify.rs:106` (the tracker variant) and `lib.rs:484` (the second instance raising the window), plus `lib.rs:828` in setup (runs before any child exists, migrated anyway). They move to `get_window("main")` or `get_webview("main")`. A source scan test fails when a non-test source calls `get_webview_window("main")`, so the next call site cannot reintroduce the bug. `browser_webview_focus_host` uses `get_webview("main")`.

- Alternative: leave the call sites and avoid a child in `main`. Rejected: the panel must live in the main window.

### D11. Smaller decisions

- `add_child` blocks on a channel for the main thread, so the command runs it in `spawn_blocking` and keeps the tokio worker free.
- Web-process crash reload: at most 3 per 60 seconds per child, then an error page; a deterministic crash cannot loop.
- Events to the frontend use `emit_to("main", ...)`, not a global emit.

### D12. `tauri` gains `unstable`

`Window::add_child` is behind `unstable` (`#[cfg(all(desktop, feature = "unstable"))]`). The feature changes nothing else the spike observed. The risk is API drift in a minor. The lockfile pins tauri and wry, and the change adds a test that creates a child through the mock runtime where possible plus the walk. Each tauri bump re-runs both.

- Alternative: use the raw `wry` child API without `unstable`. Rejected: Nergal would then bypass tauri's webview bookkeeping (events, labels, capabilities).

## Risks / Trade-offs

- [Linux child layout is hand-rolled] → one module, pure bounds core, a walk row at three window sizes, and a follow-up spike on tauri 2.13 to delete it.
- [Real mouse input blocked by overlay pass-through] → fallback layout in D4, walk row "click a link and type in a field with the real mouse".
- [Main window is a `WebviewWindow` built from config; the spike used a manual `Window` and host webview] → task 1 creates a child on the real main window before anything else is built, and stops the change if `add_child` fails there.
- [App commands from a local origin skip the ACL] → D2: children cannot load the app origin; pure and runtime tests.
- [`get_webview_window("main")` returns `None` once a child exists] → D10: migrate three call sites, scan test, walk row.
- [Overlay scan misses an overlay that has no role and no marker] → the walk lists the known overlays (palette, settings, confirm, popovers); new overlays add `data-nergal-overlay`.
- [Focus is stolen or lost] → D6: children are created unfocused, `set_focus` only on activation or to restore prior focus.
- [Races between open, bounds and visibility] → D9: registry as source of truth, sequence numbers, idempotent open.
- [Orphan children after a main-webview reload] → D9: `close_all` at startup and on host unmount.
- [GDK keycode to DOM code table is incomplete] → unmapped keys are never intercepted; the walk checks the leader and `Ctrl+K` from inside a page.
- [Intercept set is pushed asynchronously] → accepted for a few milliseconds after a leader press.
- [A child page crashes its web process] → the process pair is separate from the host's, so the host stays up. The child connects `web-process-terminated` and reloads, like `lib.rs:841`.
- [WebKit `prefers-color-scheme` is not per webview] → D8: the toggle is hidden for webview tabs and the page follows the desktop preference.
- [Subframes share the navigation filter with the main frame] → D7: one permissive list for non-http schemes; a walk row with an `srcdoc` iframe.
- [Shared `WebContext` multiplies download handlers] → D7: one handler per profile directory.
- [Profile directories grow without bound] → out of scope; listed as a follow-up (a "clear browsing data" action).
- [Webview zoom or display scale changes the CSS pixel to GTK pixel ratio] → the app has no zoom feature that the panel reads today; implementation verifies this and multiplies by the scale factor if one exists.
- [`unstable` API drift] → D12.

## Migration Plan

- No data migration. Existing browser atoms are unchanged. The per-tab `render` flag is derived at runtime and not persisted.
- Profile directories are created on first use.
- Rollback: set the backend selector to `iframe` for all tabs (one line in the store), or revert the change. The iframe component is unchanged.

## Open Questions

- Should a "clear browsing data" action ship in this change? Default: no (follow-up).
- Should an app ACL manifest replace the navigation filter of D2 as the main guard? Default: no, follow-up change.
- Is the hidden color scheme toggle for webview tabs acceptable? Reversible: a later spike may find a per-view API.
