Linear: FRI-691

## Why

The browser panel renders each tab in an `<iframe>`. Nergal cannot run code inside a page from another origin, and many sites refuse to load in a frame (GitHub login sends `x-frame-options: deny`). This blocks FRI-691, where an agent reads and operates the panel. A Tauri child webview removes both limits and gives each profile its own storage and its own web process.

Phase 1 of 2. The user-visible result is a panel that loads sites an iframe cannot, with the same manual browsing as today. Phase 2 (`browser-agent-tools`) builds the agent tools on top of it and depends on this change.

Ceremony: **deep**. The change crosses the Tauri runtime features, a Linux GTK layout seam, the capability model, the focus and shortcut layers, and the React panel.

## What Changes

- Each non-blank tab renders in a Tauri child webview instead of an `<iframe>`. The React panel keeps the toolbar, the tab strip and the blank homepage. The page area becomes a transparent slot whose rectangle React pushes to Rust.
- Each child webview gets its own label (`browser-<tab id>`), no capability, and an isolated profile directory (`data_directory`) per workspace under the app data directory. The profile holds cookies, storage and cache apart from Nergal's own webview.
- A Linux layout module (`GtkOverlay` + `GtkFixed`, all GTK access on the main thread) positions each child at the pushed rectangle, because tauri 2.11.1 ignores child bounds on Linux. A pure bounds helper and a stub for other targets keep the cross-platform invariant.
- The panel pushes bounds on every slot, window and mode change (dock and floating). Rust hides the child while a React overlay (modal, palette, menu, which-key) intersects the slot, and shows it again after.
- Focus and shortcuts are reworked for a native widget: the child takes focus explicitly, Rust reports child focus changes to React, and the OS-level reserved shortcuts register while the child holds focus. `Ctrl+L` joins the reserved set.
- Navigation, history, reload and hard reload run on the child webview. `on_navigation` enforces the allowed-scheme list. `on_page_load` and title events keep the URL bar and tab labels in step. `target=_blank` opens a new Nergal tab. Downloads are refused.
- The `<iframe>` path stays as the fallback on every target except Linux, and for any tab whose child creation fails. The panel shows a one-time notice when it falls back.
- `tauri` gains the `unstable` feature (required for `Window::add_child`). The capability file is narrowed so it applies to the main webview only. A test proves a remote origin cannot invoke any command.
- **BREAKING (behavior)**: the panel no longer draws React elements over the page. Modals and menus hide the page instead of covering it. Browser tabs of other sessions keep their page state across session switches, which the iframe path did not.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `live-preview-browser`: content rendering moves from an iframe to a child webview with an isolated profile and an iframe fallback (renamed requirement, plus a new requirement for the child lifecycle and bounds); dual-mode, URL bar, panel expansion and the "no new Tauri capabilities" requirement are restated for the new rendering; new requirements cover overlay hiding, focus and shortcuts, and capability isolation.

## Impact

- Rust: `src-tauri/Cargo.toml` (`tauri` feature `unstable`; `gtk` dependency for Linux only), new module `src-tauri/src/browser_webview/` (commands, registry, bounds, profile paths, navigation policy, Linux layout shim, stub), `browser.rs` (reserved shortcuts), `lib.rs` (invoke handler list, session-close cleanup), `src-tauri/capabilities/default.json` (scope narrowed).
- Frontend: `src/components/browser/` (`BrowserPanel.tsx`, `BrowserHost.tsx`, `BrowserToolbar.tsx`, new webview slot component), `src/stores/browser.ts` (backend selector, history state, new events), `src/stores/shortcuts.ts` (no new binding in this change), new pure helpers under `src/lib/browser/`.
- Specs: `live-preview-browser`.
- Dependencies: `gtk = "0.18"` (already in the lock through tauri, Linux only). No new crate otherwise.
- Risk: `unstable` opts into an API that can change in a minor release. The lockfile pins tauri, and each bump re-runs the child-webview tests and the walk.
- Follow-up outside this change: `browser-agent-tools` (phase 2), a static snapshot placeholder while the page is hidden, and a test of tauri 2.13 child bounds on Linux to delete the layout shim.
