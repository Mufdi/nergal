# session-summary Specification

## Purpose
TBD - created by archiving change nergal-mcp-server. Update Purpose after archive.

## Requirements

### Requirement: Opt-in AI session summaries (net-new machinery)

AI summaries SHALL be net-new inference machinery (no LLM-invocation path exists in the backend today). The capability SHALL be off by default, configurable globally with a per-project override. When disabled, no transcript SHALL be read, no model SHALL be invoked, and no summary SHALL be produced, stored, or sent.

#### Scenario: Disabled by default

- **WHEN** a session runs and AI summaries have never been enabled
- **THEN** no transcript SHALL be read, no model invoked, and the descriptor's `summary` SHALL be null

#### Scenario: Per-project override

- **WHEN** AI summaries are enabled globally but disabled for a specific project
- **THEN** sessions in that project SHALL NOT be summarized

### Requirement: User-selected inference backend (off by default, two mutually-exclusive opt-in modes)

The summarizer backend SHALL be one of three user-chosen states, surfaced in settings as two **mutually-exclusive** switches (enabling one disables the other); the default is neither enabled:

- **Off (default).** Neither switch enabled → no transcript read, no model invoked, no summary. This is a fully supported steady state, not a degraded one.
- **Agent CLI (subscription, key-free).** Invoke an agent CLI in headless mode using the user's existing **subscription auth** — NO API key required. Verified key-free for all four adapters: `claude -p` / `pi -p` (clean stdout), `codex exec --output-last-message <file>` (banner on stdout, answer read from the file), `opencode run --format json` (JSONL, text parts concatenated + token totals summed). The runner SHALL resolve the binary + verified headless flags + output-extraction strategy from the **agent marked default in Settings** (`config.default_agent`, falling back to Claude Code), via a per-adapter `headless_print_command()`; an optional per-summary command overrides it. An agent without a verified headless mode produces no summary (logged). Documented tradeoff: summarization consumes the user's subscription quota/rate-limits.
- **API key (provider-agnostic).** Call a **provider-agnostic** HTTP endpoint (base URL + model + key) — NOT Anthropic-locked (OpenAI-compatible / any provider / local). The key SHALL be stored in the **OS keyring**, never in `config.json` plaintext.

The two modes SHALL NOT be active simultaneously. The runner SHALL NOT silently reuse a session's own per-session agent process (that would conflate the user's active turn). There SHALL be a single summarization entrypoint.

#### Scenario: Both switches off is a no-op

- **WHEN** neither summarizer switch is enabled
- **THEN** no transcript SHALL be read, no model invoked, the descriptor's `summary` SHALL be null, and this SHALL NOT be treated as an error

#### Scenario: Switches are mutually exclusive

- **WHEN** the user enables one summarizer mode while the other is already enabled
- **THEN** the previously-enabled mode SHALL be disabled so only one backend is ever active

#### Scenario: Agent CLI mode works on subscription with no API key

- **WHEN** the Agent CLI mode is enabled and no API key is configured
- **THEN** the runner SHALL summarize via the agent CLI headless path using the subscription, producing a non-empty summary without any key

#### Scenario: API key mode is keyring-stored

- **WHEN** the user enables the API key mode and configures a key
- **THEN** the key SHALL be persisted in the OS keyring (not `config.json`), and the runner SHALL use the configured endpoint/model

#### Scenario: Summary appears within a refresh cycle

- **WHEN** a backend is enabled and a session produces transcript activity
- **THEN** a non-empty summary SHALL appear in the session descriptor within one refresh cycle

#### Scenario: Token cost recorded when available

- **WHEN** a summary is generated and the backend reports usage
- **THEN** its token cost SHALL be recorded alongside the summary; when the backend does not report usage (e.g. headless CLI), `token_cost` MAY be null

#### Scenario: Backend unavailable handled

- **WHEN** a backend is enabled but it cannot run (agent CLI missing/unauthenticated, or key/endpoint unreachable)
- **THEN** the runner SHALL fail gracefully (no summary, logged), without blocking directory reads

### Requirement: SQLite-backed summary storage via migration, FK-cascaded

Summaries SHALL be persisted in SQLite via a migration under `src-tauri/migrations/` (registered in `db.rs`), in a table `session_summaries(session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE, summary TEXT NOT NULL, model TEXT, token_cost INTEGER, updated_at INTEGER NOT NULL)`. The `session_id` column SHALL carry a foreign key to `sessions(id)` with `ON DELETE CASCADE` so a deleted session leaves no orphan summary row. A summary row SHALL exist only when summaries are enabled for that session's project.

The durable pull-marker that drives lazy generation (see "Pull-based refresh, historical read, non-blocking") SHALL live in a companion table `session_transcripts(session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE, transcript_path TEXT NOT NULL, last_stop_at INTEGER NOT NULL)`, also FK-cascaded. Both tables SHALL be cleaned up by foreign-key cascade — directly on session deletion and transitively on workspace deletion (`workspaces → sessions → {summaries, transcripts}`) — never by an imperative `DELETE` in the deletion path.

#### Scenario: Summary persisted across restart

- **WHEN** a summary is generated and the app restarts
- **THEN** the persisted summary SHALL still be available in the directory

#### Scenario: No row when disabled

- **WHEN** AI summaries are disabled for a project
- **THEN** no `session_summaries` row SHALL be written for its sessions

#### Scenario: Deleting a session removes its summary and marker

- **WHEN** a session is deleted (directly or via its workspace deletion)
- **THEN** the foreign-key cascade SHALL remove its `session_summaries` and `session_transcripts` rows, leaving no orphaned data

### Requirement: Pull-based refresh, historical read, non-blocking

Summary generation SHALL be **pull-based**: triggered lazily by the read path, not eagerly on every `Stop`. The `Stop` hook SHALL NOT invoke the summarizer; it SHALL only perform a cheap, LLM-free upsert of the session's `(transcript_path, last_stop_at)` into the `session_transcripts` marker table. A session is **dirty** when it has no summary row, or when its `last_stop_at` is newer than its summary's `updated_at`.

Lazy generation SHALL be triggered **only** by `get_session` (the intentional single-session read), never by `list_sessions` (which serves cached summaries only, to avoid a directory poll fanning out into one LLM call per session). When `get_session` resolves a dirty session that is not already being summarized, it SHALL spawn generation detached and return the currently-stored summary (stale or null) — stale-while-revalidate. A read SHALL never wait on summarization.

Because the marker is durable, a **recently-dead** session (one whose `last_stop_at` is within the configured recency window) SHALL also be summarizable on demand: `get_session` SHALL generate from the persisted transcript path on disk even when the session is no longer live.

Concurrency SHALL be bounded so a read with a side effect cannot amplify cost: a per-session debounce window, a per-session single-flight guard, and a process-wide generation semaphore (small fixed cap) SHALL all apply. Each summary SHALL be timestamped.

#### Scenario: Stop does not generate, only marks

- **WHEN** a `Stop` event arrives for a session with a backend enabled
- **THEN** no model SHALL be invoked on the `Stop`; only the `session_transcripts` marker (`transcript_path`, `last_stop_at`) SHALL be upserted

#### Scenario: get_session triggers lazy generation for a dirty session

- **WHEN** `get_session` resolves a dirty session and no generation is in flight
- **THEN** it SHALL spawn generation detached, return the current (stale or null) summary without blocking, and a subsequent read SHALL observe the refreshed summary

#### Scenario: list_sessions never generates

- **WHEN** `list_sessions` is called with one or more dirty sessions in the result
- **THEN** it SHALL return their last-persisted (stale or null) summaries without triggering any generation

#### Scenario: Recently-dead session summarized on demand

- **WHEN** `get_session` resolves a non-live session whose `last_stop_at` is within the recency window and which is dirty
- **THEN** it SHALL generate from the persisted transcript path on disk, the same as for a live session

#### Scenario: Concurrent reads do not stampede

- **WHEN** multiple reads target the same dirty session in quick succession
- **THEN** the single-flight guard SHALL ensure at most one generation runs, and the debounce window SHALL cap how often a session re-summarizes

#### Scenario: Read never blocks on summarization

- **WHEN** a read occurs while a newer summary is still being generated
- **THEN** the read SHALL return the last persisted summary (or null) with its timestamp, without blocking

### Requirement: Cost is keyed by the Nergal session id

The per-session cost record written on a Stop event SHALL be keyed by the Nergal session id (the DB's `sessions.id` key), consistent with every other Stop-handler write, so cost is attributable by the same id used everywhere else and survives session resume.

#### Scenario: cost stored under the Nergal id

- **WHEN** a Stop event carrying both the Claude-Code-internal id and the Nergal session id is processed
- **THEN** the cost row is stored under the Nergal session id and is readable by it

#### Scenario: resumed session keeps one cost lineage

- **GIVEN** a session that is resumed (receiving a new Claude-Code-internal id)
- **WHEN** cost is upserted on Stop
- **THEN** it accumulates under the stable Nergal session id rather than fragmenting across internal ids

### Requirement: Cost scan reads transcripts incrementally

The cost scan of a Claude Code transcript SHALL read only the bytes appended since the previous scan of the same file. Its totals and last assistant effort SHALL equal the cache-free reference scan from byte zero. The reference scan is the previous algorithm kept without a cache for tests. The scenarios define line handling, resets, and error behavior.

#### Scenario: Incremental scan equals a full scan

- **GIVEN** a transcript with 3 usage lines totalling 300 input tokens, scanned once
- **WHEN** 2 more usage lines of 100 input tokens each are appended and the file is scanned again
- **THEN** the scan SHALL report 500 input tokens, equal to the cache-free reference scan of the same file
- **AND** the second scan SHALL read only the appended bytes

#### Scenario: Second scan ignores bytes before the offset

- **GIVEN** a transcript scanned once, with line 1 holding 100 input tokens
- **WHEN** line 1 is rewritten in place to 900 input tokens with the same length and inode, one usage line of 100 tokens is appended, and the file is scanned again
- **THEN** the total SHALL count line 1 as 100 and the new line as 100, ignoring the rewrite
- **AND** the total SHALL differ from the cache-free reference scan, which counts 900

#### Scenario: Effort survives a scan with no new effort

- **GIVEN** a scanned transcript whose last assistant record has effort `high`
- **WHEN** a usage line without an effort field is appended and the file is scanned again
- **THEN** the last effort SHALL remain `high`

#### Scenario: Shrunk file resets to zero

- **GIVEN** a transcript scanned at 10,000 bytes
- **WHEN** the file is rewritten to 4,000 bytes and scanned again
- **THEN** the scan SHALL restart from byte zero
- **AND** the totals SHALL equal the cache-free reference scan of the 4,000-byte file

#### Scenario: Replaced file resets to zero

- **GIVEN** a transcript scanned at 4,000 bytes
- **WHEN** the file is replaced by a different file of 6,000 bytes at the same path, with a different inode
- **THEN** the scan SHALL restart from byte zero

#### Scenario: Final record without a newline counts

- **GIVEN** a transcript whose last record is a valid usage line with no trailing newline
- **WHEN** the file is scanned
- **THEN** the totals SHALL include that record, equal to the cache-free reference scan

#### Scenario: Truncated trailing line is not consumed

- **GIVEN** a scanned transcript
- **WHEN** an appended usage line is cut mid-object, with no newline, and the file is scanned
- **THEN** the totals SHALL NOT include that line
- **AND** after the rest of the line and its newline are appended and the file is scanned again, the totals SHALL include it exactly once

#### Scenario: A complete unterminated record is not counted twice

- **GIVEN** a scanned transcript whose last record is complete and has no newline
- **WHEN** a newline is appended and the file is scanned again
- **THEN** the totals SHALL be unchanged

#### Scenario: A single line larger than one block

- **GIVEN** a transcript with one usage line longer than 1 MiB
- **WHEN** the file is scanned
- **THEN** the totals SHALL equal the cache-free reference scan

#### Scenario: Invalid UTF-8 line is skipped

- **GIVEN** a transcript with one line of invalid UTF-8 between two valid usage lines
- **WHEN** the file is scanned
- **THEN** the totals SHALL count only the two valid lines, equal to the cache-free reference scan

#### Scenario: Read error keeps the last committed state

- **GIVEN** a scan that processed block 1 and fails while reading block 2
- **WHEN** the scan returns
- **THEN** the totals and offset SHALL equal the state after block 1
- **AND** the next scan SHALL resume from that offset without double counting

#### Scenario: Lines without usage or effort skip JSON parsing

- **GIVEN** a transcript line that contains neither `usage` nor `effort`
- **WHEN** the scan processes it
- **THEN** the scan SHALL NOT parse it as JSON
- **AND** the totals SHALL be unchanged

#### Scenario: Missing file yields an empty scan

- **WHEN** the transcript path does not exist
- **THEN** the scan SHALL return zero totals and no effort, and SHALL NOT raise an error

### Requirement: Cost scan line handling

The scan SHALL consume newline-terminated lines. It SHALL consume an unterminated trailing segment only when it contains `usage` or `effort` and is a valid JSON object. It SHALL parse a line only when it contains one of those texts, and SHALL skip lines that are not valid UTF-8. On a read failure, it SHALL keep the last fully processed block.

#### Scenario: Unterminated object without usage or effort

- **GIVEN** a transcript ending in a valid object with neither text and no newline
- **WHEN** the file is scanned
- **THEN** the object SHALL be skipped and the totals SHALL equal the cache-free reference scan

#### Scenario: Line rules apply together

- **GIVEN** a transcript with a valid usage line, an invalid UTF-8 line, and a valid unterminated final object
- **WHEN** the file is scanned
- **THEN** the totals SHALL equal the cache-free reference scan

### Requirement: Summary tail read seeks instead of loading the file

The summary tail read SHALL read at most the byte budget from the end of the transcript by seeking. It SHALL NOT load the whole file into memory. It SHALL return the full file when it fits the budget, otherwise the last whole lines within the budget. For valid UTF-8 with a cut on an ASCII byte, the text SHALL equal the previous whole-file result. The previous code panicked on a cut inside a multibyte character and failed on invalid UTF-8, so the new behavior replaces those failures.

#### Scenario: Small file is returned whole

- **GIVEN** a 12-byte transcript and a 1,000-byte budget
- **WHEN** the tail is read
- **THEN** the result SHALL be the whole file

#### Scenario: Large file keeps whole last lines

- **GIVEN** a transcript larger than the budget with many lines
- **WHEN** the tail is read
- **THEN** the result SHALL start at a line boundary and be no longer than the budget
- **AND** for ASCII content it SHALL equal the tail the previous algorithm returns

#### Scenario: Multibyte character on the cut

- **GIVEN** a budget that cuts through a multibyte UTF-8 character
- **WHEN** the tail is read
- **THEN** the result SHALL be valid text that starts at the next line boundary

### Requirement: Codex summaries read only the conversation from the rollout

For a Codex session, the summarizer SHALL build its input only from `response_item` records of the rollout, in rollout order. It SHALL keep the text of `message` items with role `user` or `assistant` (`input_text` and `output_text` parts), labelled by role. It SHALL keep the names of `function_call` and `custom_tool_call` items, and `shell` for `local_shell_call`. Everything else SHALL be dropped, and lines that are not valid JSON SHALL be skipped. Claude Code sessions SHALL keep the raw tail input.

#### Scenario: User and assistant text is kept in order

- **GIVEN** a rollout with a `session_meta` line, a user message "fix the parser", a `reasoning` item, a `function_call` named `shell`, its `function_call_output`, a `token_count` event and an assistant message "parser fixed"
- **WHEN** the Codex input is built
- **THEN** it SHALL contain "fix the parser", then the tool name `shell`, then "parser fixed", in that order
- **AND** it SHALL contain no text from the reasoning item, the tool output or the token count

#### Scenario: Invalid lines are skipped

- **GIVEN** a rollout whose second line is not valid JSON, between two user messages "one" and "two"
- **WHEN** the Codex input is built
- **THEN** it SHALL contain "one" and "two"

#### Scenario: Claude Code input is unchanged

- **GIVEN** a Claude Code transcript
- **WHEN** a summary is requested for the Claude Code session
- **THEN** the backend input SHALL equal the raw tail read of the transcript

### Requirement: Codex summaries drop the context Codex injects

The Codex summary input SHALL drop messages whose role is not `user` or `assistant`. It SHALL drop every user text part whose trimmed text is a whole `<tag>`…`</tag>` block with a tag of lowercase letters and underscores, or that starts with `# AGENTS.md instructions`.

#### Scenario: Injected context is dropped

- **GIVEN** a rollout whose user messages are "<environment_context>cwd</environment_context>", "# AGENTS.md instructions for /repo" and "add a test"
- **WHEN** the Codex input is built
- **THEN** it SHALL contain "add a test" and neither of the other two texts

#### Scenario: Developer and system messages are dropped

- **GIVEN** a rollout with a `developer` message "be terse" and an assistant message "done"
- **WHEN** the Codex input is built
- **THEN** it SHALL contain "done" and not "be terse"

### Requirement: Codex summary reads are bounded

The summarizer SHALL read at most the last 2 MiB of a Codex rollout by seeking, with the file length taken once before the read. The condensed input SHALL keep at most its last 48,000 bytes, dropping the first partial line, and a cut inside a multibyte character SHALL NOT fail. A condensed input with no user or assistant text SHALL count as empty, and an empty input SHALL produce no summary and no backend call.

#### Scenario: The input keeps the last 48,000 bytes

- **GIVEN** a rollout whose condensed conversation is 200,000 bytes long and ends with the assistant message "final step"
- **WHEN** the Codex input is built
- **THEN** it SHALL be at most 48,000 bytes, start at a line boundary and contain "final step"

#### Scenario: A last message longer than the budget

- **GIVEN** a rollout whose last item is a 60,000-byte user message on one line
- **WHEN** the Codex input is built
- **THEN** it SHALL NOT be empty and SHALL end with the last bytes of that message

#### Scenario: The cut lands inside a multibyte character

- **GIVEN** a rollout whose condensed conversation is 100,000 bytes of assistant text made of "ñ" characters on lines of 50 characters, ending with "fin"
- **WHEN** the Codex input is built
- **THEN** it SHALL be built without error, be at most 48,000 bytes and contain "fin"

#### Scenario: A rollout larger than the read bound

- **GIVEN** a 5 MiB rollout whose last 2 MiB hold the assistant message "tail message" and whose first line holds the user message "head message"
- **WHEN** the Codex input is built
- **THEN** it SHALL contain "tail message" and not "head message"

#### Scenario: A rollout without conversation produces no summary

- **GIVEN** a rollout tail with only `token_count` events and `reasoning` items
- **WHEN** a summary is requested for the Codex session
- **THEN** the request SHALL fail as an empty transcript and no backend SHALL be invoked

#### Scenario: A tail with only tool calls produces no summary

- **GIVEN** a rollout tail with three `function_call` items named `exec_command`, their outputs, and no user or assistant message
- **WHEN** a summary is requested for the Codex session
- **THEN** the request SHALL fail as an empty transcript and no backend SHALL be invoked

### Requirement: The search index follows the stored summaries

The system SHALL keep a search index derived from the stored summaries. Creating, regenerating or deleting a summary SHALL update the index in the same transaction, whichever path made the change, cascades included. The index SHALL never change a stored summary.

The first start after an upgrade SHALL fill the index from every stored summary.

#### Scenario: A regenerated summary replaces the indexed text

- **GIVEN** session `s1` with the summary `Fixed the toast`, which a search for `toast fixed` returns
- **WHEN** its summary is regenerated as `Built the quake terminal`
- **THEN** a search for `terminal quake`, a word order that only the index matches, returns exactly `s1`
- **AND** a search for `toast` returns an empty result list

#### Scenario: Deleting sessions empties their index entries

- **GIVEN** sessions `s1`, `s2` and `s3` with one summary each, where `s3` is the only session of workspace `ws2`
- **WHEN** session `s1` is deleted, and then workspace `ws2` is deleted
- **THEN** the index holds exactly one entry, for `s2`

#### Scenario: An upgrade indexes existing summaries

- **GIVEN** a database from before the index, where `s1` has the summary `Fixed the toast` with model `m1`, token cost 12 and covered activity time 100
- **WHEN** the upgrade runs, and then runs a second time
- **THEN** a search for `toast fixed` returns exactly `s1`
- **AND** the index holds exactly one entry
- **AND** the stored summary, model, token cost and time of `s1` are unchanged
