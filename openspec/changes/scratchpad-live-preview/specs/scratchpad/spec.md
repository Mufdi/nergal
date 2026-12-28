## MODIFIED Requirements

### Requirement: Atomic autosave

An edit SHALL reach the file after 300 ms without typing, through a replacement of the whole file. No reader SHALL see a partly written note. A temporary file that a killed save left behind SHALL be removed at the next start.

#### Scenario: Debounced autosave

- **GIVEN** the note `t1` holds `one` and is open
- **WHEN** the user types ` more` at its end
- **THEN** the file holds `one` 299 ms after the last key and `one more` 300 ms after it, with one write

#### Scenario: Crash recovery

- **GIVEN** the scratchpad folder holds `.scratch-deadbeef.md.tmp`, `.nergal-save-0123.tmp`, `notes.tmp` and one note
- **WHEN** the application starts
- **THEN** the first two files are gone, and `notes.tmp` and the note stay

### Requirement: Filesystem watcher with own-write tracking

The system SHALL watch the scratchpad folder, not its subfolders, and SHALL report a change of a note at most once per 200 ms. It SHALL ignore files that are not notes, the trash, dotfiles, and files over 1 MB. The editor SHALL show the text on disk whenever the note has no unsaved text. The cursor SHALL stay at the same text, and undo SHALL keep only the edits of the user. The watcher SHALL report every change of a note, a write of the editor included. The editor SHALL tell its own writes apart by comparing the file with the text it last read or wrote, so a report of its own write has no effect.

#### Scenario: External edit refreshes a clean buffer

- **GIVEN** `t1` is open with `one` and `two` on two lines, no unsaved text, and the cursor at the end of `two`
- **WHEN** an outside tool writes the three lines `zero`, `one`, `two`
- **THEN** the editor shows the three lines with the cursor at the end of `two`
- **AND** the application writes nothing in the next 300 ms

#### Scenario: External edit on a dirty buffer raises a soft conflict

- **GIVEN** `t1` was read as `one` and the editor holds the unsaved text `one mine`
- **WHEN** an outside tool writes `one theirs`
- **THEN** the notice `This note changed on disk. Autosave is paused.` shows with the buttons `Keep mine` and `Load disk version`
- **AND** the editor holds `one mine` and the file still holds `one theirs` after 300 ms

#### Scenario: Own-writes are suppressed

- **GIVEN** the editor wrote `ab` to `t1`, and the user then typed `c`
- **WHEN** the watcher reports the write of `ab`
- **THEN** the editor holds `abc`, no notice shows, and the file holds `abc` 300 ms after the key

#### Scenario: A return to an earlier text is an outside change

- **GIVEN** the editor wrote `a` and then `ab` to `t1`, and has no unsaved text
- **WHEN** an outside tool writes `a`
- **THEN** the editor shows `a`

#### Scenario: A return to the last text of the editor is an outside change

- **GIVEN** the editor wrote `ab` to `t1`, an outside tool wrote `x`, and the editor shows `x` without unsaved text
- **WHEN** an outside tool writes `ab`
- **THEN** the editor shows `ab`

#### Scenario: A note deleted outside without unsaved text

- **GIVEN** `t1` is open without unsaved text, and the note `t2` exists
- **WHEN** an outside tool deletes the file of `t1`
- **THEN** the tab of `t1` leaves the list, the editor shows `t2`, and no file of `t1` exists after 300 ms

#### Scenario: Typing while a deleted note leaves the list

- **GIVEN** an outside tool deleted the file of the open note `t1`, which holds `one`, and the new list is not back yet
- **WHEN** the user types ` mine` and the list then arrives without `t1`
- **THEN** the tab of `t1` stays, the editor holds `one mine` and the notice `This note was deleted. Autosave is paused.` shows

#### Scenario: Undo after an outside change

- **GIVEN** the user typed `X` after `one` in `t1`, and the file holds `oneX`
- **WHEN** an outside tool writes `zero` and `oneX` on two lines, and the user undoes once
- **THEN** the editor shows `zero` and `one` on two lines

## ADDED Requirements

### Requirement: The user picks the version of a conflict

While the text of a note and its file conflict, the system SHALL NOT write the note until the user picks a version. `Keep mine` SHALL write the text of the editor over the version of the disk that the conflict reported. `Load disk version` SHALL show the text of the disk, and one undo SHALL bring back exactly the text that it replaced. For a deleted file the choices SHALL be `Keep mine` and `Discard note`. After a choice, the keyboard focus SHALL be in the editor. Two equal texts SHALL NOT be a conflict.

#### Scenario: Keep mine writes the editor text

- **GIVEN** a conflict between the editor text `one mine` and the disk text `one theirs`
- **WHEN** the user clicks `Keep mine`
- **THEN** the file holds `one mine`, the notice is gone and the editor has the focus

#### Scenario: Load disk version shows the disk text

- **GIVEN** a conflict between the editor text `one mine` and the disk text `one theirs`
- **WHEN** the user clicks `Load disk version`
- **THEN** the editor shows `one theirs`, the notice is gone, the editor has the focus and the application writes nothing

#### Scenario: Undo after Load disk version

- **GIVEN** the user typed ` mine` after `one` in `t1`, the disk text is `one theirs`, and the user clicked `Load disk version`
- **WHEN** the user undoes once
- **THEN** the editor holds `one mine`, and one redo shows `one theirs` again

#### Scenario: The disk changes again before the choice

- **GIVEN** a conflict with the disk text `one theirs`, and the file now holds `one again` without a report of the watcher yet
- **WHEN** the user clicks `Keep mine`
- **THEN** the file holds `one again`, the editor holds `one mine` and the notice still shows
- **AND** a second click on `Keep mine` writes `one mine`

#### Scenario: Equal texts are not a conflict

- **GIVEN** `t1` was read as `one` and the editor holds the unsaved text `one!`
- **WHEN** an outside tool writes `one!`
- **THEN** no notice shows, the tab has no unsaved mark and the application writes nothing

#### Scenario: Keep mine restores a deleted note

- **GIVEN** the editor holds the unsaved text `one mine` of `t1`
- **WHEN** an outside tool deletes the file, and the user clicks `Keep mine` in the notice `This note was deleted. Autosave is paused.`
- **THEN** the tab of `t1` stayed in the list the whole time, and the file exists again with `one mine`

#### Scenario: Discard note drops a deleted note

- **GIVEN** the notice of a deleted note shows for `t1`, and the note `t2` exists
- **WHEN** the user clicks `Discard note`
- **THEN** the tab of `t1` is gone, the editor of `t2` has the focus and no file of `t1` exists

#### Scenario: A discarded note leaves no message

- **GIVEN** a note with unsaved text whose file was deleted
- **WHEN** the user presses `Discard note`
- **THEN** no message about that note shows

#### Scenario: Discard note on the only note

- **GIVEN** the notice of a deleted note shows for `t1`, which is the only note
- **WHEN** the user clicks `Discard note`
- **THEN** exactly one new empty note exists, and it is the active one

#### Scenario: A conflict after a failed save

- **GIVEN** the notice `Not saved: disk full` shows for `t1`, whose editor holds `one mine`
- **WHEN** an outside tool writes `one theirs`
- **THEN** the conflict notice shows, and `Not saved: disk full` does not

#### Scenario: Keep mine after the conflict is gone

- **GIVEN** the disk went back to the known text, so `t1` has no conflict, and its unsaved text `one mine` waits for its save
- **WHEN** a late `Keep mine` arrives, and 300 ms pass
- **THEN** the file holds `one mine`

### Requirement: A write never replaces unseen text

Every write of a note SHALL carry the text it expects on disk. The system SHALL compare it with the file at write time, and SHALL leave a file with any other text as it is. This SHALL hold for the editor and for the scratchpad commands of agents. One note SHALL have at most one write in progress. A failed write SHALL keep the text in the editor and name the error.

#### Scenario: A write with stale expected text leaves the file

- **GIVEN** the file of `t1` holds `new`
- **WHEN** a write of `mine` expects `old`
- **THEN** the file holds `new`, and the answer says that the file changed and carries `new`

#### Scenario: A write to a missing note creates nothing

- **GIVEN** the file of `t1` was deleted
- **WHEN** a write of `mine` expects `old`
- **THEN** no file of `t1` exists, and the answer says that the file is missing

#### Scenario: Two writes at once keep both intentions

- **GIVEN** the file of `t1` holds `a`
- **WHEN** a write of `ab` and a write of `ac` start at the same time, both expecting `a`
- **THEN** exactly one is written, and the other answer says that the file changed and carries the written text

#### Scenario: The disk changes before the watcher reports it

- **GIVEN** `t1` was read as `one`, and its file now holds `one theirs` without a report of the watcher yet
- **WHEN** the user types ` mine` and 300 ms pass
- **THEN** the file holds `one theirs`, the editor holds `one mine` and the conflict notice shows

#### Scenario: Typing during a save

- **GIVEN** the write of `a1` is in progress
- **WHEN** the user types `2`, 300 ms pass and the write of `a1` then ends
- **THEN** a second write starts only after the first one ended, and the file holds `a12`

#### Scenario: An outside change during a save

- **GIVEN** the write of `one mine` reached the disk but its answer is not back
- **WHEN** an outside tool writes `one theirs`, the watcher reports it, and the answer arrives
- **THEN** the editor shows `one theirs` and the file holds `one theirs`

#### Scenario: Typing during a refresh

- **GIVEN** an outside tool wrote `one theirs` and the editor, still at `one`, is reading the file
- **WHEN** the user types ` mine` before the read ends
- **THEN** the editor holds `one mine` and the conflict notice shows

#### Scenario: A late read of an old text is ignored

- **GIVEN** a read of `t1` started while the file held `one`
- **WHEN** the editor saves `one mine` and the read then answers `one`
- **THEN** the editor holds `one mine`, and the file holds `one mine`

#### Scenario: Two reads answer in reverse order

- **GIVEN** `t1` is open with `one` and no unsaved text, an outside tool wrote `two` and then `three`, and each report started a read
- **WHEN** the second read answers `three` first, and the first read answers `two` after it
- **THEN** the editor shows `three`

#### Scenario: An agent write meets a change after its read

- **GIVEN** an agent appends `b` to `t1`, and the command already read `a` from the file
- **WHEN** an outside tool writes `ax` before the command writes
- **THEN** the command answers `tab_changed` and the file holds `ax`

#### Scenario: An agent write meets a deletion after its read

- **GIVEN** an agent appends `b` to `t1`, and the command already read `a` from the file
- **WHEN** an outside tool deletes the file before the command writes
- **THEN** the command answers `tab_changed` and no file of `t1` exists

#### Scenario: A failed save keeps the text

- **GIVEN** the disk refuses a write with the error `disk full`
- **WHEN** the user types ` more` after `one` and 300 ms pass
- **THEN** the notice `Not saved: disk full` shows and the editor holds `one more`
- **AND** the next key starts a new write after 300 ms

#### Scenario: A note over the size limit is not written

- **GIVEN** the file of `t1` holds `one`
- **WHEN** a write carries 1,048,577 bytes, one more than the size a note may have to show in the list
- **THEN** the write fails with `the note is larger than 1 MB` and the file holds `one`

#### Scenario: Line endings are kept

- **GIVEN** the file of `t1` holds the bytes `a\r\nb`
- **WHEN** the user types `!` at the end and 300 ms pass
- **THEN** the file holds the bytes `a\r\nb!`

### Requirement: Unsaved text survives every way out

The system SHALL save the unsaved text of a note, into that note, before its editor goes away. Text that cannot be saved because of a conflict or an error SHALL stay in memory with its notice, and its tab SHALL carry a mark. The system SHALL NOT drop that text until the user confirms it with `Close without saving`, `Discard note` or `Load disk version`. A quit SHALL save the text or leave a recovery copy.

#### Scenario: A tab switch right after typing

- **GIVEN** the notes `t1` with `one` and `t2` with `two`
- **WHEN** the user types ` more` in `t1` and switches to `t2` after 100 ms
- **THEN** the file of `t1` holds `one more` and the file of `t2` holds `two`

#### Scenario: Closing the panel right after typing

- **GIVEN** `t1` is open with `one`
- **WHEN** the user types ` more` and presses `Esc` after 100 ms
- **THEN** the file holds `one more`

#### Scenario: A theme change keeps the edit

- **GIVEN** the user typed ` more` after `one` less than 300 ms ago, and the cursor is at position 5
- **WHEN** the theme changes from dark to light
- **THEN** the editor holds `one more` with the cursor at position 5, and one undo gives `one`

#### Scenario: A conflict waits in its tab

- **GIVEN** `t1` has a conflict between `one mine` and `one theirs`
- **WHEN** the user switches to `t2` and back to `t1`
- **THEN** the tab of `t1` had the label `changed on disk` meanwhile, the notice shows again, the editor holds `one mine` and the file holds `one theirs`

#### Scenario: Closing a tab saves first

- **GIVEN** the user typed ` more` after `one` in `t1` 100 ms ago
- **WHEN** the user closes the tab and restores it
- **THEN** the restored note holds `one more`

#### Scenario: Closing a tab with a conflict asks

- **GIVEN** `t1` has a conflict and holds the text `one mine`
- **WHEN** the user closes the tab
- **THEN** the tab stays, it is the active one, and its notice now has the button `Close without saving`
- **AND** a second close request changes nothing, and a click on the button moves the note with `one theirs` to the trash

#### Scenario: Close without saving on the only note

- **GIVEN** `t1` is the only note, has a conflict, and its close was refused
- **WHEN** the user clicks `Close without saving`
- **THEN** exactly one new empty note exists, and it is the active one

#### Scenario: Closing a tab after a failed save asks

- **GIVEN** the notice `Not saved: disk full` shows for `t1`, whose file holds `one` and whose editor holds `one more`
- **WHEN** the user closes the tab and the save fails again
- **THEN** the tab stays, it is the active one, and the notice of the error has the button `Close without saving`
- **AND** a click on the button moves the note with `one` to the trash and closes the tab

#### Scenario: Quitting right after typing

- **GIVEN** the user typed ` more` after `one` in `t1` 100 ms ago
- **WHEN** the user closes the application window
- **THEN** the file holds `one more` when the window goes away

#### Scenario: Quitting with a conflict

- **GIVEN** `t1` has a conflict between `one mine` and `one theirs`
- **WHEN** the user closes the application window
- **THEN** the file holds `one theirs`, and a recovery copy with `one mine` is announced at the next start

#### Scenario: Changing the folder with unsaved text

- **GIVEN** the user typed ` more` after `one` in `t1` 100 ms ago, in the folder `A`
- **WHEN** the user applies the folder `B` in Settings
- **THEN** the note in `A` holds `one more` before the change of folder starts

#### Scenario: Changing the folder with a conflict

- **GIVEN** `t1` has a conflict in the folder `A`
- **WHEN** the user applies the folder `B` in Settings
- **THEN** the folder stays `A`, and a toast says `A scratchpad note has unsaved text. Resolve it first.`

### Requirement: Notes are edited only after they are read

The editor of a note SHALL appear only after its text was read. A text added from outside the editor SHALL be added to the current text of the note, unsaved text included.

#### Scenario: An unreadable note is not editable

- **GIVEN** reading `t1` fails with `permission denied`
- **WHEN** the user opens `t1`
- **THEN** `Could not open the note: permission denied` shows, no editor shows and the application writes nothing

#### Scenario: The reason of a failed read

- **GIVEN** the file of `t1` is not valid UTF-8
- **WHEN** the application reads `t1`
- **THEN** the error names the cause `stream did not contain valid UTF-8`, not only the path

#### Scenario: A citation into a note that was never opened

- **GIVEN** the file of `t1` holds `one`, and the panel was not opened since the start
- **WHEN** the user cites the vault note `Plan` in the scratchpad
- **THEN** the file holds the lines `one` and `> Source: [[Plan]]`

#### Scenario: A citation into a note with unsaved text

- **GIVEN** `t1` is open and the editor holds the unsaved text `one mine`
- **WHEN** the user cites the vault note `Plan` in the scratchpad
- **THEN** the editor and the file hold the lines `one mine` and `> Source: [[Plan]]`

### Requirement: Live preview of markdown

In live preview the editor SHALL style headings, bold, italic, strikethrough, inline code, fenced code, lists, task boxes, quotes, links, wikilinks and rules in place. It SHALL hide their markup symbols, except on each line that the cursor or a selection touches. It SHALL NOT change a character of the note. It SHALL NOT load an image. Any other text SHALL show as source. The work per update SHALL depend on the visible part of the note, not on its length.

#### Scenario: A heading shows while it is typed

- **GIVEN** an empty note in live preview
- **WHEN** the user types `## TEXT`
- **THEN** the line has the style of a level 2 heading and shows `## TEXT`, and the file holds `## TEXT` after 300 ms

#### Scenario: Symbols follow the cursor

- **GIVEN** a note with the lines `## T`, `**b**` and `end` in live preview
- **WHEN** the cursor is on line 3, then on line 1, and then a selection covers lines 1 and 2
- **THEN** lines 1 and 2 show `T` and `b`, then `## T` and `b`, then `## T` and `**b**`

#### Scenario: Inline constructs

- **GIVEN** the cursor on another line
- **WHEN** a line holds `**b** *i* ~~s~~` followed by a space and `x*y` between backticks
- **THEN** it shows `b i s x*y`, with `b` bold, `i` italic, `s` struck through and `x*y` as code

#### Scenario: Block constructs

- **GIVEN** the cursor on another line
- **WHEN** the lines hold `- a`, `1. c`, `- [ ] t`, `- [x] d`, `> q` and `---`, with an empty line before the last one
- **THEN** they show `• a`, `1. c`, an empty box and `t`, a checked box and `d`, `q` with a quote bar, and a horizontal rule

#### Scenario: Fenced code

- **GIVEN** the cursor outside a block that opens with three backticks and `js`, holds `**x**`, and closes with three backticks
- **WHEN** the block shows
- **THEN** its lines show `js`, `**x**` and an empty line, all with the code background

#### Scenario: Links show their text

- **GIVEN** the cursor on another line
- **WHEN** a line holds `[site](https://x.example) [[Note|Alias]] [[Note]] [foo]`
- **THEN** it shows `site Alias Note [foo]`, with `site`, `Alias` and `Note` in the link style
- **AND** the tooltip of `site` names `https://x.example` and `Ctrl+click to open`

#### Scenario: An underline that is being typed

- **GIVEN** a note with the line `text`
- **WHEN** the user types `-` on the line below
- **THEN** `text` has no heading style while the cursor is on the line of `-`, and has the style of a level 2 heading after the cursor moves to another line

#### Scenario: An image is not loaded

- **GIVEN** the cursor on another line
- **WHEN** a line holds `![alt](https://r.example/i.png)`
- **THEN** it shows `alt`, and the editor holds no image element

#### Scenario: Viewing never writes

- **GIVEN** a note with one line of each construct
- **WHEN** the user opens it, moves the cursor through every line and switches the mode twice
- **THEN** the application writes nothing and the note text is the same

#### Scenario: A long note styles only what shows

- **GIVEN** a note with 20,000 lines of the form `## H1`, `## H2` and so on
- **WHEN** it opens in live preview
- **THEN** fewer than 200 lines are styled

#### Scenario: A press does not move the text

- **GIVEN** line 1 holds `## T` and the cursor is on line 3
- **WHEN** the user presses the mouse button on line 1 and releases it
- **THEN** line 1 shows `T` until the release and `## T` after it

#### Scenario: A drag over a whole line takes its hidden symbols

- **GIVEN** line 1 holds `## Title`, shown as `Title`, and the cursor is on line 3
- **WHEN** the user drags with the mouse from the start to the end of line 1 and releases
- **THEN** the selection is `## Title`
- **AND** a drag over a part of a line, or a double click on `Title`, selects only what it covered

### Requirement: Switch between live preview and source

Live preview SHALL be on by default. One mode SHALL apply to all notes and SHALL survive a restart. `leader Shift+M` SHALL switch it while the keyboard focus is in the scratchpad panel, and SHALL keep switching the markdown file tab from any other place. A button in the header of the panel SHALL show the mode and switch it. A switch SHALL keep the text, the cursor, the undo history and the focus of the editor. A switch started by an agent SHALL NOT change the scratchpad.

#### Scenario: The key switches the scratchpad

- **GIVEN** a first start with the note lines `## T` and `end`, the cursor on line 2, and the markdown file tab `a.md` in Source
- **WHEN** the user presses `leader Shift+M` in the editor of the scratchpad, twice
- **THEN** line 1 shows `T`, then `## T` without a heading size, then `T` again, and `a.md` stays in Source

#### Scenario: The key outside the scratchpad

- **GIVEN** the scratchpad is open in live preview, and the focus is in the markdown file tab `a.md` in Source
- **WHEN** the user presses `leader Shift+M`
- **THEN** `a.md` shows Preview and the scratchpad stays in live preview

#### Scenario: The button switches the mode

- **GIVEN** the scratchpad in live preview, with `one` typed in an empty note and the cursor at position 2
- **WHEN** the user clicks the button `Live preview`, which shows as pressed
- **THEN** it shows as not pressed, the editor has the focus with the cursor at position 2, and one undo empties the note

#### Scenario: The mode survives a restart

- **GIVEN** the user switched the scratchpad to source
- **WHEN** the application starts again and the user opens the scratchpad
- **THEN** the button `Live preview` shows as not pressed

#### Scenario: An agent does not switch the scratchpad

- **GIVEN** the focus is in the scratchpad in live preview, and no markdown file tab is active
- **WHEN** an agent runs `ui.action` with `toggle-markdown-preview`
- **THEN** the scratchpad stays in live preview, and the answer has `effect: false`

### Requirement: Links in a note open with Ctrl+click

In both modes, `Ctrl+click` on a markdown link, a bare web address or a wikilink SHALL open it, and a click without `Ctrl` SHALL only place the cursor. An `http`, `https`, `mailto` or `tel` address SHALL open in the application of the system for it. An `obsidian` address SHALL open the note in Obsidian. No other address SHALL open. A link in live preview SHALL show its address and `Ctrl+click to open` as a tooltip.

#### Scenario: Ctrl+click opens an address

- **GIVEN** a line with `[site](https://x.example/a) https://y.example/b.`
- **WHEN** the user clicks `site` with `Ctrl`, and then the second address with `Ctrl`, in live preview and in source
- **THEN** `https://x.example/a` and `https://y.example/b` open in the browser in each mode

#### Scenario: Ctrl+click opens a wikilink

- **GIVEN** the vault `V` and an open scratchpad note with the line `[[Note|Alias]] [site](https://x.example)`
- **WHEN** the user clicks `Alias` and then `site` with `Ctrl`, in live preview and in source
- **THEN** `obsidian://open?vault=V&file=Note` and `https://x.example` open in each mode

#### Scenario: A plain click and an unsafe address open nothing

- **GIVEN** a line with `[a](https://x.example)`, `[b](javascript:alert(1))` and `[c](file:///etc/passwd)`
- **WHEN** the user clicks `a` without `Ctrl`, and `b` and `c` with `Ctrl`
- **THEN** nothing opens
