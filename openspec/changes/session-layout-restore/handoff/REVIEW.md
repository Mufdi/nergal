# Review

Pending. Reviewers write their findings here after the build.

## Frontend review

---
type: review
feature: session-layout-restore
reviewer: frontend
reviewed_at: 2026-12-01
verdict: PASS_WITH_NOTES
---

Static review of `git diff 0bafc701..HEAD -- src` (no rendered app). Frontend UI surface is small: one placeholder, one focus guard, a spawn refactor, two call sites. 0 blocking, 1 Important, 4 Nits.

### Important

- Important `src/components/terminal/TerminalPane.tsx:166-170` — the "Waiting to resume" placeholder has no `role="status"` / `aria-live`. A screen reader user (or the a11y tree seen by `playwright-cli snapshot`) gets no signal that panes are waiting nor when they start; the text also vanishes silently when the turn is granted. Expected: a pane that is deliberately blank explains itself to AT → add `role="status"` on the wrapper (polite, no `aria-live` churn on N panes since it is mounted once per waiting pane).

### Nits

- Nit `TerminalPane.tsx:167` — patterns.md §14 says a region that fills while content loads uses `<ProgressBar>`; the placeholder is plain text with no motion. It matches design D6 and docs/design.md §7.4 (`text-xs text-muted-foreground`), so it is spec-compliant; a slim ProgressBar or `PulseDots` after the label would tell "waiting" from "dead pane" over an 8 s-per-pane queue. Optional, say in the walk if panes look frozen.
- Nit `TerminalPane.tsx:167` — `text-muted-foreground` on the pane background vs the sibling states in this file that use `text-terminal-foreground/70|40`; confirm contrast on the terminal-colored pane in the walk (both themes).
- Nit `TerminalManager.tsx:54` — the dialog probe `[data-slot="dialog-content"], [role="dialog"]` is a DOM query tied to shadcn markup. It covers `ui/dialog.tsx`, `ConfirmHost`, `select`; Zen mode and PrViewer carry `role="dialog"` too. Overlays that use neither (command palette if it is not a Dialog, Quake overlay) are not detected. Fine as written because `focusZone === "terminal"` is checked first; just verify the palette sets the zone away from `terminal` (walk 8.5).
- Nit `App.tsx:94-95` — the rewritten comment line runs past one line and reads as narration ("The layout save rides the same race."); trim to the WHY (a close inside the 500 ms debounce would lose the layout).

### Checked, no finding

- Focus guard: applied only when `report.queued` (`terminalService.ts:722`), so first-start and one-pane non-restore spawns focus exactly as before. Null guard (`TerminalManager` unmounted) fails closed (no focus). Registered/cleared in an effect with cleanup.
- Queue stall: `waitForLayout` (60 frames) and `waitForConfig` (1 s) are bounded, and the 8 s timer starts at `started()`, so an in-flight id cannot wedge the queue before start; a throw before `started` drops the key and releases (gatedSpawn tests).
- Placeholder only renders when `pane.sessionId` is set and queued, so it never collides with the empty-state logo (`!sessionId`); the gate sits before container creation, so the opaque container does not hide it.
- App close flow: `Promise.all([flushPendingDeletes(), flushLayoutSave()])` stays inside the existing 5 s race; nothing pending closes immediately as before. `startLayoutPersistence` has a cleanup return.
- Sidebar: `void restoreLayoutOnce(ws)` after the workspaces load, inside the existing `.then`; errors do not reach the `.catch(() => {})` swallow because it is voided (confirm `restoreLayoutOnce` never throws, covered by `layoutPersistenceThrow.test.ts`).
- One-pane / first-start parity: `showInPane` is the only gated caller; `gated` defaults false elsewhere; when the id is not enqueued `claimNow` returns true in the same tick, so no extra microtask delay.

### Walk-only checks

1. Restart with 3 panes: placeholder shows centered in panes 2 and 3 while pane 1 boots, then each pane starts in order, focused pane first.
2. Placeholder contrast and size in light and dark themes, on the pane background.
3. While panes wait, open the command palette / a confirm dialog / click the sidebar: the late-starting terminal must not steal focus (walk 8.5).
4. Close a waiting pane's tab, click another session into a waiting pane, `leader u`: no hidden agent boots later, placeholder disappears.
5. Close the window right after a pane change (inside 500 ms): relaunch restores that change.
6. First launch with no saved layout and a single pane with one session: spawns and focuses the terminal at once, no placeholder flash.
7. Equal pane widths after restore; manual drag still works in the current run.
8. Quake terminal and env shells still open instantly (not gated).

## Adversarial review

---
type: review
feature: session-layout-restore
reviewer: adversarial
reviewed_at: 2026-12-01
verdict: FAIL
---

Scope: `git diff 0bafc701..HEAD` (FRI-641 only), the delta spec, `design.md` with Revisions 1-2, `implementation.md`, `tasks.md`. Files changed: 27. LOC: +2030 / -231. Baseline for regressions: `git show 0bafc701:<path>`.

### Pass 1 — Bugs

- Important `src/components/terminal/terminalService.ts:696` — The queue releases the next pane on the shell prompt, not on the agent screen. `start_claude_session` spawns the user's login shell, waits for its first output (`src-tauri/src/pty.rs:1658-1662`, ready signal at the first PTY read), and only then types the agent command (`pty.rs:1816`). The command returns after that write. The attach snapshot at `terminalService.ts:696` therefore already holds the shell prompt and the echoed launch line, so `gridHasText` is true and `report.output(initial)` settles the head at once. The next pane then starts while the previous agent still boots. The queue degrades to "release when `start_claude_session` returns", which `design.md` D5 rejects ("N boots would still overlap"). This breaks the requirement "Restored panes start in a queue" (a session settles "when its terminal first shows a non-blank cell" is meant as "the agent has booted", `design.md:140`) and walk 8.5 ("`htop` never shows two agents booting at once"). The unit tests pass only because they feed synthetic blank grids. Fix: settle on a signal that the agent made, not the shell. Options: the agent `SessionStart` hook for the session id; or ignore the attach snapshot and the echo, and settle on the first grid change after a minimum delay; or a fixed floor before the next start plus the 8 s cap. Update D5 and the spec wording to the chosen signal.

### Pass 2 — Security

- No finding. `save_session_layout` takes a typed struct, re-validates it in `SessionLayout::validate` (`src-tauri/src/db/session_layout.rs:18-39`), and writes with a parameterized upsert. A bad stored row reads as no layout.

### Pass 3 — Compliance

- Nit `src/lib/launchQueue.ts:64-73` and `src/components/terminal/gatedSpawn.ts:35` — Builder deviation `claimNow` is not recorded. `design.md:120` and D5 step 2 still say the gated spawn awaits `turn(key)`; `implementation.md` has no `claimNow`. Behavior check: `claimNow` claims only when nothing is in flight and the id is the head, the same rule as `pump`, so it does not start two agents at once with the current callers. One latent hazard: `claimNow` resolves a stale request for the same id with `false` (`launchQueue.ts:67`). That requester's catch then calls `drop(key)`, which releases the id that `claimNow` just put in flight, and the next id starts. Only the `pending` guard (`gatedSpawn.ts:28`) keeps this unreachable. Fix: record `claimNow` in D5 and `implementation.md`, and make `claimNow` return `false` when a request for the id is already stored.
- Nit `src/components/terminal/terminalService.ts:672-674` — A drop after `checkLive` but during the `start_claude_session` await releases the next id while the dropped agent still boots. The dropped spawn then registers a hidden entry, so that agent runs hidden. The window is the shell start time (at least 200 ms, `pty.rs:1662`). Design and spec cover only a drop before the start call. Fix: on a drop of an id that already called `checkLive`, keep the queue held until that spawn ends, or kill the PTY of a session that left all panes during its start.
- Nit `src/stores/layoutPersistence.ts:140` — The restore sets the focus zone to `terminal` without the dialog check that the late spawn uses (`TerminalManager.tsx:51-58`). When `get_session_layout` is slow at boot and the user already opened the command palette or a dialog, the restore moves the zone under the open dialog. Fix: apply the same guard (`[data-slot="dialog-content"], [role="dialog"]`) before the zone write.
- Nit `src/App.tsx:106-109` — The comment says a re-issued close "no longer prevents". This is false now: when the 5 s race beats a stuck layout save, `inFlight` stays set and `hasPendingLayoutSave()` is still true. If `destroy()` fails, the fallback `close()` enters the handler again, prevents again, and waits another 5 s. Fix: let the handler skip the prevent on a second entry (a module flag), or clear the pending state after the race; update the comment.
- Acceptance criteria: every requirement and scenario of `specs/session-layout-restore/spec.md` has an implementing `path:line` and a test or walk step (Rust `session_layout_tests.rs`, vitest `layoutPersistence`, `launchQueue`, `gatedSpawn`, store tests, walks 8.4-8.8). No "not found" row. Note: the scenarios "The next start waits for output" and "A silent session times out" pass only against synthetic grids; see the Important finding.

### Regression checks, no finding

- Migration 034: registered in `migrate()` (`src-tauri/src/db/mod.rs:299`), `CREATE TABLE IF NOT EXISTS`, no `BEGIN`/`COMMIT`, version test moved to 34 in `db/mod.rs` and `session_layout_tests.rs`. Rollback plan keeps slot 34.
- Start-up: `WorkspacesView` is mounted also when the sidebar is collapsed (`Sidebar.tsx:210,221`), so the restore always runs after the first `get_workspaces`. A first start with no row changes no atom and saves nothing.
- No save before the restore: `doSave` returns while `layoutRestoredAtom` is false, also on a close flush. A close during the restore keeps the stored row.
- Close: without a pending delete or save, the handler returns before `preventDefault`, as at `0bafc701`. The save flush never rejects, so `destroy()` always runs. No tab or pane write runs on PTY exit, so the Rust `shutdown_all` on close does not change what the flush saves.
- Queue: `pump` and `claimNow` grant only with nothing in flight. A failure at any step drops the key. A queued id that leaves the panes is dropped by the pane subscriber (`layoutPersistence.ts:150-156`) and by `destroy`.

### Harness entropy check

- Speculative abstractions: no. WHAT-comments: no new ones found beyond the App.tsx drift above. New deps: none.

### Verdict

FAIL — One Important finding. The queue settles on the shell prompt, which is always on screen when `start_claude_session` returns, so restored agents still boot together. Storage, migration, save and restore logic are sound.

## Security review

---
type: review
feature: session-layout-restore
reviewer: security
reviewed_at: 2026-12-01
verdict: PASS
---

Scope: `git diff 0bafc701..HEAD` (FRI-641 only), the change artifacts, the domain file `security-audit/DESKTOP-MOBILE-AND-LOCAL-IPC.md`. Rule applied: no finding without a crossed trust boundary and a concrete result. Files changed: 27. LOC: +2030 / -231.

### Pass 2 — Security

- No finding. Each surface below was checked; none crosses a trust boundary.

### Checked, no finding

- Migration 034 (`src-tauri/migrations/034_session_layout.sql`): static DDL, `CREATE TABLE IF NOT EXISTS`, `CHECK (id = 1)` pins one row. Registered at `src-tauri/src/db/mod.rs:299`. No data from outside the binary reaches it.
- SQL (`src-tauri/src/db/session_layout.rs:45-75`): both statements are constant strings. The upsert binds `?1`/`?2` through `params!`. No string concatenation, no injection path.
- Validation (`session_layout.rs:18-39`): runs on save and again on read. Version pinned to 1, panes capped at 16, tabs at 500, duplicate pane ids rejected, focus index bounded. A bad stored row reads as `None` with a `warn` log; it does not fail the boot. Session-id string length is not bounded, but the only writer is the packaged main webview, so no lower-trust caller can push a large row.
- Command exposure (`src-tauri/src/commands/session_layout.rs`, `lib.rs:598-599`): the two commands join the existing app-command set. The build has no app ACL manifest (`build.rs` uses plain `tauri_build::build()`), so they carry the same exposure as every other app command, including `start_claude_session`. The one capability (`src-tauri/capabilities/default.json`) targets window `main` with no `remote.urls`. The in-app browser (`src/components/browser/BrowserPanel.tsx:51`) is a cross-origin `<iframe>`: it cannot read the parent's `__TAURI_INTERNALS__` or the per-run invoke key, so it cannot call these commands. This surface existed before FRI-641; the diff adds no new origin, window, or webview.
- Saved ids into a launch (`src/lib/layoutPersistence.ts:51-68`, `src/stores/layoutPersistence.ts:86-125`): `planRestore` keeps only ids found in the `get_workspaces` result that are not completed and not pending delete. A forged id in the row that is not one of the user's sessions is dropped before any spawn. The restore sets only `resume: "continue"` (`terminalService.ts:413`), never a value from the row. `cwd` comes from the session's workspace, not from the row. The backend re-checks the id with `find_session` and runs `refuse_launch` (`src-tauri/src/pty.rs:1571-1581`). A row that names a real session of the user only resumes that session in its own directory.
- Tampered DB file: the DB is local state owned by the same OS user. A writer of that file can already change the `sessions` table and every other launch input. Self-harm within one account is not a boundary.
- New IPC surface: none beyond the two commands. No socket, deep-link route, event, or MCP tool is added. Errors return `e.to_string()` and hold no secret.
- Log content: the `warn` on an unreadable row can echo part of the row (session ids). Session ids are not secrets.

### Harness entropy check

- Speculative abstractions, WHAT-comments, new deps: none in the security scope.

### Verdict

PASS — 0 Important, 0 Nit. The new commands take a typed, validated struct and use parameterized SQL. Restored ids pass through the live-session filter on the frontend and the `find_session` check on the backend, and no row value reaches a spawn argument. The exposure of the commands equals that of the existing app commands, and no remote content can reach them.

## Adversarial re-review

---
type: review
feature: session-layout-restore
reviewer: adversarial
reviewed_at: 2026-12-01
verdict: PASS_WITH_NOTES
---

Scope: `git diff 72c0929d..HEAD` (test commit `3f3276b1`, fix commit `6e3a8481`) against the Adversarial section above and design Revision 3. Files changed in code: 10. Queue tests run: `agentReady`, `gatedSpawn`, `gatedSpawnReview`, `launchQueue`, `layoutPersistence`, `layoutPersistenceDialog` (6 files, 51 tests, all pass).

### Earlier Important: resolved

- The queue no longer settles on terminal output. `report.output` is a no-op (`src/components/terminal/gatedSpawn.ts:50`). The in-flight id settles only on `settleOnAgentReady` (`src/lib/agentReady.ts:10-13`), called for every `hook:event` that carries a Nergal session id (`src/stores/hooks.ts:116-117`), or on the 8 s timer that `started()` arms (`src/lib/launchQueue.ts:114-115`). `settled` for an id that is not in flight is a no-op (`launchQueue.ts:52`), so `session_start` of other sessions, `/clear` and compaction do not move the queue.
- The hook reaches Nergal for a resumed session. Claude Code fires `SessionStart` for `--continue` and `--resume` (source `resume`). Nergal installs it globally as `nergal hook send session-start` (`src-tauri/src/setup.rs:8-15`). The restore spawn uses the same `start_claude_session` path as any launch, so the PTY carries `NERGAL_SESSION_ID`, and the agent entry exists before the spawn (`src-tauri/src/commands/workspaces_sessions.rs:491`), so `bind_hook_event` accepts the event (`src-tauri/src/hooks/server.rs:415-429`). `process_event` has no early return before the emit for `SessionStart` (`server.rs:1390-1556`); the event goes out with `event_type` `session_start` (`server.rs:49-50`) and the Nergal id (`server.rs:1555`).
- A `session_start` that arrives before `started()` releases the id; the later `started()` is a no-op because the id is no longer in flight (`launchQueue.ts:109`). No stale timer stays armed.
- Codex: when no hook reaches Nergal, the 8 s timer after `started()` releases the id. See the Nit on the design wording.

### Earlier nits: resolved

- `claimNow` superseding a stale request: a `false` turn for an id that is still queued now returns without `abandon` and without `onFailure` (`gatedSpawn.ts:34-39`). A `false` turn from a drop of a waiting id sees `isQueued` false, throws `LaunchDroppedError`, and `abandon` is a no-op because the id is neither in flight nor waiting (`launchQueue.ts:63-69`).
- Drop after `checkLive`: `drop` keeps the in-flight slot when `checked` ran (`launchQueue.ts:65`). The slot releases at `started()` (`launchQueue.ts:110-113`) or at `abandon` when the start fails (`gatedSpawn.ts:53`). `checkLive` sits right before `spawn` (`terminalService.ts:672-674`) and `start_claude_session` is bounded (5 s shell wait plus 200 ms, `src-tauri/src/pty.rs:1659-1662`), so the hold cannot wedge the queue. A drop before `checkLive` still releases at once. Two agents never start together: `pump` and `claimNow` grant only when nothing is in flight (`launchQueue.ts:40`, `:89`), and the held id stays in flight until it releases.
- `hasOpenDialog()` (`src/lib/dialogOpen.ts:1-4`) returns false without `document`; only tests hit that branch. In the webview it is the same probe as before. The restore frame now checks it before the zone write (`src/stores/layoutPersistence.ts:141-145`). No `[role="dialog"]` element in `src` stays mounted when closed: `ZenMode` and `VaultSearchModal` render it only when open. `VaultNoteFinder` also renders as the right-panel picker view (`src/components/layout/RightPanel.tsx:272`); while that view shows, the probe is true and the late terminal does not take focus, which is the intended result for a user in the finder.
- App close: a fallback `close()` after a failed `destroy()` now passes through (`src/App.tsx:104-105`). Comments state the WHY. See the Nit below for the double-close case.
- Frontend items: `role="status"` and `PulseDots` on the placeholder (`src/components/terminal/TerminalPane.tsx:168-170`).

### Nits

- Nit `src/App.tsx:104-105` — `flushStarted` also passes through a second close that arrives during the 5 s race, not only the fallback `close()` after it. A user who presses close twice while a layout save is in flight gets `destroy()` at once, before the save ends. Before this fix, `hasPendingLayoutSave()` was still true and the second close was prevented. (Pending deletes already behave like this since `0bafc701`, because `flushPendingDeletes` clears the map before it awaits.) The window is short, because the save is one local command. Fix: set a second flag after the race. While the flush runs, prevent and return. After the race, pass through.
- Nit `src/lib/launchQueue.ts:60-62`, `:110-113` — The hold ends at `started()`, which is the moment the dropped agent's command was typed. The dropped agent then boots in the same time span as the next id, so the comment "instead of overlapping it" claims more than the code does. This matches the spec ("until that start resolves", `specs/session-layout-restore/spec.md:173`) and the window is rare (a pane closed during its own start). Fix: in `started()` with `dropRequested`, arm the normal timer instead of a release, so the dropped session settles on its `session_start` or on the timeout. Or correct the comment.
- Nit `design.md:193`, `:245` — The design says Codex has no hooks and depends on the timeout. Nergal registers `SessionStart` for Codex too (`src-tauri/src/agents/codex/setup.rs:98`). When Codex hooks are on and the event carries the Nergal id, a Codex pane settles on its hook. Otherwise it settles on the timeout. Both are correct behavior; change the wording to "agents or setups whose hook does not reach Nergal".

### Checked, no finding

- `checkedId` and `dropRequested` reset on every release (`launchQueue.ts:55-56`), so a held state cannot leak to the next id.
- A drop after `started()` (timer armed) keeps the slot until the hook or the timer, which is the intended settle.
- `abandon` of an in-flight id releases at once, whether held or not (`launchQueue.ts:66`). A failed start has no agent to wait for.
- The locked test change in `gatedSpawn.test.ts` is recorded as an orchestrator ruling (`handoff/evidence.md`). The new case asserts no settle on output and one settle on the signal.

### Verdict

PASS_WITH_NOTES — 0 Important, 3 Nits. The queue now waits for the agent's own `SessionStart` or the 8 s timeout, the hook path reaches Nergal for resumed Claude Code sessions, and the new `checked`/`abandon`/hold logic grants one id at a time and always releases.
