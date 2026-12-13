Read implementation.md first: it holds the verified facts, the file plan and the execution order.

## 1. Gate and dependencies

- [ ] 1.1 Add the `unstable` feature to `tauri` and the Linux-only `gtk = "0.18"` dependency in `src-tauri/Cargo.toml`; `cd src-tauri && cargo check` passes and `Cargo.lock` keeps tauri 2.11.1.
- [ ] 1.2 Gate (throwaway, not committed): on a dev build, create one child webview on the real config-created main window with `add_child` and a remote URL, and confirm it loads. If it fails, try `WebviewWindow::as_ref().window()`; if that fails too, stop and report to the user before building anything else.

## 2. Pure Rust core

- [ ] 2.1 Test (Red): in `src-tauri/src/browser_webview/bounds_tests.rs`, `normalize` clamps `{x:900,y:50,w:300,h:900}` in a 1000 by 700 window to `{x:900,y:50,w:100,h:650}`; `{w:0}` and `{h:1}` return `Hide` ("Rectangle is clamped to the window", "Collapsed slot hides the child").
- [ ] 2.2 Test (Red): in `profile_tests.rs`, `profile_dir(D, "ws-7f3a")` equals `D/browser-profiles/ws-7f3a`; ids `../../etc`, `a/b`, empty, and a 65-character id return an error ("Profile directory per workspace", "Path traversal in a workspace id is refused").
- [ ] 2.3 Test (Red): in `policy_tests.rs`, `allow_navigation` accepts `https://example.com`, `http://localhost:5173`, `about:blank` and rejects `file:///etc/hosts`, `javascript:alert(1)`, `data:text/html,x`, `ftp://h`; `label_for_tab("bt-1734-ab")` returns `browser-bt-1734-ab` and `label_for_tab("a b")` errors ("Page-initiated navigation to a blocked scheme").
- [ ] 2.4 Test (Red): in `registry_tests.rs`, `remove_session("s1")` removes tabs `bt-1` and `bt-2` of `s1`, returns both labels and leaves tab `bt-3` of `s2`; `remove("bt-1")` leaves no entry ("Closing a tab closes its webview", "Closing a session closes all its webviews").
- [ ] 2.5 Implement `src-tauri/src/browser_webview/{mod.rs,bounds.rs,profile.rs,policy.rs,registry.rs}` and declare the module in `src-tauri/src/lib.rs`.

## 3. Capability isolation

- [ ] 3.1 Test (Red): in `src-tauri/src/capabilities_tests.rs`, parse every file under `src-tauri/capabilities/` and assert no `remote` key, no `windows` key, `webviews` equal to `["main"]`, and the permission list equal to the pre-change list ("capabilities grant nothing to browser labels").
- [ ] 3.2 Test (Red): with `tauri::test` and the real context, an invoke of `browser_validate_url` from a webview labeled `browser-bt-1` with origin `https://example.com` is rejected ("remote origin is denied"). If the mock runtime cannot carry the ACL, replace this task with the walk row W5 and record why in `design.md` Open Questions.
- [ ] 3.3 Change `src-tauri/capabilities/default.json` from `windows` to `webviews: ["main"]` without touching permissions.

## 4. Commands, events and Linux layout

- [ ] 4.1 Test (Red): in `src-tauri/src/browser_webview/commands_tests.rs` with a fake `ChildHost` trait (records calls, no GTK), `browser_webview_open` rejects a bad workspace id and a `file://` URL without calling the host ("Path traversal in a workspace id is refused"); a valid call creates the entry and asks the host for one webview with profile `D/browser-profiles/ws-7f3a`; `set_visible` for an unknown tab returns an error; `close_session` closes every webview of the session ("Profile directory per workspace").
- [ ] 4.2 Implement `src-tauri/src/browser_webview/commands.rs` (`browser_webview_supported`, `_open`, `_set_bounds`, `_set_visible`, `_navigate`, `_history`, `_focus`, `_focus_host`, `_close`, `_close_session`) over a `ChildHost` trait, with the on_navigation, on_page_load, on_new_window and on_download handlers emitting `browser:page-event`, `browser:new-window` and `browser:download-blocked`.
- [ ] 4.3 Implement `layout_linux.rs` (`GtkOverlay` + `GtkFixed`, main thread only, focus signals emit `browser:child-focus`, process-terminated reload) and `layout_stub.rs` (`cfg(not(target_os = "linux"))`, returns `unsupported`); register the commands in `generate_handler!` in `src-tauri/src/lib.rs`.
- [ ] 4.4 Add `("ctrl+l", "browser:focus-url")` to `RESERVED_SHORTCUTS` in `src-tauri/src/browser.rs` and update its doc comment.

## 5. Frontend pure helpers

- [ ] 5.1 Test (Red): in `src/lib/browser/childState.test.ts`, `computeChildState` returns hidden for: panel not shown, a non-active tab, slot width 0, and an overlay rect intersecting the slot; visible with the slot rect otherwise; nested overlays keep it hidden until the last one is gone ("Inactive tabs are hidden", "Browser not shown hides every child", "Nested overlays keep it hidden").
- [ ] 5.2 Test (Red): in `src/lib/browser/overlayBlock.test.ts`, `rectsIntersect` is true for `{600,80,500,700}` vs `{650,100,200,150}` and false for `{600,80,500,700}` vs `{10,10,200,150}` ("Overlay outside the slot is ignored").
- [ ] 5.3 Test (Red): in `src/lib/browser/renderBackend.test.ts`, `chooseRender({supported:false})` is `iframe`; `{supported:true, createFailed:true}` is `iframe`; `{supported:true, createFailed:false}` is `webview` ("Non-Linux target uses the iframe", "Child creation failure falls back to the iframe").
- [ ] 5.4 Test (Red): in `src/stores/browserPageEvent.test.ts`, applying a page event `{tab_id:"bt-1", url:"https://example.com/b", title:"Example Domain", can_back:true}` updates the tab url, label `example.com` and `canBack` ("Page-initiated navigation updates the URL bar", "Title updates the tab label").
- [ ] 5.5 Implement `childState.ts`, `overlayBlock.ts`, `renderBackend.ts` under `src/lib/browser/` and `browserPageEventAction` in `src/stores/browser.ts`.

## 6. Panel integration

- [ ] 6.1 Extract the iframe markup from `src/components/browser/BrowserPanel.tsx` into `BrowserIframeView.tsx` without changing it, and add `WebviewSlot.tsx`.
- [ ] 6.2 Wire `BrowserPanel.tsx`, `BrowserHost.tsx` and `BrowserToolbar.tsx`: lazy `browser_webview_open`, bounds and visibility push on change, overlay scan with `MutationObserver`, child-focus gated shortcut registration, `browser:focus-url` handling, back, forward and reload through `browser_webview_history`, fallback notice, new-window and download events.
- [ ] 6.3 Register `onSessionPruned` to invoke `browser_webview_close_session`, and close the child when a tab closes.
- [ ] 6.4 Add `data-nergal-overlay` to custom overlays that have no dialog, menu or popover role (command palette, which-key, search modal, confirm host), found by reading each component.
- [ ] 6.5 Update `docs/architecture.md`, `docs/patterns.md` (overlay marker, child focus) and `docs/shortcuts.md` (`ctrl+l` reserved while a page holds focus).

## 7. Verification

- [ ] 7.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`.
- [ ] 7.2 `pnpm exec tsc --noEmit` and `pnpm test`.
- [ ] 7.3 Audit added comments (WHY only) and scan the diff for real machine paths (home directory, scratchpad, user config or ssh folders) with the scan from the global rules; it finds nothing.
- [ ] 7.4 Reinstall with `pnpm tauri build` and `sudo dpkg -i src-tauri/target/release/bundle/deb/Nergal_*.deb`, then walk the rows below with the user.

| ID | What to check | Where |
|---|---|---|
| W1 | Open `https://github.com/login` in a browser tab: the page renders and the user can type in the fields and click Sign in with the real mouse | Desktop app, Browser panel in dock |
| W2 | Open the command palette over the page: the page disappears while it is open and returns at the same scroll position after Escape | Desktop app, Browser panel in dock, any page |
| W3 | Resize the window and drag the right-panel splitter: the page always fills the panel with no gap or overflow; switch to floating mode and back keeps the page state | Desktop app, Browser panel, dock and floating |
| W4 | With the page focused press `Ctrl+L`, then `Ctrl+T`: the URL bar gets focus, then a new tab opens; click the page, switch to the Git panel and back: focus is not stuck | Desktop app, Browser panel |
| W5 | Open a page that runs `window.__TAURI_INTERNALS__.invoke("browser_validate_url",{url:"https://a.test"})` in the console: it is rejected (only if task 3.2 was replaced) | Desktop app, a local test page in a tab |
