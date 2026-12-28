## MODIFIED Requirements

### Requirement: Hot reload of pinned notes
The system SHALL watch the pinned notes of all sessions. On a change to a pinned note, the system SHALL offer an explicit "re-inject updated version" action for that session and note. The system SHALL NOT re-inject by itself: a change SHALL never silently alter the context of a running agent. While the editor of that note is on the screen in Nergal, the offer SHALL wait. After the editor leaves the screen and its last save ends, the system SHALL show one offer per session for all the changes made meanwhile. It SHALL NOT show the offer for a session that stopped or that no longer pins the note.

#### Scenario: Edited pinned note offers re-injection

- **WHEN** a pinned note is modified on disk while its session is running
- **THEN** the system SHALL show an explicit re-inject action for that session and note
- **AND** no re-injection SHALL happen until the user invokes it

#### Scenario: Re-inject writes the refreshed note to the live session

- **WHEN** the user invokes the re-inject action for a changed note
- **THEN** the system SHALL read the note again and write a single labeled block into the live session

#### Scenario: The re-inject offer waits for the editor

- **GIVEN** a note pinned to a running session, open in its editor
- **WHEN** the user makes two edits that are saved, types a third one and returns to the reading view within 100 ms
- **THEN** no offer SHALL show while the editor is open
- **AND** exactly one offer SHALL show, after the third edit is in the file

### Requirement: Obsidian reading panel
The system SHALL provide a right panel for vault notes inside Nergal. A top bar icon and `Ctrl+Shift+O` SHALL open it, and both SHALL be offered only when a vault is configured. The panel SHALL present the pinned notes of the active session and a vault finder that follows a query. It SHALL render a selected note with its markdown and wikilinks. It SHALL let the user edit the text of a note as `vault-note-editing` defines. It SHALL NOT offer a graph view or a backlinks view, and it SHALL offer `Open in Obsidian` for them. The panel SHALL use the pinned notes of the session, without a separate list.

#### Scenario: Open the panel and read a pinned note

- **WHEN** the user opens the Obsidian panel for a session that has pinned notes
- **THEN** the panel SHALL list those pinned notes
- **AND** selecting one SHALL render its body with its markdown and wikilinks
- **AND** a path outside the configured vault SHALL be refused

#### Scenario: Finder scope defaults to whole vault and toggles to the configured subdir

- **WHEN** the user types a query in the panel's vault finder
- **THEN** the search SHALL default to the whole vault
- **AND** pressing `Ctrl+D` SHALL toggle the scope to the configured search folder
- **AND** when no search folder is configured `Ctrl+D` SHALL do nothing
- **AND** this behavior SHALL match the existing vault search dialog

#### Scenario: Wikilink navigates within the panel

- **WHEN** the user clicks a `[[wikilink]]` in a note rendered in the panel
- **THEN** the system SHALL resolve the link to a vault note and show that note in the reading view of the same tab
- **AND** holding Ctrl or Cmd while clicking SHALL open the note in Obsidian instead
- **AND** when the link has no existing note the system SHALL open Obsidian

#### Scenario: Pinning from the panel feeds the injection set

- **WHEN** the user pins a note from the panel's finder
- **THEN** the note SHALL be added to the pinned notes of the session
- **AND** subsequent spawns SHALL include it in the injected context, subject to the injection tier of the agent

#### Scenario: Panel entry point hidden without a vault

- **WHEN** no vault is configured for the active session
- **THEN** the top bar entry of the panel SHALL NOT be shown
