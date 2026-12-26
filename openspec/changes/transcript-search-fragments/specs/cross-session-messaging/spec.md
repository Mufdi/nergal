## ADDED Requirements

### Requirement: search_sessions points to the transcript search

The tool text of `search_sessions` SHALL name the transcript search. A call that finds no session SHALL add to its `note`, after the note of today and one space: `To find a command or a message inside transcripts, run the ctl tool: search.global with scopes [{"kind":"sessionTranscripts"}] (needs Agent control).` The results SHALL NOT change.

#### Scenario: Nothing found points to the transcript search

- **GIVEN** no session whose name or summary holds `quake`
- **WHEN** an agent calls `search_sessions` with `quake`
- **THEN** the result list is empty, and the `note` starts with the note of today and ends with the pointer sentence

### Requirement: The installed skill allows the transcript search

The skill that Nergal installs for agents SHALL name the transcript search as a read that is allowed without the user asking for it, in its description and in both rules that limit its use, with one example that names the scope. Changing another session SHALL still need the user.

#### Scenario: The skill names the transcript search

- **WHEN** the skill text is read
- **THEN** its description holds `past conversations`, and it holds an example with `search.global` and `{"kind": "sessionTranscripts"}`
- **AND** it holds `Changing another session still needs the user`
