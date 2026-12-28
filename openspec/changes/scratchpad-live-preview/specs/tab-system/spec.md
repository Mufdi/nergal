## ADDED Requirements

### Requirement: Undo of a loaded disk version in a file tab

`Load disk version` in a file tab SHALL be one undo step of its own. One undo after it SHALL bring back exactly the text that it replaced.

#### Scenario: Undo after Load disk version in a file tab

- **GIVEN** the tab `foo.ts` was read as `one`, the user typed ` mine`, the file holds `one theirs`, and the user clicked `Load disk version`
- **WHEN** the user undoes once
- **THEN** the tab shows `one mine`, and one redo shows `one theirs` again
