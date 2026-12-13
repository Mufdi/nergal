# Implementation Plan: browser-child-webview

> Grounded in current codebase (branch `mufdidev/fri-678-terminal-capabilities`), symbols verified 2026-12-12. Behaviour (not just symbol existence) verified for the load-bearing claims below. No code is written here. The Linux GTK findings come from the 2026-12-12 spike (WebKitGTK 2.50.4, tauri 2.11.1, wry 0.55.1, tao 0.35.2).

## Verified codebase facts (do not re-assume)

Backend
- `src-tauri/Cargo.toml:10` declares `tauri = { version = "2", features = [] }`. No `unstable`. `Cargo.lock` pins tauri 2.11.1.
- `src-tauri/Cargo.toml:121-124` is the Linux-only dependency table; it holds `webkit2gtk = "=2.0.2"`, "pinned to wry's version". `gtk` is not a direct dependency today; the lock has gtk 0.18.2 through tauri.
- `src-tauri/src/browser.rs:30-44` is `RESERVED_SHORTCUTS`, pairs of (chord, event id): `ctrl+t`, `ctrl+w`, `ctrl+shift+0`, `ctrl+tab`, `ctrl+shift+tab`, `f5`, `ctrl+r`. The comment at `:40-43` explains why `ctrl+shift+r` is not there.
- `src-tauri/src/browser.rs:64` is `validate_url(raw) -> Result<Url, String>`: allows `about:blank`, `http`, `https`. `:77` is the `browser_validate_url` command. `:101` `browser_register_shortcuts` registers every reserved chord with `unregister` first, and emits `browser:intercepted-shortcut` with the event id. `:129` `browser_unregister_shortcuts`.
- `src-tauri/src/browser.rs:353-483` is the in-file test module (`mod tests`), including `accepts_http_and_https` at `:356`.
- `src-tauri/src/lib.rs:800-806` registers the browser commands in `generate_handler!` under the comment `// Live preview browser`. `:1018-1023` spawns `browser::run_port_scanner`.
- `src-tauri/src/lib.rs:828-863`: setup gets the main window with `app.get_webview_window("main")`. So `main` is a config-created `WebviewWindow`, not a manually built `Window` plus webview. The spike built a manual `Window`; this is the first thing to verify (task 1.2).
- `src-tauri/src/lib.rs:841-856` connects `web-process-terminated` on the main webview through `window.with_webview(|pw| pw.inner() ...)` under `#[cfg(target_os = "linux")]` and `use webkit2gtk::WebViewExt`. This is the pattern for reaching the `webkit2gtk::WebView` of a tauri webview.
- `src-tauri/capabilities/default.json:4` has `"windows": ["main"]`. There is exactly one capability file. No `remote` key, no `webviews` key. It lists `global-shortcut:*`, `core:window:*`, `core:event:*` and others (`:6-39`).
- `src-tauri/src/csp_tests.rs` exists: CSP tests for the main webview (not changed here).
- Tests live in sibling files named `*_tests.rs`, declared with `#[cfg(test)] mod x_tests;` in the owning file; `browser.rs` keeps inline tests.

Frontend
- `src/components/browser/BrowserHost.tsx:60-104` is the per-frame bbox poll (`requestAnimationFrame` loop, `DOCK_SLOT_ATTR` and `FLOATING_SLOT_ATTR` selectors, `:14-15`). `:106` `visible = shouldShow && bbox != null`. `:140-179` registers and unregisters the OS-level shortcuts from `focusin`, `focusout` and window focus, using `iframeFocused()` (`:145`). `:182-226` maps `browser:intercepted-shortcut` payloads to atom actions. `:228-248` portals a `position:fixed`, `zIndex: 40` wrapper to `document.body`.
- `src/components/browser/BrowserPanel.tsx:51-58` is the `<iframe>` with `sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"`, `referrerPolicy="no-referrer"` and `style={{ colorScheme }}`. `:71` is the `onMouseLeave` blur trick. `:32-98` renders only the ACTIVE session's tabs (`browserSessionForActiveAtom`), so today the iframes of other sessions are unmounted and their state is lost.
- `src/components/browser/BrowserToolbar.tsx:1-60` uses `browserGoBackAction`, `browserGoForwardAction`, `browserReloadAction`, `browserNavigateAction`, `browserNewTabAction`, `browserSetColorSchemeAction`. `src/components/browser/BrowserFloating.tsx:112` wraps the browser in `FloatingPanel`.
- `src/stores/browser.ts:7-17` `BrowserTab` has `id`, `url`, `back`, `forward`, `reloadKey`, `cacheBust`, `label`. `:58` `browserSessionsAtom = sessionScopedMapAtom<BrowserSessionState>()`. `:122` `browserNewTabAction` (validates through `browser_validate_url`), `:157` close, `:192` navigate (pushes `back`), `:225` back, `:246` forward, `:267` reload, `:285` hard reload (bumps `cacheBust`), `:312` toggle mode.
- `src/stores/sessionScope.ts:20-23` exports `onSessionPruned(hook)`; the registry prunes at permanent session close only, not at soft close (undo window). `sessionScopedMapAtom` is mandatory for session-keyed maps (`:5-7`).
- `src/stores/shortcuts.ts:653` is `browser-focus-url` (`ctrl+l`, `scope: "app"`), dispatching the DOM event `nergal:browser-focus-url`. `:799` is the `leader 0` zen handler for the browser. Leader letters in use: `0 a b c d e f g h i l m n o p q r s t u v w x`, `shift+b`, `shift+f`, `shift+w`, arrows. `docs/shortcuts.md` lists the never-bind classes.
- `src/components/layout/Workspace.tsx:444-445` mounts `<BrowserFloating />` and `<BrowserHost />`. `src/components/layout/RightPanel.tsx:43` imports `DOCK_SLOT_ATTR`; `:520` renders the dock slot.
- `src/lib/confirm.ts:1-70` is the imperative confirm dialog (`confirm()`, `getActiveConfirm()`); the overlay scan reads the DOM, not this module.
- `package.json:17` `"test": "vitest run"`, node environment, no jsdom: only pure helpers are testable.

Spike facts to rely on (measured)
- `Window::add_child` on Linux ignores position and size; children share the window height inside `default_vbox` (`pack_start(expand, fill)`); `set_size` and `set_bounds` are no-ops there.
- Working shim: after `add_child`, on the main thread wrap the host widget in a `gtk::Overlay`, remove the child from the vbox, put it in a `gtk::Fixed` at `(x, y)` with `set_size_request(w, h)`, and add the Fixed with `add_overlay` and `set_overlay_pass_through`. Result: viewport exactly the requested size. Margins instead of Fixed gave wrong widths.
- `Window::default_vbox()` returns a non-`Send` `gtk::Box`; touch it only inside `run_on_main_thread`.
- Creating a child steals focus from the host. Reparenting drops focus from both. `Webview::set_focus()` restores it.
- `eval` into a hidden (`hide()`) child works.
- A distinct `data_directory` gives a separate `WebKitNetworkProcess` and `WebKitWebProcess`.
- `__TAURI_INTERNALS__` exists in remote child pages, but `invoke` from `https://example.com` and `http://127.0.0.1` was denied; from the app origin it was allowed.

## Execution order

1. Task 1 gate: a throwaway check that `add_child` works on the real config-created main window (not committed).
2. `Cargo.toml`: `unstable` feature, Linux-only `gtk` dependency.
3. Pure Rust core with Red tests first: `bounds.rs`, `profile.rs`, `policy.rs`, `registry.rs`.
4. Capability narrowing and the capability tests.
5. Commands and events (`commands.rs`), Linux layout (`layout_linux.rs`) and the stub (`layout_stub.rs`), `lib.rs` registration.
6. `browser.rs` reserved shortcuts (`ctrl+l`) and child focus signals.
7. Frontend pure helpers with Red tests: `computeChildState`, `overlayBlock`, `renderBackend`.
8. Store changes, `WebviewSlot` component, `BrowserIframeView` extraction, `BrowserPanel`, `BrowserHost`, `BrowserToolbar`.
9. Spec sync, docs (`docs/architecture.md`, `docs/patterns.md`), full verification, walk.

## Plan

### Phase A. Cargo and capability

- `src-tauri/Cargo.toml:10`: `tauri = { version = "2", features = ["unstable"] }`. Add `gtk = "0.18"` under `[target.'cfg(target_os = "linux")'.dependencies]` (`:121`). Keep the lock on tauri 2.11.1; run `cargo update -p gtk --precise 0.18.2` only if cargo wants to move it.
- `src-tauri/capabilities/default.json:4`: replace `"windows": ["main"]` with `"webviews": ["main"]`. No permission is added or removed.
- Red tests (new `src-tauri/src/capabilities_tests.rs`): parse every file under `capabilities/` with `include_str!`; assert no `remote` key, no `windows` key, `webviews == ["main"]`, and the permission set equals a literal list copied from the pre-change file. A second test uses `tauri::test::mock_builder` with the real `generate_context!()` if it builds on this tree, creates a webview labeled `browser-bt-1`, and calls `get_ipc_response` with `InvokeRequest { url: "https://example.com", cmd: "browser_validate_url", ... }`; expect an error. If mock context cannot carry the ACL, drop this test and keep the walk row (design Open Questions).

### Phase B. Pure core (`src-tauri/src/browser_webview/`)

New module `browser_webview` (`mod.rs`, `bounds.rs`, `profile.rs`, `policy.rs`, `registry.rs`, `commands.rs`, `layout_linux.rs`, `layout_stub.rs`), declared in `lib.rs` next to `mod browser;` (`lib.rs:3`).
- `bounds.rs`: `Rect { x, y, w, h: i32 }`; `normalize(rect, window_w, window_h) -> Bounds::{Show(Rect) | Hide}`. Clamp to the window; width or height under 2 after clamping is `Hide`; negative origin clamps to 0 and shrinks the size by the overflow.
- `profile.rs`: `profile_dir(app_data: &Path, workspace_id: &str) -> Result<PathBuf, ProfileError>`; accept only `[A-Za-z0-9_-]{1,64}`; result is `app_data/browser-profiles/<id>`.
- `policy.rs`: `allow_navigation(url: &Url) -> bool` reusing `browser::validate_url` semantics (`http`, `https`, `about:blank`); `label_for_tab(tab_id) -> Result<String, _>` produces `browser-<tab id>` for ids in `[A-Za-z0-9_-]` and rejects others; `is_browser_label(label) -> bool`.
- `registry.rs`: `BrowserWebviewRegistry` (managed Tauri state): `HashMap<tab_id, Entry { label, session_id, workspace_id, last_url, desired: Desired { rect, visible } }>` behind a `Mutex`; methods `insert`, `remove`, `remove_session(session_id) -> Vec<label>`, `get`, `set_desired`. Pure; no Tauri types.
- Red tests: the scenarios in the spec for clamp, collapsed slot, path traversal, profile path, label rules, session removal.

### Phase C. Commands, events, layout

Commands (all `async`, registered in `lib.rs` after `browser::kill_port`, `:806`):
- `browser_webview_supported() -> bool` (`cfg(target_os = "linux")` true, else false).
- `browser_webview_open { session_id, tab_id, workspace_id, url, rect }`: validate (label, workspace id, `validate_url`), `profile_dir`, build `WebviewBuilder::new(label, WebviewUrl::External(url))` with `.data_directory(dir)`, `.on_navigation(policy)`, `.on_page_load(...)`, `.on_new_window(...)` (deny, emit `browser:new-window {tab_id, url}`), `.on_download(...)` (deny, emit `browser:download-blocked`), then `window.add_child(builder, position, size)` on the main window (`app.get_window("main")`). After creation run the layout step on the main thread and `set_focus`. Registers the entry.
- `browser_webview_set_bounds { tab_id, rect }`, `browser_webview_set_visible { tab_id, visible }`, `browser_webview_navigate { tab_id, url }` (validated), `browser_webview_history { tab_id, action: back | forward | reload | hard_reload }`, `browser_webview_focus { tab_id }`, `browser_webview_focus_host` (moves focus back to the main webview), `browser_webview_close { tab_id }`, `browser_webview_close_session { session_id }`.
- Events: `browser:page-event {tab_id, url, title, loading, can_back, can_forward}` from `on_page_load` plus the title-changed signal; `browser:child-focus {tab_id, focused}`; `browser:new-window`; `browser:download-blocked`.
- `layout_linux.rs` (`#[cfg(target_os = "linux")]`): `apply(window, label, Bounds)` inside `app.run_on_main_thread` returning through a `tokio::sync::oneshot`; `ensure_overlay(window)` wraps the host once (tracked by a per-window marker in the module); reads `can_go_back`, `can_go_forward`, `go_back`, `go_forward`, `reload`, `reload_bypass_cache` through `webview.with_webview(|pw| pw.inner())` (pattern at `lib.rs:849-851`); connects `focus-in-event`, `focus-out-event` and `web-process-terminated` (reload) on the child widget. `layout_stub.rs` (`#[cfg(not(target_os = "linux"))]`) returns `Err("unsupported")` for every call so the commands compile everywhere (cross-platform invariant, `CLAUDE.md`).
- Never `unwrap`/`expect` outside tests; propagate with `anyhow` and map to `String` at the command edge like `browser.rs:77`.
- Session close: the frontend calls `browser_webview_close_session` from an `onSessionPruned` hook; the app exit path closes all (windows drop children).

### Phase D. Reserved shortcuts

- `browser.rs:30-44`: add `("ctrl+l", "browser:focus-url")`. In `BrowserHost.tsx:182-226` handle `browser:focus-url` by dispatching `nergal:browser-focus-url` (the DOM event `shortcuts.ts:653` already uses) and calling `browser_webview_focus_host`. Update the `RESERVED_SHORTCUTS` doc comment at `:26-29`.
- `docs/shortcuts.md` and `docs/patterns.md` §1: note that `ctrl+l` is also an OS-level reserved chord while a page holds focus (feedback rule: keybinding changes update both docs in the same change). No new keybinding in the registry.

### Phase E. Frontend

- `src/lib/browser/childState.ts` (pure): `computeChildState({ panelShown, isActiveTab, isActiveSession, slot, overlayRects, appWindow }) -> { visible, rect }`. Tests in `childState.test.ts`.
- `src/lib/browser/overlayBlock.ts` (pure): `OVERLAY_SELECTORS`, `rectsIntersect(a, b)`, `blockingOverlays(rects, slot)`. Tests in `overlayBlock.test.ts`. The DOM query that feeds it lives in `BrowserHost` and is not unit tested.
- `src/lib/browser/renderBackend.ts` (pure): `chooseRender({ supported, createFailed }) -> "webview" | "iframe"`. Tests.
- `src/stores/browser.ts`: add `render: "webview" | "iframe"` to `BrowserTab` (runtime only), `canBack`, `canForward`, `title`; add actions `browserPageEventAction`, `browserMarkIframeFallbackAction`; keep `back` and `forward` stacks for the iframe path only. `browserGoBackAction`, `browserReloadAction` and friends branch on `render`.
- `src/components/browser/BrowserIframeView.tsx`: the iframe markup moved out of `BrowserPanel.tsx:51-88` unchanged (including the `onMouseLeave` trick).
- `src/components/browser/WebviewSlot.tsx`: a transparent `absolute inset-0` div marked `data-browser-webview-slot`. Registers the tab with the host.
- `BrowserPanel.tsx`: per tab, `blank` -> `BlankHomepage`, `render === "iframe"` -> `BrowserIframeView`, else `WebviewSlot`. The panel still renders only the active session's tabs; the webviews of other sessions live in the backend registry, hidden by `BrowserHost`.
- `BrowserHost.tsx`: keep the poll (`:60-104`). Add the overlay scan (a `MutationObserver` flag), compute child state for every known tab with `computeChildState`, push `set_bounds` and `set_visible` only on change (compare to the last sent value), create webviews lazily on first visible non-blank tab (`browser_webview_open`), subscribe to `browser:page-event`, `browser:child-focus`, `browser:new-window`, `browser:download-blocked`. Replace `iframeFocused()` (`:145`) by the child-focus state.
- `BrowserToolbar.tsx`: back and forward enabled from `canBack` and `canForward` when `render === "webview"`; hard reload calls `browser_webview_history { action: "hard_reload" }`; the color scheme toggle also asks the child to set `color-scheme` on `documentElement` (best effort).
- Notice on fallback uses the existing toast store (`src/stores/toast.ts`); copy in English.

## Per-phase risk

- Phase A [`webviews` scoping breaks the main window's own commands] -> the capability test plus the first walk row; revert to `windows` and keep the origin test.
- Phase B [pure helpers drift from the GTK behaviour] -> keep `normalize` the only place that decides hide; the Linux module applies what it returns.
- Phase C [`add_child` fails on the config-created main window] -> task 1.2 gate; if it fails, build the child on a `Window` obtained through `WebviewWindow::as_ref().window()` and re-check; otherwise stop and report.
- Phase C [GTK call off the main thread] -> every GTK touch is inside `run_on_main_thread`; a debug assertion on `gtk::is_initialized_main_thread()` in the layout module.
- Phase C [overlay pass-through swallows real mouse input] -> fallback layout in design D4; walk row.
- Phase C [focus lost after reparent] -> `set_focus` after each `apply` that changed the widget tree.
- Phase C [commands deadlock if run on the main thread] -> all commands are `async`; creation happens through tauri's own dispatch.
- Phase D [`ctrl+l` taken from other apps] -> registered only while the child holds focus and the window is focused; released on blur (same gate as today).
- Phase E [rAF push floods IPC] -> push only on change and coalesce to one invoke per animation frame.
- Phase E [overlay scan misses an overlay] -> `data-nergal-overlay` marker and a list in `docs/patterns.md`.
- Overlap with `agent-control-foundation` (FRI-687): both add entries to the `generate_handler!` list (`lib.rs:518`, `:806`) and managed state next to `worktree_gate`. Resolve by appending, not reordering; rebase the second change over the first.
