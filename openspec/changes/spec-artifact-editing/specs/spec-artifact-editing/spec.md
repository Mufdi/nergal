## ADDED Requirements

### Requirement: Editing an artifact of an active change

The spec panel SHALL let the user edit an artifact of an active change, with the two views, the `Edit` button, the key and the live preview that `vault-note-editing` defines for a note. An artifact SHALL open in the reading view. The panel SHALL remember one open editor, and any other artifact SHALL open in the reading view. While the editor has the focus, `Backspace` and `Shift+arrows` SHALL act on the text and SHALL NOT move through the panel.

#### Scenario: An artifact opens in the editor and saves

- **GIVEN** an active change `demo` whose `proposal.md` holds `# Why`
- **WHEN** the user presses `leader Shift+M`, types `!` at the end and stops for 300 ms
- **THEN** the editor showed `# Why`, and the file holds `# Why!`
- **AND** a second `leader Shift+M` shows the heading `Why!`

#### Scenario: Another artifact opens in the reading view

- **GIVEN** `proposal.md` in the editor with the text `a!` typed less than 100 ms ago
- **WHEN** the user chooses the `Tasks` tab and then the `Proposal` tab
- **THEN** `tasks.md` shows in the reading view, and `proposal.md` holds `a!`
- **AND** `proposal.md` shows in its editor again

#### Scenario: Navigation keys act on the text in the editor

- **GIVEN** the spec `alpha` in the editor with the text `abc` and the cursor at the end
- **WHEN** the user presses `Backspace`, and then `Shift+Left`
- **THEN** the text is `ab` with `b` selected
- **AND** the panel shows neither the list of specs nor another tab

### Requirement: What can be edited in the spec panel

The system SHALL edit only `.md` files inside the folder of an active change. Consolidated specs and archived changes SHALL be read-only. A file whose line endings are mixed SHALL be read-only in this panel. When an artifact is read-only, the `Edit` button SHALL be disabled with its reason, and the key SHALL show that reason in a message. A save SHALL compare the file with the expected text and SHALL NOT create a folder.

#### Scenario: Consolidated and archived artifacts are read-only

- **GIVEN** a consolidated spec in one case, and `proposal.md` of an archived change in another case
- **WHEN** the user presses `leader Shift+M`
- **THEN** the reading view stays, and the message is `Consolidated specs are read-only.` in the first case
- **AND** the message is `Archived changes are read-only.` in the second case

#### Scenario: An artifact with mixed line endings is read-only

- **GIVEN** `design.md` of an active change with the bytes `a\r\nb\nc`
- **WHEN** the user presses `leader Shift+M`
- **THEN** the reading view stays, and the message is `This file mixes line endings. Edit it in another editor.`

#### Scenario: The artifact write refuses what is not an active change

- **GIVEN** the active change `demo`, the archived change `archive/2026-01-01-old`, no change `gone`, and a link `demo/out.md` to a file outside `demo`
- **WHEN** a write that expects no file is requested for `gone/a.md`, and any write is requested for a consolidated spec, for the archived change by any spelling of its folder, for `demo/out.md`, for `demo/../x.md` and for `demo/.openspec.yaml`
- **THEN** each one answers an error, no file changes and no folder appears

#### Scenario: The artifact write compares the file first

- **GIVEN** `proposal.md` holds the text `agent`, `gone.md` does not exist, and the folder of the change `moved` does not exist
- **WHEN** a write of `mine` that expects `old` is requested for `proposal.md`, `gone.md` and `moved/plan.md`
- **THEN** the first answer carries `agent`, and the other two say that the file is missing
- **AND** `proposal.md` still holds `agent`, and no file or folder appears

### Requirement: Outside changes of an open artifact

The spec panel SHALL follow the file of the shown artifact as `vault-note-editing` defines for a note: new text within 2 seconds without unsaved text, and the choice between `Keep mine` and `Load disk version` with unsaved text. This SHALL hold in the reading view of read-only artifacts too. While annotation mode is on, the shown text SHALL NOT change, and the panel SHALL read the file again when the mode ends.

#### Scenario: The agent writes an artifact without unsaved text

- **GIVEN** `tasks.md` with `- [ ] one`, shown once in the reading view and once in the editor
- **WHEN** an agent writes `- [x] one`
- **THEN** each view shows the ticked task within 2 seconds, and the panel writes nothing

#### Scenario: The agent writes an artifact with unsaved text

- **GIVEN** `plan.md` holds `old`, and its editor holds the unsaved text `mine`
- **WHEN** an agent writes `agent`
- **THEN** the panel shows `This file changed on disk. Autosave is paused.` with both choices, and the file holds `agent`
- **AND** `Keep mine` writes `mine`, while `Load disk version` shows `agent` and writes nothing

#### Scenario: The text stays still during annotation mode

- **GIVEN** `plan.md` with `old` in annotation mode
- **WHEN** an agent writes `new`, and the user leaves annotation mode 5 seconds later
- **THEN** the panel shows `old` until the mode ends, and `new` within 2 seconds after it

#### Scenario: A change is archived during an edit

- **GIVEN** the editor of `proposal.md` with the unsaved text `mine`
- **WHEN** the folder of the change moves to `archive/2026-01-02-demo`, and the autosave or the check of the file comes first
- **THEN** in both orders the panel shows `This file was deleted. Autosave is paused.`, and the archived file does not change
- **AND** `Keep mine` shows `Not saved:` with an error, creates no file and keeps `mine` in the editor

#### Scenario: A missing artifact shows as not found until it returns

- **GIVEN** `plan.md` of an active change in the reading view
- **WHEN** its file is deleted, and later returns with `back`
- **THEN** the panel shows `File not found` within 2 seconds of the deletion, and `back` within 2 seconds of the return

### Requirement: Editing and annotating exclude each other

In the reading view, `Edit` SHALL be disabled while the artifact has loaded annotations that were not sent, with the reason `Send or clear the annotations to edit.` Opening the editor from annotation mode without annotations SHALL end that mode. In the editor, the button and the key SHALL always return to the reading view, whatever annotations exist. There, annotation mode SHALL NOT start, and its shortcut SHALL show the message `Return to the reading view to annotate.`

#### Scenario: Unsent annotations block the editor

- **GIVEN** `plan.md` with one unsent annotation, outside annotation mode, and a session plan without annotations
- **WHEN** the user presses `leader Shift+M`
- **THEN** the reading view stays, and the message is `Send or clear the annotations to edit.`
- **AND** the tab of the artifact shows the count 1
- **AND** after the user clears the annotations, the same key opens the editor

#### Scenario: An annotation of an agent does not close the editor

- **GIVEN** `proposal.md` in the editor
- **WHEN** an agent adds an annotation to it, and the user goes to `Tasks` and returns
- **THEN** `proposal.md` shows its editor
- **AND** `leader Shift+M` in one case and the `Edit` button in another case return to the reading view
- **AND** `Edit` is disabled there, and clearing the annotation does not open the editor

#### Scenario: The editor blocks annotation mode

- **GIVEN** `plan.md` in the editor
- **WHEN** the user presses `Ctrl+Shift+H`
- **THEN** the editor stays, and the message is `Return to the reading view to annotate.`

### Requirement: Unsaved text of an artifact survives every way out

Leaving an artifact SHALL save it, as `vault-note-editing` defines for a note. The unsaved text SHALL belong to the session of the panel. Before that session is deleted or its worktree is removed, the system SHALL try the save for up to 2 seconds. It SHALL keep one recovery copy of the text that was not saved before the session goes, and SHALL say so. While an artifact has unsaved text, the panel SHALL offer it, also when its change was archived or its file was deleted.

#### Scenario: Switching sessions saves the artifact

- **GIVEN** sessions A and B with the same change in two worktrees, and `proposal.md` of A in the editor
- **WHEN** the user types `!` and switches to B within 100 ms
- **THEN** the file of A holds the `!`, the file of B does not change, and B shows its own text

#### Scenario: Deleting a session with a conflict in an artifact

- **GIVEN** session A with `mine` in the editor of `plan.md` and `agent` in the file
- **WHEN** A is deleted
- **THEN** a recovery copy of that path holds `mine`, and a message says that unsaved text was recovered

#### Scenario: Cleaning up a merged session saves first

- **GIVEN** session A with `!` typed in `plan.md` less than 100 ms ago
- **WHEN** the cleanup of the merged session starts
- **THEN** the file holds the `!` before the worktree is removed

#### Scenario: Quitting with a conflict in an artifact

- **GIVEN** `mine` in the editor of `plan.md`, and `agent` in the file
- **WHEN** the user quits
- **THEN** the file holds `agent`, and a recovery copy of that path holds `mine`

#### Scenario: Coming back to an artifact of an archived change

- **GIVEN** `mine` unsaved in `proposal.md` of the change `demo`, which an agent moved to the archive
- **WHEN** the user switches to session B and back
- **THEN** the panel shows `mine` in the editor with `Keep mine` and `Discard file`, and not `File not found`
- **AND** after `Discard file` it shows `File not found`

#### Scenario: Coming back to a deleted artifact

- **GIVEN** `mine` unsaved in `plan.md`, which an agent deleted, and the change is still active
- **WHEN** the user opens another panel tab and comes back
- **THEN** the Plan tab is still offered, and it shows `mine` and the choice

#### Scenario: One copy when an exit starts during a delete

- **GIVEN** session A with `mine` in the editor of `plan.md` and `agent` in the file, and A is being deleted
- **WHEN** the application quits before the recovery copy ends
- **THEN** exactly one recovery copy of that path holds `mine`

### Requirement: The keyboard stays with the spec panel

The focus SHALL stay in the panel when another artifact or spec shows and when the global comment box closes. In a text field of the panel, the arrow keys, `Home`, `End` and the page keys SHALL act on the field. A `Backspace` that the annotations drawer takes SHALL NOT leave the open spec. While a translation shows, the annotate button and its key SHALL answer `Show the original to annotate.`. The first time the editor of an artifact opens, its cursor SHALL follow the rule of a vault note.

#### Scenario: Another artifact keeps the focus in the panel

- **GIVEN** the proposal of a change with tasks and a spec, with the focus in the reading view
- **WHEN** the user presses `Shift+ArrowLeft`
- **THEN** the tasks show and the focus is in the panel
- **WHEN** the user opens the list of specs and presses `Enter` on one
- **THEN** that spec shows and the focus is in the panel

#### Scenario: The global comment box keeps its keys and gives the focus back

- **GIVEN** the global comment box open over a long artifact
- **WHEN** the user presses `ArrowUp`, `ArrowDown`, `Home` or `End` in it
- **THEN** the panel does not take the key
- **WHEN** the user presses `Escape`, or `Ctrl+Enter` with a comment
- **THEN** the box closes and the focus is in the panel

#### Scenario: Deleting an annotation from the drawer keeps the spec open

- **GIVEN** an open spec with one annotation and the focus in the annotations drawer
- **WHEN** the user presses `Backspace`
- **THEN** the spec stays open

#### Scenario: Annotate says why it is off during a translation

- **GIVEN** the translation of a proposal shows
- **WHEN** the user presses `Ctrl+Shift+H`
- **THEN** a message says `Show the original to annotate.` and annotation mode stays off
