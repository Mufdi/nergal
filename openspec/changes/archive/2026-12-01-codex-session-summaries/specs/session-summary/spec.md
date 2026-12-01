## ADDED Requirements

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
