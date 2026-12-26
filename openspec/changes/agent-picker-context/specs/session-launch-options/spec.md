## MODIFIED Requirements

### Requirement: Agent picker is the launch-options surface

The agent picker modal SHALL open on every session creation, even with one installed agent. Below the agent cards it SHALL list the options of the selected agent: one check row per preset (one at a time; re-selecting clears it), an "allow skip in cycle" toggle when supported (disabled under Bypass), and a startup-command input.

`←`/`→` SHALL switch agents, `↑`/`↓` SHALL move between rows, `Space` SHALL toggle an option row, and `1–9` on the agent row SHALL create with that agent. `Enter` SHALL create the session, except on these: the add-shell row and a shell suggestion add a shell, a shell's or a pick's remove button removes it, and a context search with typed text picks a result or does nothing.

#### Scenario: Keyboard flow

- **GIVEN** the modal is open with installed agents `claude-code` (presets `plan`, `accept-edits`, `auto`, `bypass`) and `codex`
- **WHEN** the user presses `→`, `←`, `↓`, `Space` and `Enter`
- **THEN** the selection moves to `codex` and back to `claude-code`
- **AND** the session is created once, with agent `claude-code` and permission preset `plan`
- **AND** in a reopened picker, `2` on the agent row creates the session once with agent `codex`

#### Scenario: Options follow the selected agent

- **GIVEN** `claude-code` is selected with "Plan mode" checked, and `codex` supports only `accept-edits` and `bypass`
- **WHEN** the user switches to `codex` and presses `Enter`
- **THEN** the session is created with no launch options

#### Scenario: Zero installed agents skips the modal

- **GIVEN** no agent is detected as installed
- **WHEN** the user submits the session name `alpha`
- **THEN** one session named `alpha` is created with the backend default agent
- **AND** no modal opens

## ADDED Requirements

### Requirement: Agent picker offers session context

The agent picker SHALL show a "Context" section below "Environment shells". The section SHALL offer "Notes to pin" only when the workspace of the new session has a vault. It SHALL offer "Linear issue" only when Linear is configured. With neither, the picker SHALL look and navigate as before.

#### Scenario: Both context rows are offered

- **GIVEN** the workspace vault is `/vault` and the Linear sync state is `ok`
- **WHEN** the picker opens
- **THEN** a "Context" section follows "Environment shells"
- **AND** it shows a "Notes to pin" search and a "Linear issue" search

#### Scenario: Only the configured integration shows its row

- **GIVEN** the workspace vault is `/vault` and the Linear sync state is `no_key`
- **WHEN** the picker opens
- **THEN** the "Context" section shows "Notes to pin" and no "Linear issue" search

#### Scenario: No integration configured leaves the picker unchanged

- **GIVEN** the workspace has no vault and the Linear sync state is `no_key`
- **WHEN** the user presses `↓` 10 times and then `Enter`
- **THEN** no "Context" section exists
- **AND** one environment shell row is added and no session is created

### Requirement: Context searches follow the existing rows in keyboard order

The context searches SHALL come after the add-shell row in `↑`/`↓` order, notes before issue. No existing row SHALL change its position. Focusing a search or a pick's remove button by any means SHALL make its row current. A search that appears late SHALL NOT move the current row to another search or row. `Enter` in an empty context search SHALL create the session, and `Ctrl+Enter` SHALL create it beside.

#### Scenario: Arrow keys reach the context searches after the add-shell row

- **GIVEN** an agent with 4 option rows, no shell suggestions, no environment shells, and both context searches
- **WHEN** the user presses `↓` 7 times from the agent row
- **THEN** the "Notes to pin" search has the focus
- **AND** one more `↓` focuses "Linear issue", a further `↓` stays there, and `↑` twice returns to the add-shell row

#### Scenario: Typing in a clicked context search does not drive the picker

- **GIVEN** the picker just opened with `claude-code` and `codex`, and no option checked
- **WHEN** the user clicks the "Linear issue" search, types `fix 2 1` and presses `←`
- **THEN** the search holds `fix 2 1`, no session is created, `claude-code` stays selected and no option is checked

#### Scenario: Focusing a remove button makes its row current

- **GIVEN** the chip "Alpha" shows and the "Linear issue" search has the focus
- **WHEN** the user presses `Shift+Tab` until "Remove Alpha" has the focus, then presses `↓`
- **THEN** the "Linear issue" search has the focus

#### Scenario: A late notes search does not move the current row

- **GIVEN** Linear is configured, the workspace vault is not read yet, and "Linear issue" has the focus
- **WHEN** the vault read answers `/vault`
- **THEN** "Linear issue" still has the focus
- **AND** `↑` focuses "Notes to pin"

#### Scenario: Enter in an empty context search creates the session

- **GIVEN** the "Notes to pin" search is empty and has the focus
- **WHEN** the user presses `Enter`
- **THEN** the session is created once, focused, with no picked notes and no issue

#### Scenario: Ctrl+Enter in a context search creates beside

- **GIVEN** the "Linear issue" search is empty and has the focus
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** the session is created once with placement beside

### Requirement: The user picks notes and one issue

The user SHALL pick any number of notes and at most one issue. A second issue SHALL replace the first. A note matches by title. An issue matches by identifier or title, ignoring case; an exact identifier match SHALL be listed first and highlighted. `Enter` SHALL pick only a result of the current text. A removal SHALL leave the focus on the search of the same field. Picks SHALL be removable and SHALL be empty each time the picker opens. A key used to pick or remove SHALL NOT create the session.

#### Scenario: Notes are picked with the keyboard

- **GIVEN** the search for `alp` returns `/vault/Projects/Alpha.md` and the search for `bet` returns `/vault/Beta.md`
- **WHEN** the user types `alp`, presses `Enter` when the result shows, then does the same with `bet`
- **THEN** chips "Alpha" and "Beta" show and the picker stays open with no session created

#### Scenario: A second issue replaces the first

- **GIVEN** issues `FRI-101 Fix login` and `FRI-102 Add export` exist
- **WHEN** the user picks `FRI-101` with `Enter` and then types `add exp` and presses `Enter`
- **THEN** only the chip "FRI-102 Add export" shows and no session is created

#### Scenario: Enter with typed text and no result does nothing

- **GIVEN** the search for `zzz` returns no result
- **WHEN** the user types `zzz` in "Notes to pin" and presses `Enter`
- **THEN** no chip shows, the picker stays open and no session is created

#### Scenario: Enter never picks a result of earlier text

- **GIVEN** the search for `al` returned `/vault/Almanac.md` and the search for `alpha` has not answered
- **WHEN** the user extends the text to `alpha` and presses `Enter`
- **THEN** no chip shows and no session is created
- **AND** after `/vault/Alpha.md` answers, `Enter` shows the chip "Alpha"

#### Scenario: A late result of cleared text never opens the list

- **GIVEN** the search for `al` has not answered
- **WHEN** the user clears the text and then `/vault/Almanac.md` answers
- **THEN** no result list opens
- **AND** `Enter` creates the session with no picked notes

#### Scenario: An exact identifier is listed first

- **GIVEN** issues `FRI-120` to `FRI-129` are more recent than `FRI-12`
- **WHEN** the user types `fri-12` in "Linear issue" and presses `Enter`
- **THEN** the chip shows `FRI-12` and no session is created

#### Scenario: The identifier of the picked issue keeps the pick

- **GIVEN** the chip `FRI-12` shows, and `FRI-120` to `FRI-129` exist
- **WHEN** the user types `fri-12` in "Linear issue" and presses `Enter`
- **THEN** the chip still shows `FRI-12`, the search is empty and no session is created

#### Scenario: A composing Enter does not pick

- **GIVEN** the text `fri` shows results in "Linear issue"
- **WHEN** an input method sends `Enter` to finish its composition
- **THEN** no chip shows and no session is created

#### Scenario: A search with text opens its list again on focus

- **GIVEN** `fri-12` shows results in "Linear issue", and the user moves the focus to "Notes to pin"
- **WHEN** the user focuses "Linear issue" again
- **THEN** the results of `fri-12` show and `Enter` picks `FRI-12`

#### Scenario: The add-shell button keeps the keyboard

- **GIVEN** the empty search "Notes to pin" has the focus
- **WHEN** the user presses `Shift+Tab` to "Add environment shell" and then `Enter`
- **THEN** one new shell row shows with the focus and no session is created

#### Scenario: Removing a pick with the keyboard does not create the session

- **GIVEN** the chip "Alpha" shows
- **WHEN** the user focuses "Remove Alpha" and presses `Enter`
- **THEN** the chip is gone, "Notes to pin" has the focus and no session is created
- **AND** a next `Enter` creates the session once with no picked notes

#### Scenario: Escape closes an open result list before the picker

- **GIVEN** the "Linear issue" result list is open
- **WHEN** the user presses `Escape`
- **THEN** the list closes and the picker stays open
- **AND** a second `Escape` closes the picker

#### Scenario: A reopened picker starts with no picks

- **GIVEN** the chips "Alpha" and "FRI-101 Fix login" show
- **WHEN** the user cancels the picker and opens it again
- **THEN** no chip shows

### Requirement: Picked context is stored before the agent starts

Nergal SHALL pin each picked note, after the workspace default pins, and bind the picked issue after the session exists and before it opens the session. The agent launch then carries them under the existing injection contracts. Nergal SHALL NOT paste or submit anything into a live agent for these picks, and SHALL NOT write to Linear. A failed pick SHALL NOT remove the session or stop the other picks.

#### Scenario: Picks are stored before the session opens

- **GIVEN** a new session with default pin `/vault/Std.md`, the picked notes `/vault/Projects/Alpha.md` and `/vault/Beta.md`, and the picked issue `iss-1`
- **WHEN** the session is created
- **THEN** both pins and the binding finish, in that order, while the session is not yet open
- **AND** the opened session lists `/vault/Std.md`, `/vault/Projects/Alpha.md`, `/vault/Beta.md` and has active issue `iss-1`
- **AND** no live re-injection and no Linear write is requested

#### Scenario: Creation without picks is unchanged

- **GIVEN** no picked note and no picked issue
- **WHEN** the session is created
- **THEN** the session opens focused with no pin, no binding and no notice

#### Scenario: A failed pick keeps the session and raises one notice

- **GIVEN** pinning `Alpha` fails with `note is outside the configured vault`, pinning `Beta` succeeds, and binding `FRI-101` fails with `db lock poisoned`
- **WHEN** the session is created
- **THEN** the session opens with only `/vault/Beta.md` pinned and no active issue
- **AND** one error notice titled "Session created without some context" shows
- **AND** its text is `Note "Alpha": note is outside the configured vault · Issue FRI-101: db lock poisoned`
