## ADDED Requirements

### Requirement: One keymap validator serves the editor and agent control

The Settings keymap editor and the ctl command `keymap.set` SHALL validate a binding with the same function. The function SHALL return a structured result with a kind (`ok`, `invalid`, `reserved`, `locked`, `collision`) and, for a collision, the id of the action that holds the keys, so a caller can name it. The editor SHALL show the same messages as before. A binding that the editor refuses SHALL be refused by `keymap.set`, and the reverse.

#### Scenario: Editor and command agree on a collision

- **GIVEN** `open-git` uses `leader g`
- **WHEN** the editor records `leader g` for `open-files`, and separately an agent runs `nergal ctl keymap.set action=open-files keys="leader g"`
- **THEN** both SHALL be refused, and the message of each SHALL name `open-git`

#### Scenario: Editor and command agree on a bare global key

- **WHEN** the editor records a plain `g` as a global shortcut, and separately an agent runs `nergal ctl keymap.set action=open-git keys=g`
- **THEN** both SHALL be refused as invalid

#### Scenario: Locked shortcut

- **WHEN** an agent runs `nergal ctl keymap.set action=session-3 keys=ctrl+alt+y`
- **THEN** the call SHALL be refused as locked and the editor SHALL show no Rebind button for `session-3`
