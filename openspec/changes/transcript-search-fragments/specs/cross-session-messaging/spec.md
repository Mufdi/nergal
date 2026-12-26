## ADDED Requirements

### Requirement: search_sessions points to the transcript search

The tool text of `search_sessions` SHALL name the transcript search. A call that finds no session SHALL add to its `note`, after the note of today and one space: `To find a command or a message inside transcripts, run the ctl tool: search.global with scopes [{"kind":"sessionTranscripts"}] (needs Agent control).` The results SHALL NOT change.

#### Scenario: Nothing found points to the transcript search

- **GIVEN** no session whose name or summary holds `quake`
- **WHEN** an agent calls `search_sessions` with `quake`
- **THEN** the result list is empty, and the `note` starts with the note of today and ends with the pointer sentence
