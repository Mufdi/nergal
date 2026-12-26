# Plan: transcript-search-fragments

## Decisions

- **Transcript fragments are a separate function beside the engine.** It reuses the scope plan and the denied roots. Rejected: a cut inside the engine, because the window search panel must keep what it shows.
- **Rust reads the files, not `rg`.** It reads newest first and checks the time limit on every line. Rejected: `rg`, because a running child needs a watchdog and returns matches in no order. Cost: not measured (task 4.4).
- **`search.global` keeps the transcripts, not a new tool.** Rejected: transcript search inside `search_sessions`, which works with agent control off.
- **Waive `~/.claude` only for a transcripts folder under `~/.claude/projects`.** `plan.load` waives one folder the same way (`openspec/specs/agent-control/spec.md:2438`).
- **An allow list, then two filters.** Rejected: a list of excluded parts, because a new record type would leak by default.
- **The mask reuses the shapes of agent control.** `ctl/redact.rs` gets `pub(crate) fn shape_value_spans(text)`, which returns where each shared shape finds a value. `mask_text` does not change. The transcript mask has its own rules for every shape of the spec, and adds the shared spans to its own. Rejected: new shapes inside the shared list, which would change the diagnostics text. Rejected: the shared replacement after the own rules, because its unquoted value takes the second character of `==`, `:=` or `=>`.
- **The own rules find spans on the original text, and one step replaces their union.** Rejected: a chain of replacements. Each step can eat the marker of a later rule and leave its secret, in any order.
- **The address mask is one expression of its own.** Rejected: `strip_userinfo` of `browser_agent/redact.rs`. It deletes the user info instead of marking it, and ends the authority only at `/`. The other rules of that file hide whole arguments by name and do not apply to text.
- **The detector reads the whole masked message, only for a message that matches.** Rejected: a window around the fragment. The window can cut a credential, and the rest is then too short to report. A guess at it would give a row.
- **A withheld row needs a match of whole words.** Rejected: a row for every match near a finding. Text that is withheld could then be guessed one character at a time, also through `total`.
- **The detector shares no code and no list with the mask.** A wrong rule in one does not weaken the other.
- **The project scope reads the `cwd` of each message.** Rejected: the folder name of the transcript, a lossy form of the path.
- **The time limit starts when the command starts.** The ctl read ends at 60 seconds, counted from before the pool permit, and then returns nothing.
- **The window filters whole conversations by file change time.** Rejected: a filter per message, which needs date parsing.

```mermaid
flowchart LR
  A[search.global] --> E[Engine, without the transcripts folder]
  A --> F[Conversations in the window, newest first]
  F --> L[Allow list] --> M[Mask] --> Q[Match] --> D[Detector] --> O{Next occurrence}
  O -->|touches a credential, or word too long| O
  O -->|clean context| R[Fragment]
  O -->|finding near, or error; whole words| W[Row without fragment]
  O -->|finding near, or error; part of a word| O
  O -->|none left| N[Nothing, not counted]
```

## Verified codebase facts

Transcript search:

- The ctl command builds the context with the protected roots (`src-tauri/src/ctl/commands/git_files/search.rs:37-49`).
- The protected roots include `<home>/.claude` (`src-tauri/src/ctl/confine.rs:39-56`). The default transcripts folder is `<home>/.claude/projects` (`src-tauri/src/config.rs:578-582`).
- The engine drops every denied path, in both walks (`src-tauri/src/search/mod.rs:127-136`, `:306-308`, `:380-383`). So the transcript scope returns nothing today.
- For another transcripts folder, the hit text is the whole raw line (`src-tauri/src/search/mod.rs:324-329`). It keeps one hit per file, the first one (`:154-168`), with `--max-count` (`:275-276`).
- `build_search_context` adds the folders of archived workspaces to the denied roots (`src-tauri/src/commands/files.rs:973-974`).
- The registry row of `search.global` is at `src-tauri/src/ctl/commands/git_files/rows.rs:761-795`.
- The test harness gives ctl a temporary home (`src-tauri/src/ctl/commands/git_files_support.rs:82-97`).
- `mask_text` folds nine shapes and writes `***` (`src-tauri/src/ctl/redact.rs:464-529`). They cover auth schemes, quoted values, bearer values and some provider prefixes. A shape that fails to compile is dropped without an error (`:486-491`).
- The shared name rule needs a separator or a fixed word before the secret word (`src-tauri/src/ctl/redact.rs:465`), and `=` or `:` after it (`:466`). An unquoted value ends at a comma, a quote, `}` or `&` (`:480`), so the rest of such a value stays.
- `strip_userinfo` returns the text without the user info (`src-tauri/src/browser_agent/redact.rs:183-194`).
- The release build aborts on a panic (`src-tauri/Cargo.toml:182`).
- The ctl read starts its limit before it waits for a permit, and drops the result at the limit (`src-tauri/src/ctl/commands/blocking.rs:64-91`).
- User records can carry `isMeta`, `isCompactSummary`, `isVisibleInTranscriptOnly`, `origin.kind`, `promptSource` and `toolUseResult`. Assistant records can carry `isApiErrorMessage`. Paste and reminder tags carry an `id` on both ends (key and tag shapes counted only, 2026-12-26).
- In the 300 newest main conversations, all 77,472 `user` and `assistant` records carry `isSidechain`, always `false`. `isApiErrorMessage` is `false` on 5 records with text and `true` on 135. `isMeta`, `isCompactSummary` and `isVisibleInTranscriptOnly` appear only as `true`. `toolUseResult` is an object, a list or a string, never on a record with text (values counted by key only, 2026-12-26).
- Recent conversations hold these record kinds: `user`, `assistant`, `attachment`, `system`, `queue-operation` and about 25 more (counted by name only, 2026-12-26). Older records have no marker and start with a tag such as `<command-name>` or `<local-command-stdout>`.
- Measured on 2026-12-26 with a warm cache: 844 main conversations hold 3.6 GB; with subagent files the folder holds 10.3 GB. One `rg -c -i` over the whole folder took 12.4 and 12.8 seconds. A `days_back=365` search reads at most the 3.6 GB, but also parses and masks each matching line. That cost and a cold cache are not measured.
- `regex` is already a dependency (`src-tauri/Cargo.toml:45`).
- A session row holds its workspace and its worktree path (`src-tauri/src/models.rs:52-57`). A workspace holds its repository path (`src-tauri/src/commands/files.rs:999-1010`).

## Steps

1. `ctl/redact.rs`: add `shape_value_spans`. A span starts after the first group of the shape, or at the match when the shape has no group.
2. New `search/transcript_mask.rs`, in this order:
   - Each own rule returns spans of the original text. A rule with a marker (name, flag, header, address) finds only the marker by expression, then computes the span of the value. The search for the next marker continues after the marker, not after the value. One function computes the end of a value for all these rules. It counts the backslashes before each quote, which one expression cannot do.
   - Add the spans of `shape_value_spans`, also on the original text. First remove the separator characters of the spec from the start of each one, and drop a span that is then empty.
   - Sort the spans, merge those that overlap or touch, and write `***` for each.
   - Collapse white space last. The result is the only text that later steps see.
   - An own expression that does not compile is an error of the search, never a dropped rule.
3. New `search/transcript_detector.rs`: `inspect(text) -> anyhow::Result<Vec<Range>>`, with its own expressions and prefix list. It widens each finding to whole words. It reads text without line breaks, so its private key rule looks for the markers and not for lines. Its prefix and private key rules find nothing after a correct mask; they catch a gap in the mask. It fails when an expression does not compile. It uses no `unwrap` and no byte slicing, because a panic would abort the app.
4. New `search/transcripts.rs`:
   - List the `.jsonl` files inside the window, without `subagents` folders, links or denied paths. Require each canonical path inside the canonical root. With a window of 0, keep the files of live sessions. Sort by change time, newest first.
   - Read line by line. Check `expired()` for each line and each file. The caller passes it, so a test controls time. Also pass the detector as a value.
   - Deserialize only the fields of the allow list. A boolean marker excludes when it is `true`; a marker of another type drops the line. `toolUseResult` excludes by presence. Skip a `uuid` already seen. Apply the project folders.
   - Apply the section and tag rules to each block, join the rest, then mask. Match, detector ranges, occurrences and the cut all use offsets of the masked text of step 2, never of the original. Match with an escaped expression, not on a lowercased copy: lower case can change the length of the text. For a message with a match, run the detector once. Then walk the occurrences by the rules of the spec, and cut the first one that gives a result.
   - Keep the last 3 results per file and count all. Sort by the `timestamp` string.
   - Join `session_id` and `name` by the internal conversation id or the marker path.
5. `ctl/commands/git_files/search.rs`: note the start time before the read. Take `transcripts_dir` out of the context before the engine runs. For the transcript scope, call the new function inside the same read, after the engine. Remove the `<home>/.claude` root from its denied list only when the canonical folder is inside the canonical `<home>/.claude/projects`. Use `effective_window` of `session-search-window` with the ctl configuration. Take the project folders from the caller session: repository path and worktree paths of its workspace.
6. `ctl/commands/git_files/rows.rs`: add `days_back` (1 to 365) and `all_projects` (boolean). Describe the fragments and state the limits that the spec requires in the command text.
7. `mcp/messaging.rs` and `mcp/mod.rs`: add the pointer to the empty-result note and to the `search_sessions` text.

## Tests

- New `ctl/commands/search_transcripts_tests.rs`, declared in `ctl/commands/mod.rs`.
- New `search/transcripts_tests.rs`, for the time limit, the detector failure and the filters.
- New test in `mcp/search_window_tests.rs` for the pointer.
- `search_tests.rs` and the redact tests are locked. Do not edit them.
- Tests write the history window only in a context from `TestEnv` or `Gf`. A headless context writes the user's real configuration.
- Every test key is assembled at run time from parts, so the secret scan of the commit hook passes. Cover one key per format, in an address, after `export X=`, in `Authorization` headers, in JSON, as a private key block, and each one across the fragment edge.

## Builder coordination

One Builder does all groups in order, with cargo through the batch wrapper.

- Build and archive `session-search-window` first. This change uses its window function and its argument.
- `retire-session-log-moc` also has a delta for `agent-control`, on other requirements. No code file overlaps.
- `rows.rs` may also change in other open branches. The edit here is one row.

## Risks

- A common word in a large window can pass the time limit. The result then covers the newest conversations only and says so.
- A credential in a form that neither filter knows can still appear.
- The filters can hide harmless text: a generated identifier, or the value after a name such as `monkey=`.
- A quote that closes a search pattern can look like the start of a value. In `rg "token:" src then deploy`, everything after `token:` is masked up to the next quote or the end of the message. The same happens after a value that ends in a backslash. This is accepted: the longer mask is the safe side.
- Near a credential, a search for part of a word finds nothing. The agent must search for whole words there.
- The white space of the query is collapsed like that of the messages.
- The mask compiles its own copy of the shared shapes with ASCII word boundaries. A Unicode boundary makes the engine leave its fast path on accented text (measured 13 times slower).
