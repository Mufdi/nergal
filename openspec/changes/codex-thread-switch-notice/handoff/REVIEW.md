# Review: codex-thread-switch-notice (FRI-636)

Scope: diff 855de088..562de4e2, realistic use only. Test files from FRI-635 ignored.

## Adversarial review

Checked and found sound: subdirectory cwd (component-wise `starts_with`), symlinked worktree (both sides canonicalized), no stored id (`classify` returns Ok), resumed thread (same first-line id), no PTY-reader locking (the reader only does map lookups, then `spawn_blocking`), emit-on-change, ResetOk versus late recheck (`program_status` guard), `cfg` stubs through `HeldFiles::Unsupported`, no unwrap/expect in production code, no machine paths in the change files.

### 1. important: Root filter may admit non-parent subagent rollouts
- File: `src-tauri/src/agents/codex/thread_watch.rs:131-137` (`is_root` from `rollout_resolver.rs:60-62`).
- Scenario: `is_root` means only "no `parent_thread_id`". Codex review, compact and guardian threads use other subagent sources that may carry no `parent_thread_id`. A `/review` or auto-approval reviewer rollout that is newest and held open would read as another root thread. A normal session would then show "Codex cambió a otra conversación".
- I could not verify the 0.172 `session_meta.source` shape here. The tests only cover `parent_thread_id`.
- Fix: check the Codex 0.172 source. If `source` carries a subagent object, also require `source` to be a plain string. Add a fixture with a review-source rollout.

### 2. important: Frontend entry can desync from the backend state
- File: `src/stores/hooks.ts:266` (`clearCodexThreadOnStatus`) against `src-tauri/src/pty.rs:361-372`.
- Scenario: the listener drops the entry on any `session:program-status` with a null state. Backend state resets only through `ResetOk` or `mark_dead_if`. If a null status arrives without either (for example a clear report for a non-Codex resolve miss, `agents.resolve` returning None), the backend keeps `OtherThread`. The next probe then returns the same state, nothing is emitted, and the notice never returns.
- Fix: on a null-status clear, also reset the backend state (call `set_codex_thread_state(Ok)` in the EOF branch of `pty.rs:1179-1187`), or drop the frontend clear and rely on the backend `ResetOk`.

### 3. nit: Late probe can emit after a ResetOk
- File: `src-tauri/src/pty.rs:399-404`.
- Scenario: the job checks `program_status` before and after `check`, but the window between the final check and `emit_codex_thread` is open. A clear report landing there lets a stale `OtherThread` overwrite the reset. The window is milliseconds and needs an exit during a probe.
- Fix: accept, or compare-and-set the state under one lock.

### 4. nit: Runners never forgotten in production
- File: `src-tauri/src/agents/state.rs:285-297` and `:302`.
- Scenario: `forget_session` has no production caller (only tests), so `codex_thread_runners` keeps one runner per Codex session until exit. Each runner holds an `AppHandle` clone. The cost is a few bytes per session. The other per-session maps share this leak.
- Fix: none for this change. Optionally also remove the runner in `mark_dead_if`.

### 5. nit: OtherThread copy claims a git mismatch it cannot prove
- File: `src-tauri/src/agents/codex/thread_watch.rs:62-67`.
- Scenario: `/new` or `/fork` in the same worktree gives `OtherThread` with no cwd. The git panel is then still correct, yet the notice says it shows the wrong place.
- Fix: keep the cwd for `OtherThread`, and use the copy "otra conversación" alone when the cwd is inside the worktree.

### 6. nit: Tail scan copies the carry on every chunk
- File: `src-tauri/src/agents/codex/thread_watch.rs:100-125`.
- Scenario: one very long line makes `buf.extend_from_slice(&carry)` copy up to 8 MiB per chunk, so up to roughly 128 MiB of copying. It runs on a blocking thread, so impact is low.
- Fix: keep as is, or collect chunks in a `VecDeque` and join once.

### 7. nit: WHAT comments
- `thread_watch.rs:98` ("The unfinished first line of everything read so far...") and `thread_watch.rs:127` (doc on `last_turn_cwd`) restate the code. Remove both.

### 8. nit: Tasks 4.3-4.5 are correctly unchecked
- `tasks.md` marks 1.1-4.2 `[x]`. The code backs each of them. Walks 4.3-4.5 stay open and gate on the FRI-635 walk.

## Frontend review

Checked: palette, icon, spacing, `role="alert"` and `shrink-0` match `CodexHookNotice` (class order differs only). Mount order under `CodexHookNotice` is right. The notice has no focusable element, so it cannot steal focus. Voseo grep is clean. Entries prune at permanent close through `sessionScopedMapAtom`, and the active-session derivation hides other sessions' state.

### 1. important: Long cwd can overflow the notice
- File: `src/components/session/CodexThreadNotice.tsx:18-20`.
- Scenario: the `outside_worktree` copy embeds an unbroken path in a `flex-1` span. A deep checkout path pushes the box wider than the pane, or clips it.
- Fix: add `min-w-0 break-words` to the span, and wrap the path in `<code className="rounded bg-yellow-500/20 px-1 font-mono text-[10px] break-all">` like the `/hooks` snippet in `CodexHookNotice.tsx:35`.

### 2. nit: Announcement repeats on every session switch
- File: `src/components/session/CodexThreadNotice.tsx:12`.
- Scenario: the element mounts when the user returns to a session with an active notice, so screen readers announce it again. `CodexHookNotice` behaves the same, so this matches the existing pattern. Changes in text inside one mounted element are announced correctly.
- Fix: none needed. Optionally use `role="status"` for the persistent `other_thread` case.

### 3. nit: `other_thread` copy is long
- File: `src/components/session/CodexThreadNotice.tsx:19`.
- Scenario: three sentences and 190 characters read as a wall of text in a one-line banner. The grammar is neutral Spanish with no voseo.
- Fix: shorten to "Codex cambió a otra conversación. Git sigue mostrando el worktree de esta sesión. Vuelve a la original en Codex." Update the test strings in `codexThreadNotice.test.ts` too.

### 4. nit: Unrelated signature change in `hooks.ts`
- File: `src/stores/hooks.ts:7` and `:107`.
- Scenario: `setupHookListeners(store = appStore)` and the new `appStore` import exist only to serve tests. This breaks the "every changed line traces to the request" rule. It adds a module edge from `hooks.ts` to `jotaiStore`.
- Fix: pass `appStore` from the test and drop the default and the import.

### 5. nit: Dead `session.agent_id` precedence is duplicated
- File: `src/stores/agent.ts:68`.
- Scenario: the agent lookup copies the logic in `codexHookNoticeVisibleAtom`. Two places must change together if the source changes.
- Fix: extract an `activeAgentIdAtom` and use it in both atoms.

### Resolution

Adversarial:
- #1 fixed: `parse_session_meta` marks a root only for a user thread (no `parent_thread_id`, `source` absent or a string, `thread_source` absent or `user`); `working_thread` already reuses it (FRI-635 commit).
- #2 fixed: a clear report of an unresolved agent now also returns `ResetOk`, so the backend resets together with the frontend clear.
- #3 fixed: a per-session epoch (own map, bumped by reset, `mark_dead` and a matching `mark_dead_if`) and `set_codex_thread_state_at`, which compares and stores under one lock, drop a probe that started before a reset or teardown.
- #4 accepted: `forget_session` has no production caller and every per-session map shares the leak; out of scope here.
- #5 fixed through the shorter `other_thread` copy, which no longer claims a git mismatch.
- #6 kept: the carry copy runs on a blocking thread and the cost is bounded.
- #7 fixed: both WHAT comments removed.
- #8 no action: walks 4.3-4.5 stay open.

Frontend:
- #1 fixed: the text span has `min-w-0 break-words` and the cwd sits in a `<code>` styled like the `/hooks` snippet.
- #2 accepted: re-announcing on return matches `CodexHookNotice`.
- #3 fixed with the copy "Codex cambió a otra conversación. Vuelve a la original; el aviso desaparece con tu próximo turno en ella."
- #4 fixed: the test-only `store = appStore` default and its import are gone from `setupHookListeners`.
- #5 fixed: one `activeAgentIdAtom` serves both notice atoms.

Also: the FRI-635 "rollout not held" line logs at info once per path and at debug afterwards.
