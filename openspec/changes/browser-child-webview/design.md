## Context

The panel renders one `<iframe>` per tab inside a singleton `BrowserHost` that floats over a dock or floating slot (`src/components/browser/BrowserHost.tsx:228`, `BrowserPanel.tsx:51`). Two limits follow from the iframe. Nergal cannot run code in a cross-origin page, and sites that send `x-frame-options` or a frame CSP refuse to load. Both block FRI-691 phase 2, where an agent reads and operates the page.

The 2026-12-12 spike (WebKitGTK 2.50.4, tauri 2.11.1, wry 0.55.1) measured the replacement on this machine. A child webview built with `Window::add_child` loads `https://github.com/login`, which an iframe cannot. `data_directory` isolates cookies and storage. A distinct `data_directory` also starts its own `WebKitNetworkProcess` and `WebKitWebProcess`, so a page crash no longer grays the host (BUG-01, `lib.rs:841`). The spike also found that on Linux `add_child` ignores the requested position and size: every child goes into the window's `default_vbox` and shares the height. A `gtk::Overlay` with a `gtk::Fixed` fixes it (about 40 lines, verified). A child webview is a native widget, so no React element can draw over it. Creating a child steals focus, and reparenting drops it.

The branch also carries `agent-control-foundation` (FRI-687). It does not touch the browser panel. It shares `lib.rs` (invoke handler list, state wiring) with this change; the overlap is listed in `implementation.md`.

## Goals / Non-Goals

**Goals:**
- Child webview per non-blank tab on Linux, with a per-workspace isolated profile, its own label and no capability.
- Correct geometry on Linux through a small GTK layout module, driven by bounds that React pushes.
- Hide the page while a React overlay intersects it, show it again after.
- Focus and shortcut behavior that lets the user leave the page with the keyboard.
- Manual browsing keeps working. The iframe stays as the fallback.
- Pure, unit-tested seams for everything that is not a real widget.

**Non-Goals:**
- Any agent tool, snapshot script, permission or indicator (phase 2).
- A static snapshot placeholder while the page is hidden (follow-up).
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
    E["events: page-event, child-focus, new-window"]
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

### D2. The child has its own label and matches no capability, and the main capability is scoped by webview label

The child label starts with `browser-`. `capabilities/default.json` today scopes by `windows: ["main"]`. Tauri matches `windows` against the window label, and a child webview lives inside window `main`. The spike showed the invoke denied from remote origins, which is the origin check and not the label check. To avoid depending on one layer, the capability changes to `webviews: ["main"]` (the main webview's label is `main`), and no `remote` key exists. A static test parses the capability files, and a runtime test with the mock runtime sends an invoke from a `browser-*` label and a remote origin.

- Alternative: leave `windows: ["main"]` and rely on the remote-origin denial. Rejected: one dev-server page on the same host as the dev URL (`pnpm tauri dev`) would count as local.
- Alternative: create the child in a separate window. Rejected: it is a different window to place, focus and close, and the panel must stay inside the main window.
- Risk if `webviews` scoping is not honored for the main window at runtime: the walk row "app still works" catches it at once, and the change reverts to `windows` with the static test relaxed (see Open Questions).

### D3. Profile isolation: one `data_directory` per workspace

`D/browser-profiles/<workspace id>` under the app data directory. Sessions of one workspace share cookies, so a login survives across sessions of that project. Nergal's own webview never shares storage with any page. The workspace id is validated to `[A-Za-z0-9_-]+` before it joins a path.

- Alternative: one profile per session. Rejected: the user logs in again in every session, and phase 2 agents would never meet a logged-in state the user prepared.
- Alternative: one global profile. Rejected: pages of unrelated projects share cookies and storage.
- Alternative: an ephemeral profile per webview. Rejected: no login persistence at all.
- Trade-off stated: an agent in a workspace will later see the logins the user made in that workspace's browser. This is the point of FRI-691 and is gated by the phase 2 permission.

### D4. Linux layout module with a pure bounds core

All GTK access runs inside `run_on_main_thread`. On the first child of a window the module wraps the host webview in a `gtk::Overlay`. Each child leaves the `default_vbox`, goes into a `gtk::Fixed` at the rectangle, and the Fixed becomes an overlay child. Margins instead of Fixed gave wrong widths in the spike. A pure function clamps the rectangle to the window and maps "under 2 pixels" to hide. Everything else (GTK) is behind `#[cfg(target_os = "linux")]` with a `#[cfg(not(target_os = "linux"))]` stub that returns `Unsupported`, as the cross-platform invariant requires.

- Alternative: wait for tauri 2.13 child bounds on Linux. Rejected for now: untested, and an upgrade is its own decision. The shim sits behind one module, so deleting it later is cheap.
- Alternative: patch wry. Rejected: forks a dependency for a 40-line workaround.
- Alternative: skip GTK and size children through `set_bounds`. Rejected: measured as a no-op in 2.11.1.
- Note: `set_overlay_pass_through` on the Fixed may swallow mouse input over the child. The spike used synthetic input only. If real clicks fail, the Fixed gets the child's exact allocation instead of the full window and pass-through goes off. The walk covers this.

### D5. React pushes bounds, Rust applies; hide rules live in React

`BrowserHost` already polls the slot rectangle every animation frame (`BrowserHost.tsx:60`). It keeps that loop, pushes the rectangle to the backend when it changes, and adds one rule set: hide when the panel is not shown, when the slot is under 2 pixels, when a non-active tab, or when an overlay intersects. A pure helper `computeChildState(input) -> {visible, rect}` carries the rules and is the unit-tested core. The overlay scan runs on a `MutationObserver` flag, not on every frame, and queries a fixed selector list (`[role="dialog"]`, `[role="menu"]`, `[role="listbox"]`, `[data-slot="popover-content"]`, `[data-slot="dialog-content"]`, `[data-nergal-overlay]`) for visible elements that intersect the slot and are not inside the host wrapper. Components that draw their own overlay without a role add `data-nergal-overlay`.

- Alternative: a list of "overlay open" atoms (palette, search, settings, and others). Rejected: it needs an edit for each new overlay and misses portal menus; the DOM scan covers new ones for free.
- Alternative: shrink the child to the free part of the slot. Rejected: a partly covered page is cut at an arbitrary line and the layout inside the page reflows.
- Alternative: draw a screenshot of the page behind the overlay. Deferred: needs `webkit_web_view_get_snapshot` and a place to draw it; the plain hide is the MVP.
- Toasts are not scanned. They are short-lived and would flicker the page. A toast over the slot draws under the page. The walk accepts this.

### D6. Focus: explicit, reported, and the OS-global shortcuts follow child focus

The child takes focus when the user activates the tab or clicks it. Rust connects `focus-in-event` and `focus-out-event` on the child widget (Linux layout module) and emits `browser:child-focus`. The frontend registers the reserved OS-level shortcuts (`browser.rs:30`) while child focus and window focus are both true, which is the rule `BrowserHost` applies today for the iframe (`BrowserHost.tsx:145`). `Ctrl+L` joins the reserved set so the user can reach the URL bar from inside a page. The URL bar focus handler also moves GTK focus back to the host webview.

- Alternative: the existing `mouseleave` blur trick (`BrowserPanel.tsx:71`). Rejected: a native widget gives the host DOM no pointer events, so there is nothing to react to.
- Alternative: poll `hasFocus` from the host. Rejected: the host cannot see the child's focus.
- Alternative: a keyboard-grab on the host. Rejected: it breaks typing into the page.
- Trade-off: while the page has focus, `Ctrl+L`, `Ctrl+T`, `Ctrl+W` and the others act as in a real browser and are taken from other apps only while Nergal's window and child are both focused. The leader key does not reach the host while the child has focus. The panel documents `Escape` of the URL bar and `Ctrl+L` as the way out. No new binding in this change.

### D7. Navigation, history and reload run on the engine

`on_navigation` runs the allowed-scheme check (`validate_url`, `browser.rs:64`) for every navigation, so page-initiated navigation obeys the same list as the URL bar. `on_page_load` and the title signal feed `browser:page-event`. On Linux the module reads `can_go_back` and `can_go_forward` and runs `go_back`, `go_forward`, `reload` and `reload_bypass_cache` on the `webkit2gtk::WebView` through `Webview::with_webview`. The tab's `back` and `forward` stacks and `cacheBust` stay only for the iframe fallback. `on_new_window` denies the native window and emits an event that opens a new Nergal tab. `on_download` denies and emits an event for a toast.

- Alternative: keep the atom's `back` and `forward` arrays as the source of truth. Rejected: in-page navigation (links, redirects, `pushState`) would drift from them.
- Alternative: run `history.back()` through `eval`. Rejected: it cannot tell whether going back is possible, and it fails across origins in some WebKit versions.

### D8. Backend choice is per tab with a safe fallback

`browser_webview_supported` is `true` only on Linux. The frontend asks once. A per-tab flag `render: "webview" | "iframe"` lives in the browser store. A creation error sets the flag to `iframe` for that tab and shows one notice. The iframe component is extracted from `BrowserPanel.tsx` unchanged, so manual browsing on frozen targets does not regress.

- Alternative: remove the iframe. Rejected: Windows and macOS stay on it, and a failed creation needs a path.
- Alternative: feature flag in settings. Rejected for now: the fallback already covers failure, and a user-facing flag is one more switch to document.

### D9. `tauri` gains `unstable`

`Window::add_child` is behind `unstable` (`#[cfg(all(desktop, feature = "unstable"))]`). The feature changes nothing else the spike observed. The risk is API drift in a minor. The lockfile pins tauri and wry, and the change adds a test that creates a child through the mock runtime where possible plus the walk. Each tauri bump re-runs both.

- Alternative: use the raw `wry` child API without `unstable`. Rejected: Nergal would then bypass tauri's webview bookkeeping (events, labels, capabilities).

## Risks / Trade-offs

- [Linux child layout is hand-rolled] → one module, pure bounds core, a walk row at three window sizes, and a follow-up spike on tauri 2.13 to delete it.
- [Real mouse input blocked by overlay pass-through] → fallback layout in D4, walk row "click a link and type in a field with the real mouse".
- [Main window is a `WebviewWindow` built from config; the spike used a manual `Window` and host webview] → task 1 creates a child on the real main window before anything else is built, and stops the change if `add_child` fails there.
- [`webviews: ["main"]` scoping behaves differently from `windows`] → mock-runtime test plus the walk; revert path in Open Questions.
- [Overlay scan misses an overlay that has no role and no marker] → the walk lists the known overlays (palette, settings, confirm, popovers); new overlays add `data-nergal-overlay`.
- [Focus is lost after reparent or on creation] → `set_focus` after every layout change that touches the widget, covered by the walk.
- [A child page crashes its web process] → the process pair is separate from the host's, so the host stays up. The child connects `web-process-terminated` and reloads, like `lib.rs:841`.
- [WebKit `prefers-color-scheme` is not per webview] → the Sun and Moon toggle injects `color-scheme` on the document element for the child (best effort), documented as a degraded behavior.
- [Profile directories grow without bound] → out of scope; listed as a follow-up (a "clear browsing data" action).
- [Webview zoom or display scale changes the CSS pixel to GTK pixel ratio] → the app has no zoom feature that the panel reads today; implementation verifies this and multiplies by the scale factor if one exists.
- [`unstable` API drift] → D9.

## Migration Plan

- No data migration. Existing browser atoms are unchanged. The per-tab `render` flag is derived at runtime and not persisted.
- Profile directories are created on first use.
- Rollback: set the backend selector to `iframe` for all tabs (one line in the store), or revert the change. The iframe component is unchanged.

## Open Questions

- Does scoping the capability by `webviews: ["main"]` apply to the config-created main window at runtime? Task 1 and 3 answer it. If not, keep `windows: ["main"]`, add the `remote` absence test and the origin test, and state the dev-URL residual risk.
- Should a "clear browsing data" action ship in this change? Default: no (follow-up).
- Is `Ctrl+L` as an OS-global acceptable to the user while the page has focus? It matches browsers and is released on blur. Reversible.
