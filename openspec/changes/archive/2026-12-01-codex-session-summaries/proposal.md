Linear: FRI-637

## Why

`get_session` returns no summary for Codex sessions. FRI-635 turned it off on purpose: the summarizer feeds the raw transcript tail to the model, and a Codex rollout tail is mostly token counts, encrypted reasoning and tool output. Codex sessions now stay in the session directory after they close, so an agent that asks about one gets no recap.

## What Changes

- The summarizer gets a Codex path. It reads a bounded tail of the rollout, keeps only the user and assistant message text plus the names of the tools used, and sends that condensed text to the backend.
- Context that Codex injects as user messages (environment context, AGENTS.md instructions and other tagged blocks) and developer or system messages are dropped.
- `get_session` starts summary generation for a dirty Codex session again, with the same debounce, single-flight and concurrency guards as Claude Code.
- Claude Code summaries keep the raw tail read.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-directory`: a Codex session with a marker is summarized from its rollout instead of never being summarized.
- `session-summary`: adds the Codex rollout input (what the summarizer keeps and drops, and its read bound).

## Impact

- `src-tauri/src/mcp/summary/mod.rs`: a transcript format input and a pure rollout extractor.
- `src-tauri/src/mcp/summary/runner.rs`: carries the format to the summarizer.
- `src-tauri/src/mcp/directory.rs`: removes the Codex skip and passes the format.
- Tests: extractor fixtures, and the FRI-635 directory test that asserted no Codex summary flips to assert generation starts.
- No schema change, no new dependency, no UI change.
