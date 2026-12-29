## ADDED Requirements

### Requirement: Text search in the panel

The panel SHALL show a search field above the list. The list SHALL keep only the issues whose identifier or title holds every typed word, in any order, without regard to case or accents. The other filters SHALL still apply. While there is text, every group with a match SHALL show open, groups without a match SHALL NOT show, and a matching sub-issue whose parent does not match SHALL show as a row of its own. The groups SHALL return to their earlier state when the text is cleared. The text SHALL NOT be stored.

#### Scenario: Words match in any order without accents

- **GIVEN** the issues `FRI-1` "Búsqueda en el panel", `FRI-2` "Panel de tasks" and `FRI-3` "Freeze"
- **WHEN** the user types `panel busqueda`
- **THEN** only `FRI-1` shows
- **WHEN** the user replaces the text with `fri-3`
- **THEN** only `FRI-3` shows

#### Scenario: A match in a folded group shows

- **GIVEN** a folded group with `FRI-1` and an open group with `FRI-2`
- **WHEN** the user types `FRI-1`
- **THEN** the group of `FRI-1` shows open with one row, and the other group does not show
- **WHEN** the user clears the text
- **THEN** the group of `FRI-1` is folded again

#### Scenario: A matching sub-issue shows on its own

- **GIVEN** `FRI-2` "Panel de tasks", a collapsed parent of `FRI-3` "Freeze"
- **WHEN** the user types `freeze`
- **THEN** only `FRI-3` shows

#### Scenario: No match

- **GIVEN** the same issues
- **WHEN** the user types `zzz`
- **THEN** the list reads `No issues match "zzz"`

#### Scenario: Vault issues are searched while they show

- **GIVEN** the vault issue `FRI-90` "Archivo viejo"
- **WHEN** vault issues show and the user types `archivo`
- **THEN** `FRI-90` shows
- **WHEN** the user hides the vault issues
- **THEN** the list reads `No issues match "archivo"`

### Requirement: Keyboard access to the search

`Ctrl+F` SHALL focus the search field and select its text while the focus is in the panel, also from its filters. It SHALL NOT act while the terminal, a dialog or a floating detail has the focus. `ArrowUp` on the first row SHALL go to the field, and `ArrowUp` in the field SHALL go to the filter above. `ArrowUp` on the topmost filter SHALL keep the focus there. `ArrowDown` from the last filter SHALL go to the field, and `ArrowDown` in the field SHALL put the cursor on the first row. `Enter` in the field SHALL open the first row that is not a group header. `Escape` SHALL clear the text and keep the focus; with no text it SHALL return the focus to the list. The letters that act on the list SHALL type text in the field.

#### Scenario: Ctrl+F only answers in the panel

- **GIVEN** the panel open with the text `abc` in the field
- **WHEN** the user presses `Ctrl+F` with the focus on the list
- **THEN** the field has the focus and `abc` is selected
- **WHEN** the terminal has the focus and the user presses `Ctrl+F`
- **THEN** the focus does not move

#### Scenario: The arrows pass through the search

- **GIVEN** the cursor on the first row
- **WHEN** the user presses `ArrowUp`, `ArrowUp`, `ArrowDown`, `ArrowDown`
- **THEN** the focus goes to the field, to the filter above, to the field, and the cursor goes to the first row

#### Scenario: Enter opens the first match

- **GIVEN** the text `fri-2` with one match
- **WHEN** the user presses `Enter` in the field
- **THEN** the detail of `FRI-2` opens

#### Scenario: Escape clears and then leaves

- **GIVEN** the field focused with the text `abc`
- **WHEN** the user presses `Escape`
- **THEN** the field is empty and keeps the focus
- **WHEN** the user presses `Escape` again
- **THEN** the panel has the focus and the field does not

#### Scenario: Up on the team filter stays in the Linear panel

- **GIVEN** the focus is on the team filter, the topmost step
- **WHEN** the user presses `ArrowUp`
- **THEN** the focus is still on the team filter
