## ADDED Requirements

### Requirement: Text search in the panel

The panel SHALL show a search field above the list. The list SHALL keep only the tasks whose identifier or title holds every typed word, in any order, without regard to case or accents. The other filters SHALL still apply. While there is text, every group with a match SHALL show open, groups without a match SHALL NOT show, and a matching sub-task whose parent does not match SHALL show as a row of its own. The groups SHALL return to their earlier state when the text is cleared. The text SHALL NOT be stored.

#### Scenario: Words match in any order without accents

- **GIVEN** the tasks `CU-1` "Búsqueda en el panel", `CU-2` "Panel de tasks" and `CU-3` "Freeze"
- **WHEN** the user types `panel busqueda`
- **THEN** only `CU-1` shows
- **WHEN** the user replaces the text with `cu-3`
- **THEN** only `CU-3` shows

#### Scenario: A match in a folded group shows

- **GIVEN** a folded group with `CU-1` and an open group with `CU-2`
- **WHEN** the user types `CU-1`
- **THEN** the group of `CU-1` shows open with one row, and the other group does not show
- **WHEN** the user clears the text
- **THEN** the group of `CU-1` is folded again

#### Scenario: A matching sub-task shows on its own

- **GIVEN** `CU-2` "Panel de tasks", a collapsed parent of `CU-3` "Freeze"
- **WHEN** the user types `freeze`
- **THEN** only `CU-3` shows

#### Scenario: No match

- **GIVEN** the same tasks
- **WHEN** the user types `zzz`
- **THEN** the list reads `No tasks match "zzz"`

### Requirement: Keyboard access to the search

`Ctrl+F` SHALL focus the search field and select its text while the focus is in the panel, also from its filters. It SHALL NOT act while the terminal, a dialog or a floating detail has the focus. `ArrowUp` on the first row SHALL go to the field, and `ArrowUp` in the field SHALL go to the filter above. `ArrowDown` from the last filter SHALL go to the field, and `ArrowDown` in the field SHALL put the cursor on the first row. `Enter` in the field SHALL open the first row that is not a group header. `Escape` SHALL clear the text and keep the focus; with no text it SHALL return the focus to the list. The letters that act on the list SHALL type text in the field.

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

- **GIVEN** the text `cu-2` with one match
- **WHEN** the user presses `Enter` in the field
- **THEN** the detail of `CU-2` opens

#### Scenario: Escape clears and then leaves

- **GIVEN** the field focused with the text `abc`
- **WHEN** the user presses `Escape`
- **THEN** the field is empty and keeps the focus
- **WHEN** the user presses `Escape` again
- **THEN** the panel has the focus and the field does not
