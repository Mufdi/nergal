## Context

The summarizer (`mcp::summary::summarize_transcript`) reads the last 48,000 bytes of a transcript and sends them raw to the backend. FRI-635 made Codex sessions keep a marker that points at their rollout, but turned summaries off for them because the raw rollout tail is mostly noise.

The rollout format comes from openai/codex `rust-v0.172.0`: `codex-rs/rollout/src/policy.rs` always persists `ResponseItem::Message`, `FunctionCall`, `CustomToolCall`, `LocalShellCall`, `Reasoning` and tool outputs. It persists `EventMsg::UserMessage` and `AgentMessage` only for threads in the legacy history mode. `ResponseItem` is serde-tagged by `type` in snake case (`codex-rs/protocol/src/models.rs`); `Message` has `role` and `content: [{type: input_text | output_text, text}]`. Codex injects context as user messages wrapped in tags (`<environment_context>`, `<user_instructions>`, `<skills_instructions>` and others in `codex-rs/protocol/src/protocol.rs`) and as an `# AGENTS.md instructions` block.

## Goals / Non-Goals

**Goals:**
- Codex sessions get a summary from their real conversation.
- Claude Code summaries stay byte-for-byte the same.

**Non-Goals:**
- Summaries for OpenCode or Pi (frozen agents).
- Including tool arguments or outputs in the summary input.
- Changing the backends, the debounce, or the marker logic.

## Decisions

### D1. Read `response_item` messages, not `event_msg` messages

- Chosen: `response_item` with `payload.type == "message"`. It is persisted for every history mode.
- Alternative: `event_msg` `user_message` / `agent_message`. They hold clean text without injected context, but new paginated threads no longer persist them, so the summary would go empty on current Codex.
- Cost of the choice: injected context arrives as user messages, so D3 filters it.

### D2. A format input chosen by the caller, not sniffed from the file

- Chosen: a `TranscriptFormat` value (`ClaudeCode` or `CodexRollout`; `ClaudeCode` is the raw-tail input of every non-Codex agent, kept under its original name) that `describe_session` derives from the session's `agent_id` and passes through `maybe_spawn` to `summarize_transcript`.
- Alternative: detect the format from the first lines. The tail may not contain `session_meta`, and a mis-detection would silently change Claude Code input.
- Alternative: pass the `agent_id` string down. A closed enum keeps the match exhaustive.

### D3. Drop injected context by shape

- Chosen: drop a user text part when its trimmed text is a whole `<tag>…</tag>` block with a lowercase snake-case tag, or starts with `# AGENTS.md instructions`. This covers every tag Codex defines today and new ones that follow the same shape.
- Alternative: a fixed list of tag names. It breaks silently when Codex adds a tag.
- Risk: a user who types a message that is only one tagged block loses it from the summary. That is rare and harmless.

### D4. Bounded read, then trim the condensed text

- Chosen: seek to the last 2 MiB of the rollout, extract, then keep the last 48,000 bytes of the condensed text on a line boundary. Tool outputs can be up to 64 KiB each, so a 48,000-byte raw window could hold no message at all.
- Alternative: stream the whole file. Rollouts of long sessions reach hundreds of MB; the bound keeps memory and time fixed.

## Risks / Trade-offs

- [The rollout schema is internal to Codex] → fixture tests pin the shapes, and the Codex release sweep watches `models.rs` changes.
- [A long tool-heavy tail can still hold no message in 2 MiB] → the extractor returns empty when no user or assistant line survives, so the summary is skipped and the next read after the turn ends retries.
- [Spec delta shape] → the session-directory delta uses REMOVED plus ADDED with a new name, because `openspec validate` refuses a MODIFIED block that drops the old scenario "A Codex session is never summarized".

## Revision 1: iprev round 1

- The 48,000-byte trim reuses `read_tail_from` over the condensed bytes, so a multibyte cut cannot panic (a panic in the detached task would leave the session's single-flight slot taken until restart).
- A tail with tool names but no user or assistant text counts as empty.
- A pure `summary_input(path, format)` seam lets tests compare the Claude Code input with `read_tail`.
- The Codex read runs in `spawn_blocking` and skips lines without `"response_item"` before parsing.
