## Context

Nergal creates a session row with a name, then spawns the agent when the pane mounts. Today the agent never learns that name. The user runs `/rename` by hand. The sidebar rename already sends `/rename` to a live session.

Claude Code 2.1.334 accepts `-n, --name <name>`. Codex (0.172 and the installed 0.173) has no name flag. The spawn path re-reads the session row at launch (`start_claude_session`), so it can read the current name for both fresh and resume launches.

## Goals / Non-Goals

**Goals:**
- Claude Code starts with the session name on every launch, fresh and resume.
- Codex gets the name after its first completed turn, without corrupting what the user is typing.
- The rename logic sits in pure Rust that unit tests can drive.

**Non-Goals:**
- No change to the sidebar manual rename for Claude Code and Pi. Codex changes: see "Manual rename for Codex uses the same path".
- No Codex rename when hooks are untrusted.
- No rename for Pi, OpenCode, Windows or macOS. They stay frozen.
- No Rust-to-frontend event, no new Tauri command.
- No database migration for the launch rename itself; the pending-rename persistence adds one (see "Pending rename survives in the database").

## Decisions

### 1. Claude Code: single `--name=<name>` arg, name read at spawn time

`SpawnContext` gains `session_name: Option<&str>`. The PTY layer fills it from the session row it already reads for `launch_options`. A pure helper `cc_name_args(name) -> Vec<String>` builds `["--name=<clean name>"]` or an empty vec. The adapter appends it right after `cc_resume_args`, so existing "args start with `--resume <id>`" scenarios stay true. The prompt separator `--` is added later by the PTY layer, so the flag precedes it.

Why one arg: a code review found that Claude Code 2.1.334 consumes the next argv as the value of `--name` without condition (`claude --name --version` took `--version` as the name). The two-arg form therefore works today, but only because of a parser detail no test pins. The single-arg form removes that dependence. It also keeps the raw name from starting a shell word, so the zsh `=word` expansion cannot fire. The orchestrator settled this form; the earlier two-arg wording came from the planning brief, not from the user.

Alternatives:
- `--name <name>` as two args: rejected for the two reasons above.
- Read the name in the frontend and pass it to `start_claude_session`: rejected. A rename while the session was dead would race the pane mount. The database row is the single source of truth.

Cleaning: remove every `char::is_control`, then trim. An empty result adds no flag. No length cap: the sidebar does not cap, and the value is one argv element.

### 2. Quoting: invert `posix_maybe_quote` to a whitelist

The current blacklist misses `* ? [ ] ~ # { } !`, and a review also found zsh `=word` expansion and `^` under `EXTENDED_GLOB`. A longer blacklist keeps losing to the next shell feature.

Decision: an argument passes unquoted only when it is non-empty, every character is in `[A-Za-z0-9_./:@%+,=-]`, and the first character is neither `=` nor `~`. The empty string is quoted as `''`. Everything else gets single quotes. The args Nergal emits today (`--resume`, UUIDs, `--permission-mode`, `workspace-write`, paths without spaces) stay unquoted, so existing tests keep their expectations. Tests pin this.

Alternatives:
- Always `posix_quote` the name arg: needs a per-arg marker, but `SpawnSpec.args` is a plain `Vec<String>`.
- Longer blacklist: rejected as above.

PowerShell and cmd quoters stay unchanged: those platforms are frozen.

### 3. Codex: the rename is a delivery item of the existing idle-delivery machinery

User decision (2026-12-02, see Revision 1): the Codex launch rename goes through the delivery code that already wakes idle Codex sessions for cross-session messages (`mcp/delivery.rs`). It adds no new write path and no new lock.

State, in two small lock-free maps (`DashMap`, the same type `AgentRuntimeState` already uses):
- `AgentRuntimeState.launch_renames: DashMap<session_id, LaunchRename>`. `LaunchRename { pty_id, turn_completed }`. Presence means "armed". Methods: `arm(pty_id)`, `note_stop(live_pty)` (sets `turn_completed` only when `live_pty == pty_id`; this compares with the session's current PTY, not the PTY that emitted the `Stop`), `eligible(live_pty) -> bool` (`turn_completed` and `live_pty == pty_id`). `disarm(session_id)` removes the entry.
- `PtyManager.draft_clean: DashMap<session_id, bool>`. Absent means clean. A pure `InputKind { Submit, Edit, Ignore }` updates it.

`SessionDelivery` (trait, `mcp/delivery.rs`) gains one defaulted method `draft_clean(&self, session_id) -> bool` (default `true`; `AppBridge` reads the `PtyManager` map; `MockDelivery` gets a setter). This reuses the trait's existing test seam instead of inventing one.

New function `delivery::drain_launch_rename(db, delivery, agents, session_id) -> usize`, a sibling of `drain_idle`. In order:
1. Return 0 unless `agents.launch_renames` has an entry that is `eligible(agents.live_pty(session_id))`. This keeps every non-Codex and every non-armed session off the path.
2. Return 0 unless `delivery.ready_for_wake(session_id)` and `delivery.draft_clean(session_id)`.
3. `try_mark_in_flight(session_id)`; return 0 if it fails. This is the same marker `drain_idle` and `drain_worktree_outcomes` use, so the rename cannot overlap a message wake, a worktree-outcome wake, or a wake whose submit is still pending. This answers round 2 finding 1 with no extra check.
4. Read the session name from the DB, build the text `/rename <clean name>` (pure `rename_text`, sanitized with `sanitize_for_pty`). When there is no name, disarm, clear the marker, return 0.
5. `delivery.wake_idle(session_id, text, on_settled)`. `wake_idle` pastes its `note` verbatim and submits after a settle, so no new "raw command" kind is needed: the cross-session wrapper text is built by `drain_idle`, not by `wake_idle`. On a paste error: clear the marker, return 0, gate stays armed.
6. `on_settled`: on a confirmed submit, `disarm` first (`DashMap::remove` cannot fail, so it leaks nothing), then clear the marker, so no other drain can see an eligible entry after the marker frees (sent at most once). On a failed submit, clear the marker only. On a failed submit, leave it armed; the next `Stop` retries. This is the semantics cross-session already has for messages.

Where it runs: the `Stop` branch of `process_event` calls `agents.launch_renames.note_stop(...)` and then, after `drain_idle` and `drain_worktree_outcomes`, calls `drain_launch_rename`. It is not added to the readiness poll: a deferred rename waits for the next `Stop`, which is the settled behaviour. Because the call comes from the `Stop` handler only, a pre-first-`Stop` paste is impossible: `turn_completed` is false until the first `Stop` of the launch.

Paste shape: the rename is a bracketed paste plus a submit after a 250 ms settle, identical to the cross-session wake that already works on idle Codex sessions. The sidebar's raw write is not used here.

Classifying input (pure, in `pty.rs`; each call updates `draft_clean`):
- `terminal_input`: `classify_key(code, shift, ctrl, alt, meta)`. Bare `Enter`/`NumpadEnter` is `Submit`. Shift+Enter writes `\n` into the draft, so it is `Edit`. Lone `ShiftLeft/Right`, `ControlLeft/Right`, `AltLeft/Right`, `MetaLeft/Right`, `CapsLock` are `Ignore`. Everything else is `Edit`.
- `terminal_paste`: `Edit`.
- `terminal_scroll` on the alt screen (the wheel becomes arrow keys, so Up can recall history): `Edit`.
- `terminal_mouse_button`: `Edit` only for `press`, and only when the terminal has mouse reporting on (`TerminalSession::is_mouse_grabbed()`, `terminal/session.rs:884`, exposed as `pub`), because otherwise wezterm writes nothing.
- `write_session_data`, `submit_to_session`: `classify_bytes(&[u8])`: empty is `Ignore`, last byte `\r` is `Submit`, else `Edit`.
- `paste_to_session`: `Edit`. The wake's own paste marks the draft dirty and its submit marks it clean, which is consistent.

Conservative failures are intended: Ctrl+C, Esc, history recall and Tab completion count as `Edit`, so the rename waits for the next Enter and `Stop`.

Testability: no test needs `tauri::test`. Each command whose body needs only `&PtyManager` gets a `*_inner(&PtyManager, ...)` function that the command calls (`terminal_paste_inner`, `terminal_scroll_inner`, `terminal_mouse_button_inner`, and for `terminal_input` an `_inner` that holds the non-aux part). `rename_session` gets `rename_session_inner(&Database, &AgentRuntimeState, ...)`. The drain is tested with `MockDelivery` (`mcp/delivery.rs` `test_support`) and a plain `AgentRuntimeState`. Input wiring is tested with the captured-writer harness (`pty_deliver_prompt_tests.rs`). If one `_inner` extraction is more than a mechanical move, test the `note_*` entry point and leave that call to review.

#### Disarm on manual rename

The backend `rename_session` command calls `launch_renames.disarm(session_id)`. Without it the manual `/rename` would leave the rename armed, and the first `Stop` would send a duplicate.

```mermaid
stateDiagram-v2
    [*] --> Armed: fresh Codex launch (pty_id stored)
    Armed --> Armed: Stop of the live PTY sets turn_completed
    Armed --> Armed: Stop and (not completed, draft dirty, not ready, marker taken, stale pty)
    Armed --> InFlight: Stop and eligible (marker taken, paste)
    InFlight --> Sent: submit confirmed (disarm)
    InFlight --> Armed: submit failed (retry at next Stop)
    Armed --> Disarmed: rename_session or PTY teardown
    Sent --> [*]
    Disarmed --> [*]
    [*] --> Idle: resume launch without a pending flag (not armed)
    [*] --> Armed: resume launch with the DB flag pending
```

### 4. Arm on a fresh request, or on a resume with a pending rename

The arm happens in `start_claude_session` when the agent is Codex and either (a) the frontend sent `resume: None` and the resolved `resume_owned` is also `None`, or (b) the session's DB flag `codex_rename_pending` is set and `resume_owned` resolved to a thread id (revised, FRI-642 walk: a rename of a dead session must reach the Codex thread on its next open). A resume request that falls back to a fresh launch does not arm. `arm` stores the launch's `pty_id` and replaces any older entry, so a relaunch re-arms. Closing the PTY removes the entry and the draft flag.

#### Manual rename for Codex uses the same path

User spike (2026-12-02): in Codex, `/rename prueba` that lands in the composer and is then submitted with a separate Enter renames the thread. The sidebar's raw write of `/rename <name>\r` does not: Codex treats the fast write as a paste and leaves the text in the composer. So the manual rename for Codex cannot stay a raw write.

Decision: a shared helper `deliver_rename(db, delivery, agents, session_id)` does steps 2 to 6 of the launch rename (ready, draft clean, in-flight marker, name from DB, `wake_idle`). `drain_launch_rename` calls it after its eligibility check. The backend `rename_session` calls it for a live Codex session after the DB write and the disarm. When a guard fails, the manual rename is not dropped: `rename_session` re-arms the entry (`arm` with the live `pty_id`, `turn_completed = true`), which replaces any pending launch rename. The next `Stop` makes it eligible and `drain_launch_rename` delivers it with the current DB name. A name equal to the default `New session` is never sent, the same rule as Claude Code. A settle callback disarms the entry only if it is still the one it delivered (nonce), so a manual rename armed during the 250 ms settle survives. The frontend `renameCommandFor` returns `null` for `codex` so it no longer writes the raw text. Claude Code (`/rename`) and Pi (`/name`) keep their raw write; Claude Code accepts it.

Alternative: keep the raw write and add a separate `\r` from the frontend after a delay. Rejected: it duplicates the settle logic in the frontend and skips the readiness and in-flight guards.

### Pending rename survives in the database

Walk result: renaming a Codex session that is not live changed only Nergal's name. `codex resume` has no name flag, so the `/rename` has to be delivered after the first completed turn of the resumed session, through the same delivery path as the fresh launch.

User decision: persist the pending rename in a new column, `sessions.codex_rename_pending INTEGER NOT NULL DEFAULT 0` (migration 035). It is a separate flag, not a field of `Session`, accessed by `Database::set_codex_rename_pending` and `Database::codex_rename_pending`.

- Set: `rename_session_inner` on every Codex rename, live or not. A live rename that delivers cleanly has the flag cleared by the settle, so the effect matches marking only the blocked ones, and a Nergal restart keeps whatever is still pending.
- Read: at launch, `should_arm_rename_pending(is_codex, resume_requested, resume_resolved, pending)`, which arms a resume only when `resume_resolved` is a real stored Codex thread id. The `continue` sentinel (`codex resume --last`, produced when no thread id is stored) never arms and the flag is kept, so a later resume with a real id delivers it.
- Clear: the settle callback of `deliver_rename`, on a confirmed submit, once no newer pending entry exists (a manual rename armed during the settle keeps the flag). A failed submit, a blocked drain and a PTY teardown keep it.
- A later manual rename while pending keeps it pending; the name is read from the row at send time, so the latest name wins.
- Claude Code never sets it.

Alternatives: in-memory only (lost on restart, rejected by the user); writing the title into the Codex rollout file (rewrites another tool's data, rejected).

## Risks / Trade-offs

- A pending flag on a session that never reaches a completed turn stays pending; accepted, it is delivered at the first completed turn of any later launch.
- Resume without a stored thread id (the `continue` sentinel, `resume --last`) with the flag set: it stays unarmed and the flag is kept, because `--last` may pick another session's thread in the same cwd. A resume by picker (`resume_pick`) resolves to a real id and arms. The fresh branch (a) requires that no resume was requested.
- A name that cleans to nothing or to the default name clears the flag in `deliver_rename`, so no dead state remains.

- A `Stop` may also fire for an aborted turn (Esc). The rename can then land after an interrupted first turn. The draft and readiness guards still hold. Unverified; the walk checks it.
- The `Stop` hook is acknowledged before the handler runs, so Codex may already be starting a queued follow-up when the rename is pasted. Codex 0.173 contains the rejection text "is disabled while a task is in progress". `ready_for_wake` cannot see Codex's internal state, so a rejected rename is not detectable: the submit is confirmed, the entry is disarmed, and the rename is lost. Accepted limit; not walked (see "Not walked"). The same exposure exists for cross-session wakes today.
- A keystroke between the eligibility checks and the paste, or inside the 250 ms settle, can mix with the rename. This residual window is the same one the cross-session wake already accepts. The draft guard narrows it but cannot close it.
- The empty-draft test is an approximation. History recall, Ctrl+C, Esc and Tab completion count as `Edit`, so the rename waits.
- Enter that answers a Codex approval overlay is consumed by the overlay, not the composer, so text typed ahead (`abc`) stays in the composer while the draft reads clean. The rename would then send behind that text. Codex installs no permission hook, so no signal exists. Accepted limit; not walked (see "Not walked").
- Enter that accepts a completion popup (the `@` file mention or slash popup) completes text without submitting, yet reads as a clean draft. The rename could land on that text. Accepted limit; not walked (see "Not walked").
- Codex may treat the pasted `/rename x` differently from a typed one. Task group 0 is a manual spike the user runs BEFORE the Codex groups are built. If it fails, the path goes back to the user.
- The whitelist quoter changes the rendered command for any arg outside `[A-Za-z0-9_./:@%+,=-]`. Existing launch-command tests catch a regression; new tests pin that today's args stay unquoted.
- `--resume` with no id (`resume_pick`) is followed by `--name=x`. Claude Code's optional `--resume [value]` must not consume it; the `=` form starts with `-`, so it should not, but a test and a walk step pin it. Claude Code behavior of `--name` together with `--resume <id>` is unverified: it may override or keep the stored title. Nergal's database stays the source of truth. The walk checks the visible title after a resume.
- Stale `Stop` protection is weaker than it looks: `note_launch_stop` compares with the session's CURRENT PTY (`live_pty`), and `mark_live` runs before the spawn, so any `Stop` handled after the arm passes. The real protection is the disarm in `kill_session_pty_inner` plus the arm-after-spawn order (over 200 ms between kill and arm, `pty.rs:1659-1662`). Not exploitable in realistic use; accepted.
- Refuted (2026-12-02, Claude Code 2.1.334): a `claude --name=x` launch with no prompt writes no transcript file, so a never-prompted session still resolves to a fresh launch and the `--resume` stub concern does not apply.
- Claude Code releases without `--name` would die on the unknown option. The adapter probes `claude --help` once per app run (in `detect`) and passes the flag only when the probe found it; unknown means no flag.
- The name is not passed for `resume_pick` (the picked conversation may belong to another session) nor when it equals the generic default `New session` (it would hide Claude Code's own generated title).
- If Codex does not trust Nergal's hooks, no `Stop` arrives and nothing happens. Walk-only.

## Spike result (task 0.1, done 2026-12-02)

The user ran the spike. A pasted `/rename prueba` followed by a SEPARATE Enter renames the Codex thread, so the paste plus settled submit of `wake_idle` is valid. The same spike showed that one raw write of `/rename <name>\r` does not submit. FRI-652 (codex-hooks-install) will install the Codex hooks, so the `Stop` hook will arrive for the launch rename.

## Revision 1: redesign through the existing delivery machinery

Round 1 of the independent review (REVISE) found two races in the first design, a single raw write on the `Stop` path: it could overlap another paste in the same idle transition, and a settled paste left a window for the user's typing. Round 2 (REVISE) found more races in the fixed design: the rename write could follow a worktree-outcome paste in the same `Stop` (the readiness check does not look at the in-flight marker), the gate check and the write were not atomic, and the Codex paste-burst behavior of a single raw write was unverified. Two rounds of new races in the same mechanism meant the mechanism was wrong: a second, parallel write path next to the delivery code keeps needing the delivery code's guarantees one at a time.

Decision (user, 2026-12-02): stop building a write path. The rename becomes a delivery item and goes through the existing idle-delivery machinery, which already has the one-paste-per-idle rule, the per-session in-flight marker, the settled submit, and retry-on-failure semantics, all exercised by cross-session messages to idle Codex sessions.

What changed:
- Removed: `RenameGate` with its own lock, the single raw `write_session_data` send, the pending `check`/consume sequence, and the helper in `hooks/server.rs` that wrote to the PTY.
- Added: `launch_renames` (lock-free map, `pty_id` and `turn_completed`), `draft_clean` on `SessionDelivery`, and `drain_launch_rename` in `mcp/delivery.rs`.
- Kept: `--name=<name>` for Claude Code, the whitelist quoter, the stale-`Stop` check by `pty_id`, `rename_session` disarming, scroll and mouse classification (mouse narrowed to press with reporting on), and the draft guard as one more eligibility condition.
- Corrected claims: the earlier text said `ready_for_wake` covers a queued Codex follow-up and that the readiness poll "sees the busy state". Neither is true. Exclusion between the rename and other wakes now comes from the shared in-flight marker, and the Codex busy-rejection is an accepted limit (Risks).

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- Old 8.7, a queued Codex follow-up (Tab) or Esc during the first turn: whether the rename is accepted, rejected as busy, or leaves the input clean.
- Old 8.8, accepting the `@src/ma` file popup with Enter during a turn: whether the rename lands on that text.
- Old 8.11, typing in the composer during a turn and approving a Codex approval overlay with Enter: what is sent.
- Codex hooks untrusted (old 8.9) has no walk row: it is closed by the unit test that the rename waits for the first Stop, not by a live check.
