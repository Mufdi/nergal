---
type: review
feature: shells-after-reload
reviewer: adversarial
reviewed_at: 2026-12-26T13:01:08-03:00
verdict: PASS_WITH_NOTES
---

# Review — shells-after-reload

## Diff scope

- Files changed: 17 tracked + 8 new source/test files (openspec artifacts apart) · tracked LOC: +165 / -26

## Pass 1 — Bugs

- [Nit] `src/stores/shellReattach.ts:77-83` — the notice has no time limit and its count is fixed text. Probe: crash reload, live `x1`, `x2`, room for 2; the user then makes room and opens `x2` with Open Shell Pane. Nothing waits any more, but the toast still says "1 shell is still running without a pane... use Open Shell Pane", and following it starts a new shell. → raise the same id again (or drop the description) when `unplacedShellIdsAtom` changes, while `isToastOpen("ui-reloaded")`
- [Nit] `src/lib/ctl/layoutHandlers.ts:237-241` (also `paneSplit`, `:191-196`) — existing code that reads the layout before `await paneCapacity()` and then replaces the whole layout. The reattach is a new concurrent writer: if it lands inside that await, the stale layout drops the returned panes and `commitLayout` kills their shells. Reproduced in vitest (`pane.open-shell` started 0 to 5 microtasks after `reattachFreeShells`: `kill_aux_shell` for `x1` and `x2`). In a production build the dynamic import is `Promise.resolve().then`, so the await stays in one task and I expect no interleaving there; it is latent, or possible in dev. → read `paneLayoutAtom` after the await, in both handlers
- [Nit] `src-tauri/src/pty.rs:2426-2430` — `live_aux_shells` takes `session_ptys` and then `instances` even when the owner has no shells, and every interface load now calls it once per session at the same time (`shellReattach.ts:61`). While one PTY write holds `instances`, each call blocks a runtime worker, and the first one holds `session_ptys`. → return early when `term_ids` is empty

## Pass 2 — Security

- No finding. The marker only triggers a notice. `shell_id` cannot be passed by an agent: `env_shell_item` closes the object (`src-tauri/src/ctl/registry_args.rs:93-104`) and `ctl/schema.rs` enforces it. The agent route `ui.action open-shell-pane` is replaced by `pane.open-shell` (`ctl/commands/ui_actions.rs:114-118`), so an agent cannot pull a waiting user shell through the changed shortcut handler.

## Pass 3 — Compliance

- [Nit] `src/lib/ctl/layoutHandlers.ts:130-160` — `ctl/coverage.rs:53` says `layout.get` covers `list_aux_shells`, but `layout.get` does not report waiting shells and `pane.close-shell` answers `no_such_pane` for them. The non-goal names only `pane.open-shell`. → add a waiting list to `layout.get`, or name this limit in the non-goals
- [Nit] `openspec/changes/shells-after-reload/specs/quake-terminal/spec.md:4` — the exception to "Shell exit retires its tab" is stated only in the added requirement. After the archive, that scenario still says the tab SHALL be removed with no condition, and "Environment shells" still defines a saved tab as `(label, command, cwd?)`. → modify "Per-session auxiliary shells" and "Environment shells" in the delta

### Requirements and their code

| Requirement | Code |
|---|---|
| Plain shell pane (modified) | `src/stores/shortcuts.ts:498-509`, `src/lib/paneLayout.ts:166-188`; never saved: `src/lib/layoutPersistence.ts:18-28` |
| Live shells come back after an interface reload | `src/stores/shellReattach.ts:55-74`, `src/lib/paneLayout.ts:191-214`, `src/stores/layoutPersistence.ts:170-176`, `src/components/layout/useSidebarController.ts:163-166` |
| Open shell pane returns to a waiting shell first | `src/stores/shortcuts.ts:500-506`, `src/stores/shellPanes.ts:17-22` |
| A crash reload is announced once | `src-tauri/src/ui_reload.rs:3-7`, `src-tauri/src/lib.rs:912-915`, `src/stores/shellReattach.ts:31-37`, `:76-83` |
| A shell whose process ended never comes back | `src-tauri/src/pty.rs:2415-2479`, `:1496-1507` |
| Quake shells reattach after a reload | `src-tauri/src/models.rs:123-125`, `src/stores/quake.ts:49`, `:129`, `:172-173`, `src/stores/shellReattach.ts:60-61` |

- Acceptance criteria: [x] the frontend scenarios have a passing test. [.] The Rust scenarios have a test that I read and did not run. [.] Walk tasks 7.3 to 7.5 are open.

## What was checked

- **Lock order**: every place that holds both locks takes `session_ptys` before `instances`; the new function agrees, and it takes trackers and `aux_shells` only after both guards drop.
- **Signals to reaped processes**: `child_pid` is cleared before the drop, and `reap_child` then gets the cached exit status. `try_wait` success always leads to removal in the same critical section, so no other path can signal that PID.
- **Restarted id**: end of file compares the PTY id; retire removes one `aux_shells` entry.
- **Archive, close and quit**: archive uses the list and now ignores ended shells. The close and quit handlers in `App.tsx` and `flushBeforeExit` count no shells. `shutdown_all` still ends waiting shells.
- **Tabs saved before this change**: they get `env-<position>`, the same ids as the running load, until the first save stores every id. No UI path saves a mix of tabs with and without ids.
- **Crash address, production form**: own offscreen WebKitGTK 2.50 view with a `tauri://` scheme, web process killed twice. The address is still available in the handler, the marked address loads, `replaceState` clears it, and the second crash marks it again.
- **Crash address, Tauri and development**: read in source only. The asset protocol cuts the query (read in tauri 2.11.1; the lock file has 2.12.7), and the local-address check accepts a query for both `tauri://localhost` and the dev address.
- **Tests**: in a scratch copy, 119 files and 869 tests under `src/stores` and `src/lib/layoutPersistence.test.ts` pass. `openspec validate` passes, with two length warnings.
- **Not run**: cargo (reserved for builders), and the real app.

## Harness entropy check

- Speculative abstractions? no · New deps? no · WHAT-comments? one: `src/lib/paneLayout.ts:190` describes what the function does

## Contrived, no fix asked

- A shell that exits while the list reply travels can get a dead pane; a waiting shell that ends while a background child holds its PTY gives no exit event; Open Shell Pane pressed before the reattach ends starts a new shell and uses the room; closing a quake tab, then its session, reopening it (the tabs come from the stale workspace data, as before this change) and crashing can leave a quake shell without a tab.

## Verdict

PASS_WITH_NOTES — no Important finding. Every delta requirement has code, and the lock, PID and restarted-id paths hold on reading. The five nits are a stale notice, a latent race in existing agent handlers, an avoidable lock, and two documentation or coverage gaps. The Rust tests and the three walk tasks still need their own evidence.

---
type: review
feature: shells-after-reload
reviewer: security
reviewed_at: 2026-12-26T13:10:00-03:00
verdict: PASS_WITH_NOTES
---

# Review — shells-after-reload (FRI-783), security lens

> The worktree changed during this review (edits at 13:01 and 13:03: `pty.rs`, `shellReattach.ts`, `layoutHandlers.ts`, new `paneAddRace.test.ts`, `shellReattachNotice.test.ts`). The production code was read again after those edits and the lines below refer to that state. The two new test files were not read.

## Diff scope

- Base 761d9a77, uncommitted: 19 tracked files (+174 / -29) plus untracked sources, tests and change artifacts.

## Pass 1 — Bugs

- [Important] `src-tauri/src/lib.rs:913` — After a crash recovery, the mouse Back button reloads the whole interface. `load_uri` with the marker is a new address, so WebKit adds a history entry; the old `reload()` added none. `replaceState` only rewrites the new entry. wry turns mouse button 8 into `history.back()` when the page does not prevent it (`wry-0.57.4/src/webkitgtk/synthetic_mouse_events.rs:157-160`), and no handler in `src/` handles button 3 or 4. Input: the web process crashes once, the interface recovers, then the user presses mouse Back over the window. Result: the interface loads again with no notice, and in-memory interface state is lost (open dialogs, unsaved drafts). Each crash adds one more entry. → Call `preventDefault` on buttons 3 and 4 in a window-level capture `mouseup` listener, or keep `reload()` and carry the crash flag outside the address. plan-covered: no
- [Nit] `src-tauri/src/pty.rs:2415` — The list also changes state for its second caller, `src/stores/workspaceArchive.ts:80`, which the plan does not name. Input: in a quake tab, `pnpm dev &` then `exit` (the job keeps the PTY open, so the tab still shows its output); then Archive workspace, and Cancel. Result: the query retired the shell, so the tab stays but its output stops and its input fails, although the user cancelled. The job survives. → Filter ended shells without retiring them for the archive question, or record it as an accepted edge.

## Pass 2 — Security

No vulnerability found. What was traced:

- **Who can load an address in the main view.** The crash hook reuses the view's own current address and sets only its query (`ui_reload.rs:3-7`). It takes no input from a page, a link or a deep link. The browser panel still refuses the app origin (`browser_webview/policy.rs`, `is_app_origin`). If the main view were already on a foreign page, the old `reload()` would have loaded it again too.
- **What the marker allows.** It is read once and compared with `crash` (`shellReattach.ts:35-41`). It only selects a notice with fixed text. Reattach runs with or without it, so a forged marker gives a false notice and nothing else.
- **IPC permissions of the loaded address.** Tauri 2.12.7 decides locality by scheme and domain, or relative to the app URL (`webview/mod.rs:1961-2002`), and its asset protocol ignores the query (`protocol/tauri.rs:149-153`). The query therefore gives neither more nor less access. A non-local address still needs an ACL entry for every command (`webview/mod.rs:2080`), and `capabilities/default.json` has no remote scope.
- **Shell ids.** Agents cannot set `shell_id`: the `env_shell_item` schema is closed (`ctl/registry_args.rs:93-104`, `ctl/schema.rs:73-78`). Stored ids come from the interface. The terminal id is always `<session>::<shell>` with the session chosen by the caller, and both parsers split at the first `::`, so an id with a separator stays inside its own session. The only id collision found is the one the plan accepts (`session.set-env-shells` saves tabs without ids); it stays inside one session.
- **Signals.** `try_wait` and the removal from both maps share one critical section (`pty.rs:2430-2456`), so no other reader can take the released PID from the maps. `child_pid` is cleared before the drop, and `Drop` and `reap_child` then send no signal. The other kill paths still signal an unreaped child, whose PID cannot be reused.
- **Loss of a live shell.** Only `Ok(Some(_))` retires; a `try_wait` error or a shell that is still starting counts as live. `appendShellPanes` never removes a pane, so `commitLayout` disposes nothing. The late edit to `paneSplit` and `paneOpenShell` reads the layout after its await, which closes a real way to drop a pane that was just restored.
- **What an agent sees or drives.** `layout.get` lists panes and the active session's quake tabs, not waiting shells. `pane.open-shell` still creates a new id, so an agent cannot adopt a waiting shell. A restored shell pane has the same exposure as before the reload.

## Pass 3 — Compliance

Out of this lens (the adversarial reviewer covers it). Open: walks 7.3 to 7.5 are not done, so the address with a query is not yet proven in the real app.

## Gate 4 — insecure-defaults

PASS. The diff adds no secret, credential, crypto, permission, environment variable or auth default. Fallbacks checked: no parseable address keeps the old `reload()`; a missing `shell_id` becomes `env-<position>` in the same session; a failed shell list counts as empty, which hides shells but kills none.

## Harness entropy check

- No speculative abstraction, new dependency or WHAT comment found. No real machine path in the diff or the change artifacts.

## Evidence and limits

- **History entry, reproduced** in a windowless WebKitGTK 4.0 view of my own with a `tauri://` test scheme and its own web process ended twice. With `reload()`: 0 back entries after both crashes. With `load_uri`: 1, then 2, and `go_back()` requested `tauri://localhost/` again. `replaceState` worked on `tauri://`. The app uses WebKitGTK 4.1. The mouse button step comes from reading the wry source; it was not pressed in the app.
- **Background job, reproduced** with a private bash PTY: after `sleep 20 &` and `exit`, the shell had ended, the job was alive and the PTY gave no end-of-file in 4 s. The effect on the archive dialog follows from the code.
- Not run: cargo and vitest (reserved for the builders), and the app.
- Contrived, no fix round: a `shell:exited` event already in flight when a new shell starts with the same id makes the interface kill the new shell.

## Verdict

PASS_WITH_NOTES — No path gives a page, a link or an agent more access, and no signal can reach a reused PID. The Important finding is a side effect of the new recovery address, not a vulnerability: fix it before merge, because one crash leaves a mouse button that reloads the interface.
