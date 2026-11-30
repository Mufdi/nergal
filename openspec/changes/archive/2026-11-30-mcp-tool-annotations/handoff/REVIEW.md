---
type: review
feature: mcp-tool-annotations
reviewer: adversarial
reviewed_at: 2026-11-30T00:00:00Z
verdict: FAIL
---

# Review — mcp-tool-annotations

> Rules: review only the diff and the artifacts named below. Skip anything a gate or CI already enforces (types, lint, formatting, test pass/fail). Tag every finding with its pass and its severity. **Important** = would ship a defect, a vulnerability, or a divergence from spec/plan. **Nit** = everything else; **max 5 nits**, drop the rest.

## Diff scope

- Files changed: 3 · LOC: +111 / -12
- `src-tauri/src/mcp/mod.rs` (15 annotation objects + test module attach), `src-tauri/src/mcp/annotations_tests.rs` (new), `src-tauri/src/mcp/shim.rs` (parity test widened).
- Out of scope: `6f0fad2` (clippy fix merged from main) and `docs/shortcuts.md`.

## Pass 1 — Bugs

- [Important] `src-tauri/src/mcp/mod.rs:242` — `whoami` declares `openWorldHint: false`, but it reaches the same outside call as `get_session`. `directory::whoami` calls `get_session` (`src-tauri/src/mcp/directory.rs:97`). `get_session` calls `maybe_spawn` for a dirty session (`directory.rs:208`). That runs the headless agent CLI or an HTTP summary backend (`src-tauri/src/mcp/summary/runner.rs:130-143`). The caller's own live session is dirty after every `Stop` until a summary catches up. So with a summary backend on, `whoami` starts a paid model call and writes `session_summaries`. This breaks the design goal "Every MCP client gets truthful hints" (`design.md:13`). It also breaks the change's own rule for `get_session` (`design.md:32`, `proposal.md:12`). The plan review never examined `whoami` (`handoff/iprev/` has no mention). Codex approval does not change: `readOnlyHint: true` short-circuits first. → Pick one and ask the user. (a) Flip `whoami` to `openWorldHint: true`: move it to the `get_session` row of the delta spec table (`specs/nergal-mcp-server/spec.md:9`), the `READ_ONLY_OPEN_WORLD` list (`annotations_tests.rs:18`), and `proposal.md:12`. (b) Root-cause fix: split a pure descriptor read out of `get_session` so `whoami` never triggers generation. Option (b) changes tool behavior, which `design.md:15` lists as a non-goal.

## Pass 2 — Security

- No new finding. The removed Codex prompt for `send_to_session` and `request_session_resume` is a settled, documented risk (`design.md:44`).
- `create_worktree_session` now runs without a Codex prompt. Its escalation inputs still reach the human gate. The gate shows `permission_preset`, `allow_skip_in_cycle` and `startup_command` (`src/components/worktree/WorktreeGate.tsx:592-612`). No layer of review is lost for those inputs.

## Pass 3 — Compliance (vs specs/**, design.md, implementation.md, project CLAUDE.md conventions)

- [Important] `src-tauri/src/mcp/mod.rs:256` and `src-tauri/src/mcp/mod.rs:213` — The `get_session` description and the server `instructions` say it is "the ONLY call that refreshes a summary". The main specs say the same (`openspec/specs/session-directory/spec.md:67`, `openspec/specs/session-summary/spec.md:90`). `whoami` also refreshes it (Pass 1). This drift predates the change. The change now builds its annotation table on that false claim. → Resolve it together with the Pass 1 finding. Option (a) needs the text amended to name `whoami`. Option (b) makes the text true again.
- [Nit] `design.md:32`, `implementation.md:14` — `maybe_spawn` is cited at `directory.rs:206`; it is at `directory.rs:208`. `design.md:30` and `implementation.md:15` cite `drain_idle` at `messaging.rs:322`; it is at `messaging.rs:323`. `implementation.md:13` cites the take-on-read mark at `messaging.rs:339`; the mark is at `messaging.rs:347`. → Re-anchor per the `path:line` rule of `openspec/config.yaml`.
- [Nit] `tasks.md:3-6` — Tasks 1.1 to 1.4 are still `[ ]`, but the code implements them. `handoff/evidence.md` has no post-Green gate results for tasks 2.1 and 2.2. → Mark the tasks after verification and record the gate output.
- [Nit] `src-tauri/src/mcp/annotations_tests.rs:60` — The scenario "tools/list carries the annotations" names the daemon response. The test reads `tool_definitions()` directly, not `dispatch("tools/list")`. `mod.rs:429` returns that function today, so the gap is small. → Optional: assert on the `dispatch` result, like `tools_list_returns_directory_and_messaging_tools` (`mod.rs:882`).
- Acceptance criteria:
  - [x] Requirement "Every MCP tool declares its annotations": `mod.rs:242-411`; whole-object test `annotations_tests.rs:60-80`.
  - [x] Clause "`readOnlyHint: true` omits `destructiveHint`": object equality, `annotations_tests.rs:76-79`.
  - [x] Clause "a new tool declares its annotations in the same change": name-set equality, `annotations_tests.rs:64-71`.
  - [x] Scenario "tools/list carries the annotations": `annotations_tests.rs:60-80` plus `mod.rs:429` (see Nit above).
  - [x] Scenario "the degraded shim returns the same annotations": `shim.rs:227-232`.
  - [x] Scenario "no tool is left unclassified": `annotations_tests.rs:64-71`.
  - [x] Scenario "no tool needs Codex approval in auto mode": `annotations_tests.rs:51-57`, `annotations_tests.rs:82-90`. The predicate matches Codex `requires_mcp_tool_approval` (`mcp_tool_call.rs:2855-2868`, tag `rust-v0.171.0`).
  - [.] Scenario "Codex runs state-changing tools without an approval prompt": walk-covered by tasks 2.3-2.6, not missing.
- Every other annotation matches its handler. `list_sessions`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task` and `get_git_status` only read the DB, memory or local git. `read_messages` writes the consumed mark. The three worktree tools only touch the in-memory gate. Codex line anchors in `design.md` match the 0.171.0 source.

## Harness entropy check

- Speculative abstractions? No. · WHAT-comments? No; the one added doc comment (`annotations_tests.rs:50`) states a reason. · New deps without user confirm? No.

## Verdict

FAIL — One Important defect: `whoami` ships an untruthful `openWorldHint: false`. It shares the summary-generation path that earns `get_session` its `openWorldHint: true`. The fix is small, but the user must choose between flipping the hint and changing `whoami` behavior. The paired doc drift ("the ONLY call that refreshes a summary") closes with the same choice. Codex behavior and the Accept-edits fix are correct as built.

## Re-review after Revision 1

Scope: `git diff 6cc6867..HEAD` (commits `d923a57`, `611bc0e`, `16237f2`), `design.md` section "Revision 1", and the new delta `specs/session-directory/spec.md`.

### Pass 1 — Bugs

- No new finding. The Pass 1 Important is resolved. `whoami` now calls `describe_session(ctx, id, false)` (`src-tauri/src/mcp/directory.rs:98`). `get_session` calls it with `true` (`directory.rs:175`). The trigger gate is `marker.as_ref().filter(|_| trigger_summary)` (`directory.rs:214`). `whoami` keeps `openWorldHint: false`, and that hint is now true.
- Callers: `get_session` has one production caller, the `dispatch` arm (`src-tauri/src/mcp/mod.rs:461`). `describe_session` is private and has two callers, `whoami` and `get_session`. `whoami` has one caller (`mod.rs:448`). No other path lost or gained the trigger. `list_sessions` and `search_sessions` still never reach `maybe_spawn`.
- Test seam: every seam item is `#[cfg(test)]` (`src-tauri/src/mcp/summary/runner.rs:39`, `runner.rs:45`, `runner.rs:78`). The lint allow is `cfg_attr(test, ...)` (`runner.rs:68`). A non-test build compiles none of it, so production behavior does not change. The integration tests under `src-tauri/tests/` build the library without `cfg(test)`, and none of them calls `get_session`. No existing unit test covered the debounce or single-flight gates, so the seam removes no coverage.
- The new tests use distinct session ids against a process-wide set. They stay correct when run in parallel. The `get_session` positive control (`src-tauri/src/mcp/directory_whoami_tests.rs:62`) proves the shared fixture is dirty. So the negative `whoami` test (`directory_whoami_tests.rs:48`) cannot pass vacuously.

### Pass 2 — Security

- No new finding. `whoami` no longer starts a paid model call or writes `session_summaries`.

### Pass 3 — Compliance

- The Pass 3 Important is resolved. These texts now agree with the code: the `get_session` description (`mod.rs:256`), the server `instructions` (`mod.rs:213`), the doc comments (`directory.rs:95-96`, `directory.rs:170-173`), `openspec/specs/session-summary/spec.md:90`, and the new delta for the session-directory spec. The delta keeps all three existing scenarios and adds "whoami does not trigger summary generation". `openspec validate mcp-tool-annotations` passes.
- Nit 2 is resolved. Tasks 1.1-1.4 and 2.1-3.2 are `[x]`, and `handoff/evidence.md` records the gate output. Only the manual walks 3.3-3.6 stay open.
- Nit 3 is resolved. The daemon `tools/list` drift guard compares whole entries (`mod.rs:907`).
- [Nit] `design.md:32`, `design.md:45` — Nit 1 is fixed for the old anchors, but `16237f2` shifted them again. `get_session` is now at `directory.rs:174`, not 173. The `maybe_spawn` call is now in `describe_session` at `directory.rs:217`, not 208. The headless command and the summary call are now at `runner.rs:150-162`, not 130-143. The semaphore and debounce are at `runner.rs:85-92` and `runner.rs:157`, not 120-140. The anchors in `implementation.md` are pinned to base `b3a6f3f`, and Revision 1 describes the code before the fix, so both are fine. → Re-anchor D2 and the `get_session` risk bullet against `HEAD`.
- Acceptance criteria:
  - [x] Delta scenario "whoami does not trigger summary generation": `directory.rs:98`, `directory.rs:214`; tests `directory_whoami_tests.rs:48`, `directory_whoami_tests.rs:62`.
  - [x] The three carried-over `get_session` scenarios are unchanged and keep their tests (`directory.rs:456`, `directory.rs:476`, `src-tauri/src/mcp/liveness_tests.rs:95-136`).
  - [.] Scenario "Codex runs state-changing tools without an approval prompt": walk-covered by tasks 3.3-3.6, not missing.

### Harness entropy check

- Speculative abstractions? No; `describe_session` has exactly two callers. · WHAT-comments? No. The seam comment (`runner.rs:77`) and the trigger comment (`directory.rs:212-213`) give reasons. · New deps? No.

### Verdict (Revision 1)

PASS_WITH_NOTES — Both Important findings are fixed at the cause. `whoami` reads without the summary trigger, and its `openWorldHint: false` is now true. The test seam is test-only and changes no production path. Nits 2 and 3 are resolved. Nit 1 came back because the Green commit shifted lines, which leaves stale anchors in `design.md`. Only the manual walks (tasks 3.3-3.6) remain.
