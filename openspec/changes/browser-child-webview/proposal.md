Linear: FRI-691

## Why

The browser panel renders each tab in an `<iframe>`. Nergal cannot run code inside a page from another origin, and many sites refuse to load in a frame (GitHub login sends `x-frame-options: deny`). This blocks FRI-691, where an agent reads and operates the panel. A Tauri child webview removes both limits and gives each profile its own storage and its own web process.

Phase 1 of 2. The user-visible result is a panel that loads sites an iframe cannot, with the same manual browsing as today. Phase 2 (`browser-agent-tools`) builds the agent tools on top of it and depends on this change.

Ceremony: **deep**. The change crosses the Tauri runtime features, a Linux GTK layout seam, the capability model, the focus and shortcut layers, and the React panel.

## What Changes

- Each non-blank tab renders in a Tauri child webview instead of an `<iframe>`. The React panel keeps the toolbar, the tab strip and the blank homepage. The page area becomes a transparent slot whose rectangle React pushes to Rust.
- Each child webview gets its own label (`browser-<tab id>`), no capability, and an isolated profile directory (`data_directory`) per workspace under `dirs::data_dir()/nergal/browser-profiles`. That root sits inside a protected root of the agent file tools (`ctl/confine.rs`), so an agent cannot read page cookies through them. The profile holds cookies, storage and cache apart from Nergal's own webview.
- A Linux layout module (`GtkOverlay` + `GtkFixed`, all GTK access on the main thread) positions each child at the pushed rectangle, because tauri 2.11.1 ignores child bounds on Linux. A pure bounds helper and a stub for other targets keep the cross-platform invariant.
- The panel pushes bounds on every slot, window and mode change (dock and floating). Rust hides the child while a React overlay (modal, palette, menu, which-key) intersects the slot, and shows it again after.
- Shortcuts work while the page has focus through a GTK key-press filter on the child (no OS-level global grabs for children): React pushes a narrow chord set with a kind per chord, Rust swallows matching keys and, for overlay and move chords only, moves GTK focus to the main webview; React replays them on `document.body` (the eight browser chords map to browser actions instead and keep page focus). Children are created unfocused. A small Rust focus state machine decides when focus returns to a page. Chords outside the set (`Ctrl+B`, `Ctrl+S`, `Ctrl+Enter`, editing chords) reach the page. `Alt+Left` and `Alt+Right` keep moving Nergal zone focus and never reach the page. `Ctrl+Shift+R` is the page hard reload while the page has focus, a declared shadow of `revise-or-resolve` in `docs/shortcuts.md`.
- Navigation, history, reload and hard reload run on the child webview through commands. `on_navigation` enforces the allowed-scheme list for the main frame and subframes, and refuses the app origin so a child cannot reach Nergal's own commands. `on_page_load`, `notify::uri` and back-forward list signals keep the URL bar, `pushState` navigation and tab labels in step. `target=_blank` opens a new Nergal tab. Downloads are refused once per profile.
- Operations go through a registry that is the source of truth: the frontend sends the complete desired state with a per-tab sequence number, actions are never filtered, `open` is idempotent, a close or `close_all` that lands during creation leaves no orphan, at most 12 webviews stay live (the rest go dormant), the host webview is wrapped in a `GtkOverlay` once at startup, and every child is closed when the main webview reloads.
- The undecorated window loses edge resizing under `unstable`, so Nergal attaches its own edge-resize handler to the host.
- While a child is visible the toaster moves to the bottom-left so toasts stay visible; tab strip tooltips open upward.
- The workspace for the profile is derived from the session in the database. Lookups of the main window move from `get_webview_window("main")` to `get_window("main")`, because the first child makes the former return nothing.
- Phase 2 needs four hooks from this layer, so this change builds them: per-tab `commit_seq` and `url_seq` with a `load_state(tab)` reader, an `on_new_window` hook that runs before the `browser:new-window` event, an `on_close_all` hook with a public `registry.epoch()`, one shared `create_child` for open, `Dormant` recreation and later `ensure_live`, `agent_leases` and `agent_pin` in eviction, a pure `effective_visibility` with a `Parked` placement, and `window_active()`. Phase 1 ships them with tests and no agent behaviour.
- Every new `browser_webview_*` command gets a row in the Tauri command ledger (`ctl/coverage.rs`), so the coverage test keeps passing.
- The Sun and Moon color scheme toggle is hidden for tabs in a child webview, which follow the desktop scheme.
- The `<iframe>` path stays as the fallback on every target except Linux, and for any tab whose child creation fails. The panel shows a one-time notice when it falls back.
- `tauri` gains the `unstable` feature (required for `Window::add_child`) and the `test` feature in dev-dependencies. The capability file is narrowed so it applies to the main webview only. Tests prove a child inside the main window cannot invoke a plugin command and cannot navigate to the app origin (the `tauri` protocol is always refused, the `devUrl` origin only in dev builds).
- **BREAKING (behavior)**: the panel no longer draws React elements over the page. Modals, menus, tooltips and floating panels hide the page instead of covering it, and the color scheme toggle is gone for child-webview tabs. Browser tabs of other sessions keep their page state across session switches, which the iframe path did not.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `live-preview-browser`: content rendering moves from an iframe to a child webview with an isolated profile and an iframe fallback (renamed requirement, plus a new requirement for the child lifecycle and bounds); dual-mode, URL bar, panel expansion and the "no new Tauri capabilities" requirement are restated for the new rendering; new requirements cover overlay hiding, focus and shortcuts, and capability isolation.

## Impact

- Rust: `src-tauri/Cargo.toml` (`tauri` feature `unstable`; `gtk` dependency for Linux only), new module `src-tauri/src/browser_webview/` (commands, registry, bounds, profile paths, navigation policy, Linux layout shim, stub), `browser.rs` (unchanged for children), `commands/config_misc.rs`, `notify.rs` and `lib.rs` (invoke handler list, session-close cleanup, main-window lookups, host wrap at setup), `src-tauri/capabilities/default.json` (scope narrowed), `ctl/coverage.rs` (ledger rows).
- Frontend: `src/components/browser/` (`BrowserPanel.tsx`, `BrowserHost.tsx`, `BrowserToolbar.tsx`, new webview slot component), `src/stores/browser.ts` (backend selector, history state, new events), `src/stores/shortcuts.ts` (no new binding in this change), new pure helpers under `src/lib/browser/`.
- Specs: `live-preview-browser`. The requirement "Shortcut scopes" of `keyboard-shortcuts` also lists the iframe-only reserved chords; this change leaves it as is, because those chords stay valid for the iframe fallback.
- Dependencies: `gtk = "0.18"` (already in the lock through tauri, Linux only). No new crate otherwise.
- Risk: `unstable` opts into an API that can change in a minor release and changes how the main webview is built (it loses tauri's edge-resize handler, replaced here). The lockfile pins tauri, and each bump re-runs the child-webview tests and the walk.
- Follow-up outside this change: `browser-agent-tools` (phase 2), a static snapshot placeholder while the page is hidden, and a test of tauri 2.13 child bounds on Linux to delete the layout shim.
