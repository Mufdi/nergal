---
type: review
feature: codex-session-summaries
reviewer: adversarial
reviewed_at: 2026-12-01T00:00:00Z
verdict: PASS_WITH_NOTES
---

# Review — codex-session-summaries

> Rules: review only the diff and the artifacts named below. Skip anything a gate or CI already enforces (types, lint, formatting, test pass/fail). Tag every finding with its pass and its severity. **Important** = would ship a defect, a vulnerability, or a divergence from spec/plan. **Nit** = everything else; **max 5 nits**, drop the rest.

## Diff scope

- Files changed: 15 · LOC: +845 / -25 (`git diff 1dcd0a4b..HEAD`)
- Code: `src-tauri/src/mcp/summary/mod.rs`, `src-tauri/src/mcp/summary/runner.rs`, `src-tauri/src/mcp/directory.rs`, plus tests in `codex_input_tests.rs` and `directory_codex_tests.rs`.

## Pass 1 — Bugs

No Important findings.

Checked and holding:

- Claude Code input is byte-for-byte unchanged. The `ClaudeCode` arm calls the same `read_tail(path, 48_000)` (`src-tauri/src/mcp/summary/mod.rs:198-202`). `summarize_transcript` hands that string to the backend untouched (`mod.rs:101`, `mod.rs:119`). Only the thread that runs the read changed.
- The 2 MiB read seeks from a length taken once (`mod.rs:205-213`). Memory stays bounded at about 2 MiB plus the parsed lines.
- The 48,000-byte trim goes through `read_tail_from` over a `Cursor` (`mod.rs:216-221`). A multibyte cut cannot panic. The multibyte test really cuts mid-character (offset 64,014 lands on a continuation byte of "ñ").
- The empty-input bail runs before the backend match (`mod.rs:79-81`). Tool-name-only tails return an empty string (`mod.rs:268-272`).
- `spawn_blocking` turns a panic in the reader into a `JoinError` (`mod.rs:76-78`). `run_generation` then returns normally, so `in_flight().remove` still runs (`runner.rs:126`). No slot leak.
- `is_injected_context` slices at the index `find('>')` returns, which is a char boundary (`mod.rs:292-295`). No panic path.
- OpenCode and Pi sessions keep the raw tail, as before (`src-tauri/src/mcp/directory.rs:217-221`).

Nits:

- [Nit] `src-tauri/src/mcp/summary/mod.rs:258` — Codex wraps pasted images in two text parts. The open part is `<image name=[Image #N] ...path...>` and the close part is `</image>` (`local_image_content_items` in openai/codex `codex-rs/protocol/src/models.rs`, rust-v0.172.0). Neither matches the tag rule: the open tag has a space and the close tag has a slash. Both reach the summary input, and the open tag carries the local image path. → Also drop user text parts that start with `<image` or equal `</image>`, with a fixture test.
- [Nit] `src-tauri/src/mcp/directory.rs:217` — The format is picked with the literal `"codex"`. `crate::agents::AgentId::codex()` already exists and is used in `src-tauri/src/pty.rs:283`. → Compare against the `AgentId` constant so a rename cannot silently fall back to the raw tail.
- [Nit] `src-tauri/src/mcp/summary/mod.rs:250` — `is_user` is derived by comparing the display label to `"User"`. The role is already known one line above. → Return `is_user` from the role match instead.

## Pass 2 — Security

No Important findings.

- The rollout path comes from the marker that Nergal writes from the bound rollout (`src-tauri/src/pty.rs:283-302`). No user-controlled path reaches the reader.
- Tool arguments and tool outputs are dropped. Codex input now sends less to the backend than the Claude Code raw tail does.
- The backend choice and opt-in gates are unchanged (`src-tauri/src/mcp/summary/runner.rs:140-144`).

## Pass 3 — Compliance (vs specs/**, design.md, implementation.md, project CLAUDE.md conventions)

- [Nit] `src-tauri/src/mcp/summary/codex_input_tests.rs:238` — The 5 MiB test does not prove the 2 MiB seek bound. A full-file read would also drop "head message", because the 48,000-byte trim cuts it. The requirement "SHALL read at most the last 2 MiB" has no test that fails without the bound. → Put only `function_call_output` filler between "head message" and "tail message". A full read then keeps the head line, and the bounded read does not.
- [Nit] `src-tauri/src/mcp/summary/mod.rs:44-47` — The variant `ClaudeCode` also serves OpenCode and Pi sessions (`directory.rs:217-221`). Its real meaning is "raw tail". → Rename it `RawTail`, or document that every non-Codex agent uses it. Design D2 names the variants, so update D2 as well.

Spec conformance (every scenario of the delta specs):

- Acceptance criteria: [x] User and assistant text is kept in order — `mod.rs:244-264`; `codex_input_tests.rs:104`
- Acceptance criteria: [x] Invalid lines are skipped — `mod.rs:234-236`; `codex_input_tests.rs:182`
- Acceptance criteria: [x] Claude Code input is unchanged — `mod.rs:200`; `codex_input_tests.rs:309`
- Acceptance criteria: [x] Injected context is dropped — `mod.rs:258`, `mod.rs:284-299`; `codex_input_tests.rs:152`
- Acceptance criteria: [x] Developer and system messages are dropped — `mod.rs:245-249`; `codex_input_tests.rs:167`
- Acceptance criteria: [x] The input keeps the last 48,000 bytes — `mod.rs:216-221`; `codex_input_tests.rs:196`
- Acceptance criteria: [x] A last message longer than the budget — `mod.rs:216-221`; `codex_input_tests.rs:212`
- Acceptance criteria: [x] The cut lands inside a multibyte character — `mod.rs:216-221`; `codex_input_tests.rs:223`
- Acceptance criteria: [x] A rollout larger than the read bound — `mod.rs:205-213`; `codex_input_tests.rs:238` (weak, see Nit above)
- Acceptance criteria: [x] A rollout without conversation produces no summary — `mod.rs:79-81`; `codex_input_tests.rs:261`
- Acceptance criteria: [x] A tail with only tool calls produces no summary — `mod.rs:268-272`; `codex_input_tests.rs:276`
- Acceptance criteria: [x] A Codex turn ends with a bound rollout — `src-tauri/src/pty.rs:263-302`; `src-tauri/src/pty_codex_marker_tests.rs` (unchanged from FRI-635)
- Acceptance criteria: [x] A closed Codex session is listed — `directory_codex_tests.rs:56` (unchanged)
- Acceptance criteria: [x] A Codex session without a bound rollout gets no marker — `src-tauri/src/pty.rs:263-290`; `pty_codex_marker_tests.rs` (unchanged)
- Acceptance criteria: [x] A dirty Codex session starts summary generation — `directory.rs:216-233`; `directory_codex_tests.rs:81`
- Acceptance criteria: [x] A Codex session without a marker starts no generation — `directory.rs:216`; `directory_codex_tests.rs:91`
- Acceptance criteria: [x] Claude Code keeps its Stop-hook marker — `src-tauri/src/pty.rs:263-272`; `pty_codex_marker_tests.rs` (unchanged)

No requirement or scenario lacks an implementing path:line or a test.

Doc drift: none found. No doc under `docs/` or the MCP tool text claims Codex has no summary. The main spec line "SHALL NOT generate a summary for a Codex session" (`openspec/specs/session-directory/spec.md:246`) is replaced by the REMOVED + ADDED delta at archive time.

Task 3.2 (walk) is still open, as expected before the walk.

## Harness entropy check

- Speculative abstractions? No. `summary_input` is the test seam the plan asked for.
- WHAT-comments? No. The four added comments state reasons (memory bound, panic avoidance, why tool names alone count as empty, why injected context is dropped).
- New deps without user confirm? No.
- Machine paths in the change dir? None (a scan for home-directory, scratchpad and config-path patterns is clean).

## Verdict

PASS_WITH_NOTES — No Important finding. The Codex extractor matches the delta specs. The reads are bounded and the trim cannot panic. The detached task cannot leak its single-flight slot. Claude Code input is the same `read_tail` call as before, so it is byte-for-byte unchanged. Five Nits remain. The most useful ones are the image tag parts that leak a local path into the input, and the 5 MiB test that cannot fail without the 2 MiB bound.

## Fixes

- Fixed: `mod.rs` drops user parts starting with `<image` or equal to `</image>` (locked test `pasted_image_markers_are_dropped` passes).
- Fixed: `directory.rs` picks the format with `AgentId::codex()`.
- Fixed: `mod.rs` returns `is_user` from the role match.
- Fixed: `TranscriptFormat::ClaudeCode` is not renamed (locked tests reference it); a doc comment states it is the raw-tail input of every non-Codex agent, and design D2 says so.
- Fixed in 74d28ade (test-writer): the 5 MiB test fills the gap with function_call_output only, so only the 2 MiB bound excludes "head message".
