Read `implementation.md` before starting. All code tasks touch only `src-tauri/src/agents/codex/rollout_tail.rs`. Rate-limit tests pass a fixed `now = 1764000000`.

## 1. Context usage from the last token report

- [x] 1.1 Test (Red): add `StatusAcc::ingest` tests for "Context usage ignores the cumulative session total" (last 37000, total 500000, window 112000 → `context_used_pct = 25.0`, `context_window_size = 112000`), "Context below the baseline reads as zero" (last 8000, window 112000 → `0.0`) and "A window at or below the baseline gives no percentage" (last 5000, window 12000 → `None`, window `12000`). Rewrite `token_count_computes_context_pct` to last 37000 / window 112000 → `25.0`, and `model_persists_across_lines` to last 62000 / window 112000 → `50.0`. Run `cargo test codex::rollout_tail` and confirm the new and rewritten tests fail.
- [x] 1.2 Replace `StatusAcc.total_tokens` with `last_tokens`, read `info.last_token_usage.total_tokens`, and compute `context_used_pct` in `status()` with `CONTEXT_BASELINE_TOKENS = 12000` (absent when the window is 12 000 or less). Group 1 tests pass.

## 2. Rate limits by window length

- [x] 2.1 Plumbing, no behavior change: change `ingest` to `ingest(&mut self, line: &str, now: u64)`; `read_appended` computes `now` once per call from `SystemTime::now()` and passes it. Update every existing test call. Group 1 tests stay green.
- [x] 2.2 Test (Red): add "Windows are matched by length, not by position" (primary 10080 at 42.0 / 1764900000, secondary 300 at 7.5 / 1764500000 → 5h `7.5` / `1764500000`, 7d `42.0` / `1764900000`). Add "A window of another length is ignored": first ingest a `codex` record with a 300-minute window at 7.5 and assert `rate_5h_pct = 7.5`, then ingest primary 43200, secondary null, and assert the four rate fields are `None`. Both records carry an `info` object. Confirm they fail.
- [x] 2.3 Add `RateCell { pct, resets_at }`, the `rate_5h` and `rate_7d` fields, and a classifier using ±5% of `FIVE_HOUR_MINUTES = 300` and `WEEK_MINUTES = 10080`. In the `token_count` arm, when `rate_limits` is an object, reset both cells and classify `primary` and `secondary`; leave the cells untouched otherwise (group 4 defines null). Map `resets_at` through `as_u64`. Fill the four rate fields in `status()`. Group 2 tests pass.

## 3. Token report parts read independently

- [x] 3.1 Test (Red): add "A rate-limit-only record updates the rate cells and keeps the context" (context record at 37000 / 112000, then `info: null` with primary 300 at 12.0 / 1764500000 → 5h `12.0` / `1764500000`, context `25.0`, window `112000`) and "A record without an info key still emits the rate cells" (no `info` key, secondary 10080 at 42.0 / 1764900000 → 7d `42.0` / `1764900000`). Confirm the second fails.
- [x] 3.2 Remove the early return on `info` in the `token_count` arm. Update context fields only when `info` is an object. Read `rate_limits` on every record. The arm always returns `Some(self.status())`. Group 3 tests pass.

## 4. Only current codex rate-limit data

- [x] 4.1 Test (Red): add "Null rate_limits leaves the rate cells empty" (populated 5h 7.5 and 7d 42.0, then `rate_limits: null` with context 37000 / 112000 → four rate fields `None`, context `25.0`), "A non-codex limit snapshot keeps the codex values" (`limit_id: "codex_other"` at 90.0 after a `codex` record at 7.5 → stays `7.5`) and "A window whose reset already passed is absent" (primary 300 at 80.0 / 1763990000, secondary 10080 at 42.0 / 1764900000 → 5h `None`, 7d `42.0` / `1764900000`). Confirm they fail.
- [x] 4.2 Apply a snapshot only when `limit_id` is missing, null or `codex` (case-insensitive). Clear both cells when `rate_limits` is null or missing. Leave the cells unchanged for any other `limit_id`. Skip a window whose `resets_at` is at or before `now`. Group 4 tests pass.

## 5. Module doc

- [x] 5.1 Rewrite the module doc (lines 7-16): the tail reads `info.last_token_usage` against `model_context_window` with the Codex baseline, and maps `rate_limits` windows to the 5h and 7d cells by `window_minutes`. Remove the single 30-day limit claim.

## 6. Verification

- [x] 6.1 `cd src-tauri && cargo test codex::rollout_tail` passes.
- [x] 6.2 Full check passes: `cd src-tauri && cargo clippy -- -D warnings && cargo test && cargo fmt --check && cd .. && npx tsc --noEmit`.
- [x] 6.3 Audit added comments with `git diff -U0 main -- src-tauri | grep -nE '^\+\s*(//|/\*|\*)'`. Only WHY comments remain.
- [x] 6.4 Walk: open a Codex session in Nergal with a ChatGPT login and send two prompts. Run `/status` in Codex. The Nergal context gauge equals 100 minus Codex's "context left", within 1 point. The 5h and weekly cells equal 100 minus Codex's "5h limit" and "Weekly limit" left values, and the reset times match.
