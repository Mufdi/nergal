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
- `src-tauri/build.rs` calls only `tauri_build::build()`: the app has no ACL manifest, so app commands from a local origin skip the ACL (`tauri-2.11.1/src/webview/mod.rs:1823`); `is_local_url` counts `devUrl` and the `tauri` protocol as local (`:1698-1715`); `devUrl` is `http://localhost:1420` (`tauri.conf.json:8`).
- `tauri-2.11.1/src/ipc/authority.rs:459-460` matches capability `webviews` against the webview label and `windows` against the window label.
- `get_webview_window` returns `None` unless every webview of the window has the window's label (`tauri-2.11.1/src/lib.rs:576-585`, `src/window/mod.rs:1160-1162`). Current call sites with `"main"`: `src-tauri/src/commands/config_misc.rs:67`, `src-tauri/src/notify.rs:106`, `src-tauri/src/lib.rs:484` and `:828`.
- `src/main.tsx:21` wraps the app in `StrictMode` (effects run twice in dev). `src/components/layout/Workspace.tsx:434` mounts `<Toaster position="bottom-right" />`. `src/components/browser/BrowserToolbar.tsx:145` is the roleless ports menu. `src/hooks/useKeyboardShortcuts.ts:407` is the window `keydown` capture handler; `src/stores/leader.ts:20` is `leaderPendingAtom`.
- `wry-0.55.1`: `add_child` packs into the vbox (`webkitgtk/mod.rs:596-600`); `decide-policy` passes only the URI (`:548-575`); download handlers connect on the shared `WebContext` (`web_context.rs:307-317`); tauri shares one `WebContext` per `data_directory` (`tauri-runtime-wry-2.11.1/src/lib.rs:4792-4810`); `on_page_load` fires only Started and Finished (`webkitgtk/mod.rs:470-483`).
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
- `src/components/layout/Workspace.tsx:444-445` mounts `<BrowserFloating />` and `<BrowserHost />`. `src/components/layout/RightPanel.tsx:43` imports `DOCK_SLOT_ATTR`; `:543` renders the dock slot.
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
3. Pure Rust core with Red tests first: `bounds.rs`, `profile.rs`, `policy.rs`, `registry.rs`, `key_filter.rs`.
4. Capability narrowing and the capability tests.
5. Commands and events (`commands.rs`), Linux layout (`layout_linux.rs`) and the stub (`layout_stub.rs`), `lib.rs` registration.
6. Key interception: frontend chord push, `browser:child-key` replay, no global grabs for children; migrate the `get_webview_window("main")` call sites.
7. Frontend pure helpers with Red tests: `computeChildState`, `overlayBlock`, `renderBackend`.
8. Store changes, `WebviewSlot` component, `BrowserIframeView` extraction, `BrowserPanel`, `BrowserHost`, `BrowserToolbar`.
9. Spec sync, docs (`docs/architecture.md`, `docs/patterns.md`), full verification, walk.

## Plan

### Phase A. Cargo and capability

- `src-tauri/Cargo.toml:10`: `tauri = { version = "2", features = ["unstable"] }`. Add `gtk = "0.18"` under `[target.'cfg(target_os = "linux")'.dependencies]` (`:121`). Keep the lock on tauri 2.11.1; run `cargo update -p gtk --precise 0.18.2` only if cargo wants to move it.
- `src-tauri/build.rs` calls only `tauri_build::build()`: the app has no ACL manifest, so app commands from a local origin skip the ACL (`tauri-2.11.1/src/webview/mod.rs:1823`); `is_local_url` counts `devUrl` and the `tauri` protocol as local (`:1698-1715`); `devUrl` is `http://localhost:1420` (`tauri.conf.json:8`).
- `tauri-2.11.1/src/ipc/authority.rs:459-460` matches capability `webviews` against the webview label and `windows` against the window label.
- `get_webview_window` returns `None` unless every webview of the window has the window's label (`tauri-2.11.1/src/lib.rs:576-585`, `src/window/mod.rs:1160-1162`). Current call sites with `"main"`: `src-tauri/src/commands/config_misc.rs:67`, `src-tauri/src/notify.rs:106`, `src-tauri/src/lib.rs:484` and `:828`.
- `src/main.tsx:21` wraps the app in `StrictMode` (effects run twice in dev). `src/components/layout/Workspace.tsx:434` mounts `<Toaster position="bottom-right" />`. `src/components/browser/BrowserToolbar.tsx:145` is the roleless ports menu. `src/hooks/useKeyboardShortcuts.ts:407` is the window `keydown` capture handler; `src/stores/leader.ts:20` is `leaderPendingAtom`.
- `wry-0.55.1`: `add_child` packs into the vbox (`webkitgtk/mod.rs:596-600`); `decide-policy` passes only the URI (`:548-575`); download handlers connect on the shared `WebContext` (`web_context.rs:307-317`); tauri shares one `WebContext` per `data_directory` (`tauri-runtime-wry-2.11.1/src/lib.rs:4792-4810`); `on_page_load` fires only Started and Finished (`webkitgtk/mod.rs:470-483`).
- `src-tauri/capabilities/default.json:4`: replace `"windows": ["main"]` with `"webviews": ["main"]`. No permission is added or removed.
- Red tests (new `src-tauri/src/capabilities_tests.rs`, declared from `lib.rs`): enumerate `capabilities/` with `std::fs::read_dir` under `env!("CARGO_MANIFEST_DIR")` (`include_str!` cannot list a directory); assert no `remote` key, no `windows` key, `webviews == ["main"]`, and the permission list equals a literal copied from the pre-change file. A second test uses `tauri::test::mock_builder` with the real `generate_context!()`: a plugin command from a webview labeled `browser-bt-1` with an app-origin request URL must be denied while the same call from `main` is allowed (it fails with `windows: ["main"]`, so it is a real Red); a third records that an app command with an app-origin URL is allowed (the hole closed by `is_app_origin`). If the mock runtime cannot carry the ACL, the second test becomes walk row W5 and the reason is recorded in `design.md`.

### Phase B. Pure core (`src-tauri/src/browser_webview/`)

New module `browser_webview` (`mod.rs`, `bounds.rs`, `profile.rs`, `policy.rs`, `registry.rs`, `key_filter.rs`, `commands.rs`, `layout_linux.rs`, `layout_stub.rs`), declared in `lib.rs` next to `mod browser;` (`lib.rs:3`). Test files are declared from `mod.rs` (`#[cfg(test)] mod bounds_tests;` and so on), because a `mod x_tests;` declared inside `bounds.rs` would resolve to `bounds/x_tests.rs`.
- `bounds.rs`: `Rect { x, y, w, h: i32 }`; `normalize(rect, window_w, window_h) -> Bounds::{Show(Rect) | Hide}`. Clamp to the window; width or height under 2 after clamping is `Hide`; negative origin clamps to 0 and shrinks the size by the overflow.
- `profile.rs`: `profile_dir(app_data: &Path, workspace_id: &str) -> Result<PathBuf, ProfileError>`; accept only `[A-Za-z0-9_-]{1,64}`; result is `app_data/browser-profiles/<id>`. The id comes from the database (`workspace_for_session(session_id)`), never from the frontend.
- `policy.rs`: `allow_navigation(url: &Url, dev_url: Option<&Url>) -> bool`: allow `http`, `https`, `about:blank`, `about:srcdoc`, `blob:`, `data:`; deny every other scheme and `is_app_origin`. `is_app_origin(url, dev_url)`: true for the `devUrl` origin (scheme, host, port) and for the `tauri` protocol (`tauri://localhost`, `http(s)://tauri.localhost`). `label_for_tab(tab_id)` produces `browser-<tab id>` for `[A-Za-z0-9_-]` ids and rejects others.
- `registry.rs`: `BrowserWebviewRegistry` (managed state): `HashMap<tab_id, Entry { label, session_id, workspace_id, state: Pending | Live, last_url, desired: Desired { rect, visible, restore_focus }, last_seq: u64 }>` behind a `Mutex`; methods `insert_pending` (idempotent: returns `AlreadyExists`), `apply_if_newer(tab, seq, change) -> bool`, `remove`, `remove_session(session_id) -> Vec<label>`, `drain_all`, `desired(tab)`. Pure; no Tauri types.
- `key_filter.rs`: `Chord { ctrl, shift, alt, meta, code: &'static str }`; `code_from_evdev(hardware_keycode) -> Option<&'static str>` (X11 keycode minus 8); `ChordSet { chords, deny }`; `decide(set, capture_next, chord) -> Intercept | Pass`.
- Red tests: the scenarios in the spec for clamp, collapsed slot, path traversal, workspace from session, profile path, label rules, session removal, stale sequence numbers, open twice, hide during open, crash reload budget (3 per 60 s with an injected clock), `is_app_origin`, subframe schemes, key decisions.

### Phase C. Commands, events, layout

Commands (all `async`, registered in `lib.rs` after `browser::kill_port`, `:806`):
- `browser_webview_supported() -> bool` (Linux true, else false).
- `browser_webview_open { session_id, tab_id, url, rect, seq }`: validate label, `validate_url`, resolve the workspace through the database, `profile_dir`; `insert_pending` first (a repeat returns success); run `add_child` plus the move into a `gtk::Fixed` inside one `run_on_main_thread` closure (inline when already on the main thread, `tauri-runtime-wry-2.11.1/src/lib.rs:239-248`), from `spawn_blocking` so no tokio worker blocks on the channel. The builder uses `.focused(false)`, `.data_directory(dir)`, `.on_navigation(policy)`, `.on_page_load(...)`, `.on_new_window(...)`, and registers one download handler per profile directory. The closure ends by applying the registry's latest desired state (show, hide, focus restore), not the arguments of this call.
- `browser_webview_set_bounds { tab_id, rect, seq }`, `browser_webview_set_visible { tab_id, visible, seq }`, `browser_webview_navigate { tab_id, url, seq }` (validated), `browser_webview_history { tab_id, action: back | forward | reload | hard_reload }`, `browser_webview_focus { tab_id }`, `browser_webview_focus_host` (uses `get_webview("main")`), `browser_webview_set_key_intercepts { chords, deny }`, `browser_webview_capture_next { on }`, `browser_webview_close { tab_id }`, `browser_webview_close_session { session_id }`, `browser_webview_close_all`, `browser_webview_app_port() -> Option<u16>` (the `devUrl` port, so the ports list can hide it).
- Events, all with `emit_to("main", ...)`: `browser:page-event {tab_id, url, title, loading, can_back, can_forward}` from `on_page_load`, `notify::uri` and the back-forward list `changed` signal; `browser:child-key`; `browser:new-window`; `browser:download-blocked`.
- `layout_linux.rs` (`#[cfg(target_os = "linux")]`): `wrap_host_once(window)` called from `setup` (before any child) wraps the host webview in a `gtk::Overlay`; `place_child(...)` and `apply(...)` run on the main thread; closing a tab removes its `GtkFixed`; hiding a child hides its Fixed too; `key-press-event` connects `key_filter::decide` and, on intercept, emits `browser:child-key` and returns stop; `focus-in-event` and `focus-out-event` track focus (used to restore it after a hide); `web-process-terminated` reloads within the 3 per 60 s budget; reads `can_go_back`, `can_go_forward` and runs `go_back`, `go_forward`, `reload`, `reload_bypass_cache` through `webview.with_webview(|pw| pw.inner())` (pattern at `lib.rs:849-851`). `layout_stub.rs` (`#[cfg(not(target_os = "linux"))]`) returns `unsupported` for every call so the commands compile everywhere.
- Never `unwrap`/`expect` outside tests; propagate with `anyhow` and map to `String` at the command edge like `browser.rs:77`.
- Main window lookups: replace `get_webview_window("main")` with `get_window("main")` or `get_webview("main")` at `commands/config_misc.rs:67`, `notify.rs:106`, `lib.rs:484` and `lib.rs:828`; add the source scan test.
- Session close: the frontend calls `browser_webview_close_session` from an `onSessionPruned` hook; `browser_webview_close_all` runs at frontend start and on `BrowserHost` unmount.

### Phase D. Keys

- No change to `RESERVED_SHORTCUTS` for children (`browser.rs:30-44` stays as is for the iframe fallback). The frontend pushes the chord set from the shortcut registry and keymap (`src/stores/shortcuts.ts`, `src/lib/keymap.ts`) with `browser_webview_set_key_intercepts` whenever they change, minus the editing deny list, and toggles `browser_webview_capture_next` from `leaderPendingAtom` (`src/stores/leader.ts:20`).
- `BrowserHost` subscribes to `browser:child-key` and dispatches a synthetic `KeyboardEvent("keydown", {code, key, ctrlKey, shiftKey, altKey, metaKey, bubbles: true})` on `window`, which `src/hooks/useKeyboardShortcuts.ts:407` handles. `ctrl+l` triggers `nergal:browser-focus-url` and `browser_webview_focus_host`.
- `docs/shortcuts.md` and `docs/patterns.md` §1 note the child interception; no new binding in the registry.

### Phase E. Frontend

- `src/lib/browser/childState.ts` (pure): `computeChildState({ panelShown, isActiveTab, isActiveSession, slot, overlayRects, appWindow }) -> { visible, rect }`. Tests in `childState.test.ts`.
- `src/lib/browser/overlayBlock.ts` (pure): `OVERLAY_SELECTORS`, `rectsIntersect(a, b)`, `blockingOverlays(rects, slot)`. Tests in `overlayBlock.test.ts`. The DOM query that feeds it lives in `BrowserHost` and is not unit tested.
- `src/lib/browser/renderBackend.ts` (pure): `chooseRender({ supported, createFailed }) -> "webview" | "iframe"`. Tests.
- `src/stores/browser.ts`: add `render: "webview" | "iframe"` to `BrowserTab` (runtime only), `canBack`, `canForward`, `title`; add actions `browserPageEventAction`, `browserMarkIframeFallbackAction`; keep `back` and `forward` stacks for the iframe path only. `browserGoBackAction`, `browserReloadAction` and friends branch on `render`.
- `src/components/browser/BrowserIframeView.tsx`: the iframe markup moved out of `BrowserPanel.tsx:51-88` unchanged (including the `onMouseLeave` trick).
- `src/components/browser/WebviewSlot.tsx`: a transparent `absolute inset-0` div marked `data-browser-webview-slot`. Registers the tab with the host.
- `BrowserPanel.tsx`: per tab, `blank` -> `BlankHomepage`, `render === "iframe"` -> `BrowserIframeView`, else `WebviewSlot`. The panel still renders only the active session's tabs; the webviews of other sessions live in the backend registry, hidden by `BrowserHost`.
- `BrowserHost.tsx`: keep the poll (`:60-104`) but read the rectangle of the active `WebviewSlot` element (`data-browser-webview-slot`), not the dock or floating container. Add the overlay scan (a `MutationObserver` flag; only the slot subtree is excluded), compute child state for every known tab with `computeChildState`, push `set_bounds` and `set_visible` with a per-tab sequence number only on change, create webviews lazily on first visible non-blank tab (`browser_webview_open`, idempotent), call `browser_webview_close_all` at mount and hide all on unmount, subscribe to `browser:page-event`, `browser:child-key`, `browser:new-window`, `browser:download-blocked`. Keep the OS-level shortcut effect (`:140-179`) for iframe-rendered tabs only.
- `BrowserToolbar.tsx`: back and forward enabled from `canBack` and `canForward` when `render === "webview"`; hard reload calls `browser_webview_history { action: "hard_reload" }`; the Sun and Moon toggle is hidden when the active tab has `render === "webview"`; an inline notice row shows the fallback and download messages (no toast). The ports menu (`:145`) gets `data-nergal-overlay`, and `BlankHomepage` and the ports menu drop the port of `devUrl` (the backend exposes it through `browser_webview_app_port`).

## Per-phase risk

- Phase A [`webviews` scoping breaks the main window's own commands] -> the capability test plus the first walk row; revert to `windows` and keep the origin test.
- Phase B [pure helpers drift from the GTK behaviour] -> keep `normalize` the only place that decides hide; the Linux module applies what it returns.
- Phase C [`add_child` fails on the config-created main window] -> task 1.2 gate; if it fails, build the child on a `Window` obtained through `WebviewWindow::as_ref().window()` and re-check; otherwise stop and report.
- Phase C [GTK call off the main thread] -> every GTK touch is inside `run_on_main_thread`; a debug assertion on `gtk::is_initialized_main_thread()` in the layout module.
- Phase C [overlay pass-through swallows real mouse input] -> fallback layout in design D4; walk row.
- Phase C [focus stolen or lost] -> children are built `.focused(false)`; `set_focus` only on tab activation or to restore focus the child held before a hide.
- Phase C [races between open, bounds and visibility; StrictMode double open] -> pending registry entry, sequence numbers, latest desired state applied on the main thread, idempotent open.
- Phase C [host flicker and a terminal resize between create and place] -> host wrapped in `setup`, create and place in one main-thread closure.
- Phase C [`get_webview_window("main")` returns `None` after the first child] -> migrate four call sites and add the source scan test.
- Phase C [orphan children after a main-webview reload] -> `browser_webview_close_all` at frontend start and on `BrowserHost` unmount.
- Phase C [shared download handler fires N times] -> one handler per profile directory.
- Phase C [commands deadlock if run on the main thread] -> all commands are `async`; creation happens through tauri's own dispatch.
- Phase D [keycode to `code` table misses a key] -> an unmapped key is never intercepted; unit test per mapped key class; walk row for leader and `Ctrl+K` inside a page.
- Phase D [replayed synthetic keydown differs from a real one] -> the handler reads only `code`, `key` and modifiers (`useKeyboardShortcuts.ts:407`); verified in the walk.
- Phase E [rAF push floods IPC] -> push only on change and coalesce to one invoke per animation frame.
- Phase E [overlay scan misses an overlay] -> `data-nergal-overlay` marker on the ports menu, `FloatingPanel` and which-key; list in `docs/patterns.md`.
- Phase E [wrong rectangle covers the toolbar] -> send the `WebviewSlot` rectangle, with a pure test that rejects the container rectangle shape.
- Phase E [loop between `tab.url` and navigation] -> only commands navigate; `page-event` writes state and nothing reacts to it.
- Overlap with `agent-control-foundation` (FRI-687): both add entries to the `generate_handler!` list (`lib.rs:518`, `:806`) and managed state next to `worktree_gate`. Resolve by appending, not reordering; rebase the second change over the first.
