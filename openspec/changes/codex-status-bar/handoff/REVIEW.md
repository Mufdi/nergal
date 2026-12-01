## Adversarial review

Scope: `rollout_tail.rs`, its status tests, the change artifacts, and the emit path to `StatusBar.tsx`. No important defects found. Nits below.

Checked and clean:
- Units: `resets_at` and `now` are both epoch seconds. `StatusBar.tsx:339,347` multiplies by 1000 for `Date`. Correct.
- Baseline formula matches the spec and the verified Codex source (`rollout_tail.rs:173-179`).
- No cross-source overwrite. The Codex tail is the only `AgentStatus` producer for a Codex session (`server.rs:1897`, `hooks.ts:376`). Claude Code uses `StatusLine` and its own session id.
- Whole-entry replace in `hooks.ts:376` is safe. `model`, `effort` and `session_started_at` live in `StatusAcc` and survive every emit.
- No `unwrap`/`expect` outside tests. No machine paths in the change directory. Added comments are WHY only.
- `rollout_tail_status_tests.rs` passes `rustfmt --check`.

### 1. nit: Expired window stays on screen while the session is idle
- `rollout_tail.rs:160`. The `resets_at <= now` check runs only when a record arrives.
- Scenario: the 5h window resets while Codex sits idle. The cell keeps the old percent and a past reset time until the next turn.
- The proposal's accepted risk names idle staleness, but not the past reset time.
- Fix: accept and note it, or have the frontend hide a cell whose `*_resets_at` is in the past.

### 2. nit: `used_percent` above 100 is not clamped
- `rollout_tail.rs:154,163`. The implementation notes say `used_percent` can exceed 100.
- Scenario: Codex writes 103.0. The cell shows `103%`, and `asciiBar` receives a value over 100.
- Fix: `pct: pct.clamp(0.0, 100.0)`, or confirm that `asciiBar` clamps.

### 3. nit: Spec-adjacent branches have no test
- `rollout_tail_status_tests.rs`. These behaviors are in the code but unpinned:
  - `limit_id` absent or `"CODEX"` (uppercase) applies the snapshot (`rollout_tail.rs:140-143`).
  - The 5% edges (285 and 315 minutes match, 284 does not), and the 7d edges.
  - A window with `resets_at` null or missing is kept (`:159-163`).
  - A window missing `used_percent` or `window_minutes` is skipped.
- Failure scenario: a refactor of `is_approx_window` or the `limit_id` match passes all tests.
- Fix: add four short tests, or one table test.

### 4. nit: Replay emits one event per historical record
- `rollout_tail.rs:253`. On resume the tail replays from offset 0 and sends one `AgentStatus` per old `token_count`.
- This predates the change. The final state is correct.
- Fix: none needed. Optionally coalesce the replay into one emit.

### 5. nit: Evidence wording
- `handoff/evidence.md` formats one file with `skip_children=true`. Task 6.2 asks for `cargo fmt --check`.
- I ran `rustfmt --check` on the status tests file: clean. Record that, or run `cargo fmt --check`.
- Task 6.4 (live `/status` walk) is correctly unchecked. The change must not close before it runs.

### Walk checklist for 6.4
- Compare context against Codex "context left" within 1 point.
- Check a resumed session: the 5h cell must be empty if its window ended before resume.
- Check an API-key session: cells stay empty.

### Resolution

Nits 2, 3 and 5 fixed (see evidence.md, Review fixes). Nit 1 accepted as a risk. Nit 4 is pre-existing behaviour and stays.
