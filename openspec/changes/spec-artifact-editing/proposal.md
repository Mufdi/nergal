Linear: FRI-792

## Why

The spec panel shows the artifacts of a change, but a small correction needs another editor or an annotation for the agent (FRI-792). The agent often writes the same files, so a careless editor would erase its text or the text of the user.

## Scope

- The artifacts of an active change can be edited in the spec panel, with the editor, the notices and the key of the vault notes (`vault-note-editing`).
- The spec panel follows the file on disk, also for consolidated specs and archived changes, which stay read-only.
- Each save compares the file with the text it expects. The text of an agent is never overwritten without a choice of the user.
- Unsaved text survives a tab switch, a session switch, a closed tab, a deleted session and a quit.
- **BREAKING** (internal command): the write of an artifact needs the expected text, and no longer creates folders. No part of the window calls it today. The agent command keeps its behaviour.

## Non-goals

- Create, rename or delete artifacts and changes.
- Validation of the openspec format while the user types.
- Editing consolidated specs or archived changes.
- Plan files. They have their own editor.
- A new write check for agents.

## Decisions

Decisions of the user:

- The agent may write the same file at any time. Its text is never overwritten without an explicit choice.
- Consolidated specs and archived changes stay read-only.
- The artifacts use the same autosave, notices, live preview and key as the vault notes. There is no third copy.

Defaults taken in planning, all reversible:

- `Edit` is blocked while the artifact has unsent annotations, with the hint `Send or clear the annotations to edit.` An annotation quotes the text, so an edit could leave it without its place.
- Annotation mode does not start while the editor shows. The hint is `Return to the reading view to annotate.`
- While annotation mode is on, the text stays as it is. An outside change shows when the mode ends.
- An annotation that an agent adds while the user edits closes nothing. It keeps its quoted text.
- The panel remembers one open editor. Another artifact opens in the reading view.
- A change that is archived during an edit refuses the save. The text stays, and a quit keeps a recovery copy.
- `Backspace` and `Shift+arrows` move text in the editor and do not move through the panel.
- A translation and the editor never show together, and the editor wins.
- The living spec says that `Escape` ends annotation mode. The app keeps the mode on purpose, so the spec now says that.

## Capabilities

- New: `spec-artifact-editing`.
- Modified: `spec-annotations` (an artifact is no longer always read-only), `session-fs-access` (the artifact write of the window compares and creates no folder).

Ceremony: standard.

## Risk

risk_tier: critical — the change adds a write path to files that agents write at the same time, so a mistake loses the text of the user or of the agent.
