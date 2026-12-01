# Implementation Plan: codex-status-bar

> Grounded in the current codebase, symbols verified 2026-11-30. Codex facts verified against `openai/codex` at tag `rust-v0.172.0`. Behaviour, not just symbol existence, verified for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

Nergal:

- `src-tauri/src/agents/codex/rollout_tail.rs:14-16`: the module doc claims Codex has one ~30-day window and that the 5h/7d cells stay absent. This is the stale claim to replace.
- `src-tauri/src/agents/codex/rollout_tail.rs:60-67`: `StatusAcc` holds `model`, `effort`, `context_window` and `total_tokens`. It has no rate-limit fields.
- `src-tauri/src/agents/codex/rollout_tail.rs:97-110`: the `token_count` arm starts with `payload.get("info")?`. A record with `info` missing returns `None` and emits nothing. With `info: null`, `.get` returns `Some(Value::Null)`, so the arm emits an unchanged status. Either way `rate_limits` is never read.
- `src-tauri/src/agents/codex/rollout_tail.rs:102-108`: the arm reads `info.total_token_usage.total_tokens`, the cumulative session total.
- `src-tauri/src/agents/codex/rollout_tail.rs:115-136`: `status()` divides the cumulative total by the window, and hard-codes `rate_5h_*` and `rate_7d_*` to `None` (l.128-131).
- `src-tauri/src/agents/codex/rollout_tail.rs:238-271`: `read_appended` feeds each complete line to `StatusAcc::ingest` (call at l.264) and forwards each returned event to the sink.
- `src-tauri/src/agents/codex/rollout_tail.rs:190-192`: a new tail always starts at offset 0. On resume (`codex resume <uuid>` reuses the same rollout, `openspec/specs/codex-adapter/spec.md`, "Session resume via UUID from rollout filename"), the tail replays every old `token_count` record. Old rate-limit windows can carry a `resets_at` that already passed.
- `src-tauri/src/agents/codex/rollout_tail.rs:274`: the unit-test module. `token_count_computes_context_pct` (l.441) and `model_persists_across_lines` (l.458) build `token_count` fixtures with only `total_token_usage`. Both encode the old cumulative rule and must change.
- `src-tauri/src/agents/codex/adapter.rs:294-296`: `start_event_pump` creates one tail, so one `StatusAcc`, per Nergal session id. State never crosses sessions.
- `src-tauri/src/hooks/events.rs:244-272`: `HookEvent::AgentStatus` already carries `rate_5h_pct: Option<f64>`, `rate_5h_resets_at: Option<u64>`, `rate_7d_pct: Option<f64>` and `rate_7d_resets_at: Option<u64>`.
- `src-tauri/src/hooks/server.rs:1897-1930`: the `AgentStatus` arm passes the four rate fields to `emit_agent_status` unchanged. `server.rs:2069` emits `agent:status-update`.
- `src/stores/hooks.ts:376-383`: the listener replaces the whole per-session entry in `agentStatusMapAtom` with each payload. Every emitted `AgentStatus` must therefore be a full snapshot. `StatusAcc` already works that way.
- `src/stores/workspace.ts:229-235`: `agentStatusMapAtom` is keyed by session id. `activeAgentStatusAtom` falls back to an all-null default for a session with no entry.
- `src/components/layout/StatusBar.tsx:152`: `ctxPct = Math.round(context_used_pct)`. `StatusBar.tsx:287`, `:334` and `:388` render the context gauge, the 5h cell and the 7d cell only when their value is non-null. No frontend change is needed.

Codex `rust-v0.172.0`:

- `codex-rs/rollout/src/policy.rs:135`: `EventMsg::TokenCount` is persisted to the rollout.
- `codex-rs/protocol/src/protocol.rs:2700-2703`: `TokenCountEvent { info: Option<TokenUsageInfo>, rate_limits: Option<RateLimitSnapshot> }`. Both keys serialize; a `None` becomes JSON `null`.
- `codex-rs/protocol/src/protocol.rs:2634-2644`: `TokenUsageInfo { total_token_usage, last_token_usage, last_usage_includes_reasoning?, model_context_window: Option<i64> }`.
- `codex-rs/protocol/src/protocol.rs:2599-2618`: `TokenUsage` fields are `i64`, including `total_tokens`.
- `codex-rs/protocol/src/protocol.rs:2706-2720`: `RateLimitSnapshot { limit_id: Option<String>, limit_name, normal_model_slug?, primary: Option<RateLimitWindow>, secondary: Option<RateLimitWindow>, credits, individual_limit, spend_control_reached, plan_type, rate_limit_reached_type }`.
- `codex-rs/protocol/src/protocol.rs:2749-2758`: `RateLimitWindow { used_percent: f64, window_minutes: Option<i64>, resets_at: Option<i64> }`. `used_percent` can exceed 100. `resets_at` is unix seconds.
- `codex-rs/protocol/src/protocol.rs:2776` and `:2810-2821`: `BASELINE_TOKENS = 12000`. `percent_of_context_window_remaining` subtracts the baseline from both the used tokens and the window.
- `codex-rs/tui/src/chatwidget/status_controls.rs:426-449`: the TUI "context used" is `100 − percent_of_context_window_remaining(last_token_usage)`. It uses `last_token_usage`, never `total_token_usage`.
- `codex-rs/tui/src/chatwidget/rate_limits.rs:109-146`: `get_limits_duration` labels a window "5h" or "weekly" when `window_minutes` is within ±5% of 300 or 10080 (`is_approximate_window`).
- `codex-rs/tui/src/chatwidget/status_surfaces.rs:792-807` and `:1159-1171`: the footer's 5h and weekly items read only the snapshot keyed `codex`, and pick windows by label, not by position.
- `codex-rs/core/src/state/session.rs:489-495`: Codex sets `limit_id = "codex"` when a snapshot arrives without one. Other limit ids are possible.
- `codex-rs/core/src/session/mod.rs:6072-6078`: every `token_count` carries the current `info` and the latest stored `rate_limits`. Once set, the stored snapshot stays set for the process.

## Execution order

Each step starts with its Red tests, as in `tasks.md`.

1. Context: `last_tokens` and the baseline rule in `status()`. Rewrite the two old fixtures.
2. Rate cells: first add the `now` parameter to `ingest` with no behavior change, then `RateCell`, the window classifier, and reading `rate_limits` in the `token_count` arm.
3. Independence: drop the early return on `info`.
4. Snapshot selection: `limit_id` filter, null `rate_limits`, expired windows.
5. Module doc.
6. Verification commands, then the walk.

## Plan

All work is in `src-tauri/src/agents/codex/rollout_tail.rs`.

### Tests (Red)

Add unit tests that call `StatusAcc::ingest` directly, following `turn_context_sets_model_and_effort` (l.422). Pass a fixed `now = 1764000000`. One test per spec scenario:

- context from `last_token_usage` (37000 / 112000, cumulative 500000) → `25.0`, window `112000`;
- context below the baseline (8000) → `0.0`;
- window 12000 with last 5000 → `context_used_pct` `None`, window `12000`;
- windows by length (primary 10080, secondary 300) → 5h `7.5` / `1764500000`, 7d `42.0` / `1764900000`;
- a `codex` record that sets the 5h cell, then a 43200-minute window → all four rate fields `None` (this also proves both cells reset before classifying);
- `rate_limits: null` after a populated record → four rate fields `None`, context kept;
- `limit_id: "codex_other"` after a `codex` record → `rate_5h_pct` stays `7.5`;
- `info: null` with a 300-minute window after a context record → rate fields set, context kept;
- no `info` key with a 10080-minute window → 7d fields set;
- a 300-minute window with `resets_at = 1763990000` and a 10080-minute window with `resets_at = 1764900000` → 5h `None`, 7d `42.0`.

Rewrite the fixtures of `token_count_computes_context_pct` (l.441) and `model_persists_across_lines` (l.458) to carry `last_token_usage`, as Codex always writes it. Use last 37000 / window 112000 → `25.0` for the first, and last 62000 / window 112000 → `50.0` for the second. The `now` parameter lands first, as a plumbing step with no behavior change (tasks 2.1). It updates `read_appended` and every existing `ingest(line)` call in the test module to `ingest(line, now)`, so the later Red tests fail on asserts, not on compilation.

### StatusAcc and ingest

- Replace `total_tokens` with `last_tokens: Option<u64>`.
- Add a small `RateCell { pct: f64, resets_at: Option<u64> }` and two fields: `rate_5h: Option<RateCell>` and `rate_7d: Option<RateCell>`.
- In the `token_count` arm, drop the `?` on `info`. When `info` is an object, update `context_window` from `model_context_window` and `last_tokens` from `last_token_usage.total_tokens`.
- Change the signature to `ingest(&mut self, line: &str, now: u64)`. `read_appended` computes `now` once per call from `SystemTime::now()` (epoch seconds, `0` on error, which only disables expiry) and passes it to each `ingest`.
- Then read `rate_limits`:
  - null or missing → set both cells to `None`;
  - an object whose `limit_id` is missing, null, or `codex` (case-insensitive) → reset both cells to `None`, then classify `primary` and `secondary` by `window_minutes`;
  - any other `limit_id` → leave both cells unchanged.
- The arm always returns `Some(self.status())`.
- Classification: a helper takes `window_minutes` and returns the 5h slot, the 7d slot, or none. It uses ±5% of `300` and of `10080`, as Codex does. A window with missing `used_percent` or `window_minutes` is skipped. A window with `resets_at <= now` is skipped. `resets_at` maps through `as_u64`, so a negative or missing value becomes `None`; a window without `resets_at` is kept.
- Name the numbers as constants: `FIVE_HOUR_MINUTES = 300`, `WEEK_MINUTES = 10080`, `CONTEXT_BASELINE_TOKENS = 12000`. The baseline constant gets one WHY comment: it mirrors Codex's `BASELINE_TOKENS` so the percentage matches the Codex TUI.

### status()

- `context_used_pct`: with `last_tokens = l` and `context_window = w`, when `w > 12000`, compute `((l − 12000).max(0) / (w − 12000) × 100).clamp(0, 100)`. Otherwise `None`.
- Fill `rate_5h_pct` / `rate_5h_resets_at` and `rate_7d_pct` / `rate_7d_resets_at` from the cells.
- Keep `prompt_cache: None` and `github_pr: None`.

### Module doc

Replace l.7-16. State that the tail reads `turn_context` (model, effort) and `token_count` (`info.last_token_usage` against `model_context_window` with Codex's baseline, and `rate_limits` windows mapped to the 5h and 7d cells by `window_minutes`). Remove the 30-day claim.

### Rules for the builder

- No `unwrap()` or `expect()` outside tests.
- Comments: WHY only. No comment that restates the next line.
- No cost field, no price table, no change to `events.rs`, `server.rs`, `workspace.ts` or `StatusBar.tsx`.

## Per-phase risk

- [Old tests break on the new context rule] → Rewrite their fixtures in the Red phase, so the failure is expected and visible.
- [A real 0.172 rollout differs from the source shape] → The walk compares the cells with Codex's own `/status` output on a live session.
- [Resume replays old records] → Expired windows are dropped by `resets_at <= now`. A window still inside its period after a replay is correct data.
- [Two windows classify into the same slot] → The second one overwrites the first. Codex does not send that today; no extra handling.
- [Rounding drift against Codex] → Codex rounds "remaining" first, Nergal rounds "used". The two can differ by 1 point at a .5 boundary. Accepted.
- [Rollback] → Revert the single file. The 5h and 7d cells return to empty for Codex.

## Verification

- `cd src-tauri && cargo test codex::rollout_tail`
- Full check from `CLAUDE.md`: `cd src-tauri && cargo clippy -- -D warnings && cargo test && cargo fmt --check && cd .. && npx tsc --noEmit`
- Walk: run a Codex session in Nergal, send two prompts, then run `/status` in Codex. The Nergal context gauge and the 5h and weekly cells match the Codex values.
