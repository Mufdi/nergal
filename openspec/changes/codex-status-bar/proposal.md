Linear: FRI-634

## Why

Codex sessions show a wrong context percentage and no rate limits in the Nergal status bar. The rollout tail divides the cumulative session tokens by the context window, so long sessions over-report. It also hard-codes the 5h and weekly cells to empty, based on a stale belief that Codex has one 30-day limit.

## What Changes

- The Codex rollout tail computes context usage from `last_token_usage`, the live context size, with the same baseline rule the Codex TUI uses.
- The tail reads `rate_limits` from each `token_count` record and fills the existing 5h and 7d cells.
- The tail picks the 5h and 7d window by `window_minutes`, not by the `primary`/`secondary` position.
- The tail reads `info` and `rate_limits` independently. A record with `info: null` still updates the rate-limit cells.
- When `rate_limits` is null (API-key auth), the 5h and 7d cells stay empty.
- A window whose reset time already passed stays empty. This covers a resumed session that replays an old rollout.
- The module doc stops claiming that Codex has a single 30-day limit.
- No cost cell for Codex. No price table. No MCP statusline provider. No change to the Codex config.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `codex-adapter`: adds a requirement for the status bar data that the rollout tail derives from `token_count` records.

## Impact

- Code: `src-tauri/src/agents/codex/rollout_tail.rs` only (parser, accumulator, module doc, unit tests).
- No change to `HookEvent::AgentStatus`, the `agent:status-update` payload, `src/stores/workspace.ts` or `StatusBar.tsx`. The 5h and 7d fields already exist end to end and render when non-null.
- No new dependency, migration or config key.
- Rollback: revert the one file. The cells return to empty for Codex.

## Accepted risks

- The rollout schema is internal to Codex. A field rename blanks the cells silently. Fixture tests pin the 0.172 shape, and the periodic Codex release sweep catches renames.
- Rate limits refresh only when Codex writes a `token_count` record. An idle session keeps its last values until the next turn.
- The context tooltip shows `window × percent` as a token estimate. With the baseline rule, that estimate understates the raw last-turn size by up to about 12 000 tokens. The percentage itself matches Codex.
