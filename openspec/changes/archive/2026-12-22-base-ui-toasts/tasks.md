Read `plan.md` first. Red tasks belong to the test-writer; groups 1-9 implementation to Builder P; group 10 to Builder M.

## 1. Dependency and facade

- [x] 1.1 Test (Red): write `src/test/fakeToast.ts`, records on `globalThis` (plan, Builder coordination)
- [x] 1.2 Test (Red): "The same id replaces the toast in place", "Dismissing by id closes only that toast", "A toast raised before the region exists still shows"
- [x] 1.3 Remove `sileo`; check `@base-ui/react` is 1.10.0 and the lockfile has no `sileo` or `motion`
- [x] 1.4 Rewrite `src/stores/toast.ts` and add the history function in `src/stores/notifications.ts`

## 2. Toast region

- [x] 2.1 Test (Red): "A toast shows title, description, action and close button", "A title is shown as written"
- [x] 2.2 Test (Red): "The action button acts once and closes", "The close button closes without the action"
- [x] 2.3 Add `src/components/ui/toaster.tsx` and the keyframes in `globals.css`; remove the `sileo` styles
- [x] 2.4 Mount it in `Workspace.tsx`; move `BrowserToolbar.tsx` to the facade

## 3. Duration and limit

- [x] 3.1 Test (Red): "A toast without a duration closes after 6 seconds", "An until-closed toast stays", "Pointer over the region pauses the countdown"
- [x] 3.2 Test (Red): "A burst keeps the newest three", "Toasts that need the user are never pushed out"
- [x] 3.3 Test (Red), first one with the stubs of 6.7: "Keyboard focus stops the countdown without a focus ring", "An unfocused window pauses the countdown"
- [x] 3.4 `setRegionFocused` in the facade and the focus report in the region
- [x] 3.5 Provider default 6000 ms, library limit off, transient cap of 3 in the facade

## 4. Position and dialog checks

- [x] 4.1 Test (Red): "The region moves left while a page is visible", "A toast is not a dialog"
- [x] 4.2 Position classes and the root role override

## 5. Undo toasts

- [x] 5.1 Test (Red): "The Undo toast lives as long as the delete", "Hover does not keep an Undo alive", "Closing an Undo toast keeps the pending action"
- [x] 5.2 Test (Red): "The countdown is hidden from assistive technology", "Delete toasts are recorded and Copied is not"
- [x] 5.3 Move `pendingDeletes.ts` and `sessionTabs.ts` to the facade; dismiss at the destroy; fix `CountdownLabel`

## 6. Keyboard and focus

- [x] 6.1 Test (Red): "Toasts never take the focus", "Tab and Escape work inside the region"
- [x] 6.2 Test (Red): "F6 from the terminal reaches the toasts", "F6 without a toast goes to the terminal"
- [x] 6.3 Test (Red): "Keys on a toast button do not reach the panel", "Tab reaches every toast, newest first", "F6 is ignored while a dialog is open"
- [x] 6.4 Test (Red): "F6 reaches the toasts in a zen view", "F6 with a modifier never moves the focus", "A pointer press on a toast does not take the focus"
- [x] 6.5 Test (Red): "Leaving returns the keyboard when the focus started on nothing", "Leaving returns the keyboard when the previous element is gone", "Tab past the last button leaves the region"
- [x] 6.6 Test (Red): "A pointer press on the region outside a toast does not take the focus", "A replacement keeps the focus on its toast", "A replacement that keeps the action keeps the focus on the button"
- [x] 6.7 Test (Red), no visible focus ring (user agent and `matches` stubs, see plan): "An earlier pointer press does not decide where a closed toast returns the focus", "Closing the focused toast after starting on nothing goes to the terminal"
- [x] 6.8 Add `src/lib/toastKeyGuard.ts` (`installToastKeyGuard`, `leaveToastRegion`, `noteToastClosing`, `settleToastFocus`), install it in `main.tsx`, mark the zen views, export `hasActiveTerminal()` from `terminalService.ts`, call the close capture from the facade, prevent `mousedown` on the whole region
- [x] 6.9 `data-native-tab` on the region, newest-first DOM order, F6 case in `passThrough.ts`, focus rings with `:focus`

## 7. Recovery toasts: close and count

- [x] 7.1 Test (Red): "Closing the recovery toast resets its count", "Closing the failed-copy toast keeps the text for the exit"
- [x] 7.2 Change `fileRecovery.ts` (fixed titles, `onClose`, `offered` set)

## 8. Recovery toasts: existing contract with the new texts

Existing autosave tests cover these. The test-writer owns those files and their helpers: shared fake, new toast shape and new titles, before the build.

- [x] 8.1 Test (Red): "Quitting with a conflict leaves a copy", "Restarting with a failed save leaves a copy", "Closing the session leaves a copy"
- [x] 8.2 Test (Red): "Quitting during a pending session delete", "A stuck save does not cost the copy", "A recovery copy that fails offers the text"
- [x] 8.3 Test (Red): "Recovery toasts are not replaced", "A failed restart keeps the tabs", "Show copy opens the folder"
- [x] 8.4 Test (Red): "An old copy the user never saw is kept", "No copy without unsaved text", "Saves pending text before the cleanup"
- [x] 8.5 Test (Red): "Leaves one copy of a tab in conflict"

## 9. Cleanup and docs

- [x] 9.1 Remove `literalTitle` from `agentActivity.ts` and `codexUpdateNotice.ts`
- [x] 9.2 Update `index.html` comment, `docs/design.md`, `docs/patterns.md` §16, `docs/shortcuts.md`, `CHANGELOG.md`
- [x] 9.3 Before archive, pure rename of the library's name in seven specs under `openspec/specs/` (obsidian-deep-link, obsidian-quick-capture, obsidian-templates, obsidian-vault-config, obsidian-vault-search, post-session-runner, webview-content-security-policy): read `openspec instructions specs`, edit, run `openspec validate --specs`

## 10. Test migration (Builder M)

- [x] 10.1 Replace every other `vi.mock("sileo"` with the shared fake (autosave files belong to the test-writer)
- [x] 10.2 Update assertions to the `Toast` shape (`message`, `description`, `action`) and remove `literalTitle` expectations

## 12. Code review round 1

- [x] 12.1 Test (Red): "Deleting a closed session leaves one Undo", "A copy that fails while Copy text runs stays listed"
- [x] 12.2 Test (Red): "A drag across a toast does not close it", "F6 while the last toast is leaving does nothing", "F6 is ignored while the command palette is open"
- [x] 12.3 End the pending close from both delete actions; re-raise the failed-copy toast with what is left after a copy
- [x] 12.4 Swipe off in the region; F6 check in the guard for no toasts and for the palette
- [x] 12.6 Test (Red): "A note that keeps changing shows one toast"
- [x] 12.7 One toast id per session and note in `src/stores/obsidian.ts`; description height limit with its own scroll
- [x] 12.5 Docs: `Undo (…)` chord inside the region in `docs/shortcuts.md`, place of the toast section in `docs/patterns.md`, the toast clause of `openspec/specs/webview-content-security-policy/spec.md`

- [x] 12.8 Test (Red): "Cleaning up a closed session ends its close"
- [x] 12.9 End the pending close and destroy the terminal in the merge cleanup; reword the swipe comment; separator before the toast section of `docs/patterns.md`

- [x] 12.10 Test (Red): "An error toast says so to assistive technology", "The arrows scroll a long description"
- [x] 12.11 Screen-reader prefix for error toasts; description scroll keys in the guard; description and close color with at least 4.5:1 in every theme; close button of 24 px without a layout change; `docs/design.md` and `docs/patterns.md`

## 11. Verification

- [x] 11.1 `npx tsc --noEmit`, `pnpm test`, `pnpm build`
- [x] 11.2 `rg -i "sileo" src index.html package.json pnpm-lock.yaml docs openspec/specs` returns nothing
- [x] 11.3 Walk, toasts: success, error, info, action, long description, 6 at once; light and dark theme; entry animation and reduced motion
- [x] 11.4 Walk, keyboard: F6 from terminal and quake shell, Tab through two toasts, Enter and Space with the git panel and Linear panel as the active zone, Escape with zen mode and a floating panel open, F6 with a dialog open, click on a toast body then type and wait for the countdown, F6 in the three zen views, Shift+F6 from a panel, leave with nothing focused before and with a free shell pane focused, with 8 persistent toasts drag the scrollbar, press its track, use the wheel, press a gap and the padding, then type (the keys stay where they were), press a toast and later close another one reached by F6 from a panel, focus return after keyboard and mouse close, ring visible, countdown after F6
- [x] 11.5 Walk, Undo and recovery: close, delete session, remove workspace, quit inside the grace time, `Show copy`
- [x] 11.6 Walk, browser page visible: toast bottom-left, page stays visible; toast while a dialog is open, press it and note whether the dialog closes; give the page the keyboard, raise a plain toast and note whether it waits (if it does not, correct the spec before archive)
- [x] 11.7 Walk, Base UI regression: every dropdown menu (sidebar session menu, editors, TopBar), every select, every dialog (settings, ship, rename branch, Linear, confirm; the merge modal is not mounted anywhere and ClickUp is frozen), tabs, tooltips and scroll areas; open, keyboard navigate, Escape, click outside, focus return
