## MODIFIED Requirements

### Requirement: Surfaces in scope
The plugin SHALL be active in: `TranscriptViewer` (assistant messages), `MarkdownView` (plan panel), `AnnotatableMarkdownView` (spec annotations), and any future preview panel that uses the same `react-markdown` setup. The plugin SHALL apply to both agent-authored and user-authored message bodies. The terminal pane is explicitly out of scope.

#### Scenario: User-typed wikilink in transcript history

- **WHEN** the transcript shows a user message containing `[[ProjectNotes]]`
- **THEN** the rendered link SHALL be clickable, same as for agent messages

#### Scenario: Wikilink in terminal output is not linkified

- **WHEN** the agent's PTY output contains `[[ProjectNotes]]`
- **AND** that output is rendered into the wezterm-term canvas glyph atlas
- **THEN** the canvas SHALL display the literal characters
- **AND** no link affordance SHALL be available in the terminal pane
