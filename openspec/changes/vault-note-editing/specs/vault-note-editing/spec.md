## ADDED Requirements

### Requirement: Reading view and editor of a vault note

The system SHALL show an open vault note in one of two views: a rendered reading view and an editor. A note SHALL open in the reading view. An `Edit` button in the header and `leader Shift+M` SHALL switch between the two views. The key SHALL act on the note of the active panel tab, except while the scratchpad has the focus. Both views SHALL show the same text, unsaved text included. When the switch starts with the focus in the panel, the shown view SHALL take the focus. An agent SHALL NOT switch the view.

#### Scenario: A note opens in the reading view

- **GIVEN** a vault note with the text `# Plan`
- **WHEN** the user opens it in the panel
- **THEN** the panel shows a heading `Plan` and no editor
- **AND** the `Edit` button is not pressed

#### Scenario: The key switches to the editor and back

- **GIVEN** the note `# Plan` in the reading view, with the focus in the panel
- **WHEN** the user presses `leader Shift+M`, types `X` at the end and presses `leader Shift+M` again
- **THEN** the editor takes the focus after the first press
- **AND** the reading view shows the heading `PlanX` and has the focus after the second press

#### Scenario: Undo and cursor survive the reading view

- **GIVEN** the text `ab` in the editor, where the user typed `c` after `a`
- **WHEN** the user switches to the reading view and back, and presses `Ctrl+Z`
- **THEN** the cursor was still after `c`, and the text is `ab` again

#### Scenario: Undo never crosses two notes

- **GIVEN** note A with the edit `A1` made in its editor, now in the reading view, with a wikilink to note B that holds `bee`
- **WHEN** the user follows the link, types `!` in the editor of B and presses `Ctrl+Z` three times
- **THEN** B shows `bee`, and no text of A reaches the editor or the file of B

#### Scenario: The editor stays open across a tab switch

- **GIVEN** note A in the editor, in one tab, and note B in another tab
- **WHEN** the user goes to the tab of B and returns to the tab of A
- **THEN** A shows its editor, and B showed its reading view
- **AND** when the file of A was deleted while B was active, A says that the note no longer exists, and shows its reading view once the file returns

#### Scenario: The scratchpad keeps the key while it has the focus

- **GIVEN** a note in the reading view and the focus in the scratchpad
- **WHEN** the user presses `leader Shift+M`
- **THEN** the scratchpad changes between live preview and source, and the note stays in the reading view

#### Scenario: An agent does not open the editor

- **GIVEN** a note in the reading view as the active tab
- **WHEN** an agent runs the action of `leader Shift+M`
- **THEN** the note stays in the reading view, and the answer says that the action had no effect

### Requirement: Live preview in the note editor

The editor of a vault note SHALL use the live preview and the mode of the scratchpad. A change of the mode SHALL apply to both. The header SHALL offer the mode button only while the editor shows. A frontmatter block at the start of the note SHALL show as source in both modes. `Ctrl+click` on a link in the editor SHALL open it: a web address in the browser, a wikilink in Obsidian.

#### Scenario: The note editor follows the live preview mode

- **GIVEN** the live preview is on, and the note `text` then `## Two` is in the editor with the cursor on line 1
- **WHEN** the user presses the mode button
- **THEN** line 2 changes from a heading without `##` to the plain text `## Two`
- **AND** the scratchpad shows plain source too

#### Scenario: Frontmatter shows as source

- **GIVEN** the live preview is on, and a note starts with `---`, `tags: a`, `---` and then `# Plan`
- **WHEN** the editor shows it with the cursor on the last line
- **THEN** the first three lines show their characters without a rule, a heading style, bold text or a heading color
- **AND** the same is true in plain source

#### Scenario: Links open from the editor

- **GIVEN** a note with `[[Other]]` and `[site](https://example.com)` in the editor
- **WHEN** the user does `Ctrl+click` on each one
- **THEN** Obsidian opens `Other`, and the browser opens `https://example.com`

### Requirement: Autosave of a vault note

The system SHALL save a vault note 300 ms after the last key. `Ctrl+S` SHALL save at once. A save SHALL replace the file as a whole, so a failed save leaves the old file. Text that the user did not edit SHALL keep its bytes, frontmatter and line endings included. Showing a note, a view switch and a mode change SHALL NOT write.

#### Scenario: An edit is saved after a pause

- **GIVEN** a note with the text `one` in the editor
- **WHEN** the user types ` two` and stops for 300 ms
- **THEN** the file holds `one two`, and it was written once

#### Scenario: An edit of the body keeps the frontmatter bytes

- **GIVEN** a file with the bytes `---\r\ntags:   [a]\r\n---\r\nBody\r\n`
- **WHEN** the user adds `!` after `Body`
- **THEN** the file holds `---\r\ntags:   [a]\r\n---\r\nBody!\r\n`

#### Scenario: Showing a note never writes it

- **GIVEN** a note in the reading view
- **WHEN** the user opens the editor, changes the live preview mode, returns to the reading view and closes the tab
- **THEN** no write of the note happens

#### Scenario: Ctrl+S saves a note at once

- **GIVEN** a note with the text `one` in the editor
- **WHEN** the user types `!` and presses `Ctrl+S` within 100 ms
- **THEN** the write of `one!` starts before the 300 ms end

### Requirement: Outside changes of an open vault note

The system SHALL notice an outside change of the shown note within 2 seconds. After a failed save, the next save SHALL do this check instead. Without unsaved text, the view SHALL show the new text. With unsaved text, the system SHALL write nothing, SHALL say that the note changed on disk and SHALL offer `Keep mine` and `Load disk version`. Each save SHALL compare the file with the text it expects, and SHALL treat a difference in the same way. A deleted note SHALL NOT come back without `Keep mine`. A note whose file is gone SHALL NOT be editable, and SHALL show in the reading view when the file returns. A folder or vault that cannot be read SHALL count as an error, not as a deletion.

#### Scenario: An outside change shows without unsaved text

- **GIVEN** a note with the text `old`, shown once in the reading view and once in the editor
- **WHEN** Obsidian writes `new` to the file
- **THEN** each view shows `new` within 2 seconds, and nothing is written

#### Scenario: An outside change with unsaved text asks

- **GIVEN** the file holds `old`, and the editor holds the unsaved text `mine`
- **WHEN** Obsidian writes `theirs`
- **THEN** the panel shows `This note changed on disk. Autosave is paused.` with `Keep mine` and `Load disk version`
- **AND** the file still holds `theirs` after 5 seconds, and the editor holds `mine`

#### Scenario: The file changes right before a save

- **GIVEN** the editor holds `mine`, and the file changed from `old` to `theirs` with no report yet
- **WHEN** the save starts
- **THEN** the file still holds `theirs`, and the panel shows the same choice

#### Scenario: The user picks a version of a note

- **GIVEN** the choice between `mine` in the editor and `theirs` in the file
- **WHEN** the user presses `Keep mine` in one case, and `Load disk version` in another case
- **THEN** the file holds `mine` in the first case
- **AND** the editor shows `theirs` in the second case, and the file does not change

#### Scenario: A deleted note without unsaved text

- **GIVEN** a note without unsaved text in the editor, which has the focus
- **WHEN** its file is deleted
- **THEN** the panel shows `This note no longer exists.` instead of the text within 2 seconds, and no file is created
- **AND** the keys `p`, `o` and `x` that the user types then change no text, no pin, and open nothing
- **AND** when the file returns with the text `back`, the reading view shows `back` within 2 seconds

#### Scenario: An editor off screen takes no text

- **GIVEN** a note in the editor
- **WHEN** the user returns to the reading view, or the file is deleted
- **THEN** the hidden editor is not editable, and it is again once the editor shows

#### Scenario: A deleted note with unsaved text

- **GIVEN** the editor holds the unsaved text `mine`, and the file is deleted
- **WHEN** the panel shows `This note was deleted. Autosave is paused.`
- **THEN** no file exists until the user presses `Keep mine`, which creates it with `mine`
- **AND** pressing `Discard note` instead drops the text, creates no file and shows `This note no longer exists.`
- **AND** a file that returns later with the text `back` shows in the reading view within 2 seconds

#### Scenario: A deleted note returns with its old text

- **GIVEN** the editor holds the unsaved text `mine` over a file that held `old`, and the panel says that the note was deleted
- **WHEN** the file returns with the text `old`
- **THEN** the notice goes away within 2 seconds, and the file holds `mine` after the autosave

#### Scenario: An unreachable vault is not a deletion

- **GIVEN** the editor holds the unsaved text `mine`
- **WHEN** the vault folder cannot be read and a save starts
- **THEN** the panel shows `Not saved:` with the error, and the editor keeps `mine`
- **AND** the panel does not say that the note was deleted

### Requirement: Unsaved text of a vault note survives every way out

Leaving a note SHALL save it. A closed tab whose text cannot be saved SHALL keep that text in memory while the app runs, and SHALL say so in a message that stays. Opening the note again SHALL show that text with its choice. A quit SHALL try the save for up to 2 seconds, and SHALL then keep a recovery copy of the text that was not saved.

#### Scenario: Leaving a note saves it

- **GIVEN** a note with the text `one` in the editor
- **WHEN** the user types `!` and closes the tab within 100 ms
- **THEN** the file holds `one!`

#### Scenario: Closing a note with a conflict keeps its text

- **GIVEN** the note `Plan` with `mine` in the editor and `theirs` in the file
- **WHEN** the user closes the tab, and later opens the note again
- **THEN** a message says `Plan changed on disk` after the close, and it stays until the note opens
- **AND** the reopened note shows `mine` and the choice, and the file still holds `theirs`

#### Scenario: Closing a note after its choice showed keeps the message

- **GIVEN** the note `Plan` with `mine` in the editor, `theirs` in the file and the choice already on screen
- **WHEN** the user closes the tab
- **THEN** a message says `Plan changed on disk` and stays until the note opens

#### Scenario: Quitting right after an edit of a note

- **GIVEN** a note with the text `one` in the editor
- **WHEN** the user types `!` and quits within 100 ms
- **THEN** the file holds `one!`, and there is no recovery copy

#### Scenario: Quitting with a conflict in a note

- **GIVEN** a note with `mine` in the editor and `theirs` in the file
- **WHEN** the user quits
- **THEN** the file holds `theirs`, and a recovery copy of that path holds `mine`

### Requirement: Keys go only to the focused surface

When the focus leaves a text editor of the app for another element, the keys SHALL change no text of that editor, whatever the last click was on.

#### Scenario: Keys never reach an editor that lost the focus

- **GIVEN** the user pressed the `Edit` button with the mouse and typed one letter
- **WHEN** the user opens the file picker with its shortcut and types `abc`
- **THEN** the text of the editor and the file do not change

### Requirement: What can be edited in the vault

The system SHALL edit only files with the extension `.md` whose real location is inside the vault configured for the workspace. A save SHALL NOT create a folder. Issue notes, `FRI-<number>.md` in a folder named `Linear`, SHALL be read-only in this view. A note whose line endings are mixed SHALL be read-only in this view. When a note is read-only, the `Edit` button SHALL be disabled and SHALL give the reason, and the key SHALL show that reason in a message. A note that could not be read SHALL NOT be editable.

#### Scenario: An issue note is read-only

- **GIVEN** the vault note `Projects/Demo/Linear/FRI-7.md`
- **WHEN** the user presses `leader Shift+M` on it
- **THEN** the reading view stays, and a message says `Issue notes are edited in the Linear panel.`
- **AND** a write request for that file, or for a link to it, is refused and the file does not change

#### Scenario: A note with mixed line endings is read-only

- **GIVEN** a file with the bytes `a\r\nb\nc`
- **WHEN** the user opens it
- **THEN** the `Edit` button is disabled with the reason `This note mixes line endings. Edit it in Obsidian.`

#### Scenario: A write outside the vault is refused

- **GIVEN** a vault with the note `a.md`, a link `out.md` to a file outside the vault, and a file `data.json`
- **WHEN** writes are requested for `../x.md`, `out.md` and `data.json`
- **THEN** each one is refused, and no file inside or outside the vault changes

#### Scenario: A write compares the file first

- **GIVEN** `a.md` holds `theirs`, and `gone.md` does not exist
- **WHEN** a write of `mine` that expects `old` is requested for each one
- **THEN** the first answer carries `theirs`, and the second one says that the file is missing
- **AND** `a.md` still holds `theirs`, and `gone.md` still does not exist

#### Scenario: A note that cannot be read is not editable

- **GIVEN** a note whose bytes are not valid text
- **WHEN** the user opens it and presses `leader Shift+M`
- **THEN** the panel shows `Could not open the note:` with the error, and there is no editor

### Requirement: The note view keeps the reader's place and serves the keyboard

The reading view SHALL show the frontmatter of a note as a block of source. The first time the editor of a note opens, its cursor SHALL be at the first block visible in the reading view, or at the start of the note when that block cannot be told, never at the end. Back in the reading view, the note SHALL show at the position it had. The choices of a save notice SHALL be reachable with the keyboard, from the editor with `Ctrl+M` and `Shift+Tab`, and from the reading view with `Shift+Tab`. A notice that appears over the editor SHALL NOT move the line under the cursor, unless the cursor is on the first lines of the view.

#### Scenario: Frontmatter does not show as a heading

- **GIVEN** a note that starts with `---`, `type: note`, `tags: [a, b]`, `---`
- **WHEN** it shows in the reading view
- **THEN** `type: note` shows in a block of source, with no heading and no rule made from it

#### Scenario: The editor opens where the reader was

- **GIVEN** a note `# One`, `two`, `three`, `four`, scrolled so that `three` is the first block on screen
- **WHEN** the user presses `Edit`
- **THEN** the cursor is at the start of `three`
- **WHEN** no block can be told
- **THEN** the cursor is at the start of the note

#### Scenario: The reading view keeps its position

- **GIVEN** a note scrolled down in the reading view
- **WHEN** the user presses `Edit` and then `Edit` again
- **THEN** the reading view is scrolled as before

#### Scenario: Keep mine is reachable with the keyboard

- **GIVEN** a note whose file changed while it holds unsaved text
- **WHEN** the user presses `Ctrl+M` and `Shift+Tab` two times in the editor
- **THEN** the focus is on `Keep mine`
- **WHEN** the reading view has the focus instead and the user presses `Shift+Tab` two times
- **THEN** the focus is on `Keep mine`
