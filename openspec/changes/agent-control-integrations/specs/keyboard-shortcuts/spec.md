## ADDED Requirements

### Requirement: One keymap validator serves the editor and agent control

The Settings keymap editor and the ctl command `keymap.set` SHALL validate a binding with the same function. The function SHALL keep returning `{ok:true}` for a valid binding, and an invalid one SHALL carry a kind (`invalid`, `reserved`, `collision`) and, for a collision, the id of the action that holds the keys, so a caller can name it. The locked check SHALL stay with the caller (the editor hides Rebind, the ctl handler checks the locked ids). The editor SHALL show the same messages as before and its existing tests SHALL pass unchanged. A binding that the editor refuses SHALL be refused by `keymap.set`, and the reverse.

#### Scenario: Editor and command agree on a collision

- **GIVEN** `focus-worktree-gate` uses `leader g`
- **WHEN** the editor records `leader g` for `open-files`, and separately an agent runs `nergal ctl keymap.set action=open-files keys="leader g"`
- **THEN** both SHALL be refused, and the message of each SHALL name `focus-worktree-gate`

#### Scenario: Editor and command agree on a bare global key

- **WHEN** the editor records a plain `g` as a global shortcut, and separately an agent runs `nergal ctl keymap.set action=open-git keys=g`
- **THEN** both SHALL be refused as invalid

#### Scenario: Locked shortcut

- **WHEN** an agent runs `nergal ctl keymap.set action=session-3 keys=ctrl+alt+y`
- **THEN** the call SHALL be refused as locked and the editor SHALL show no Rebind button for `session-3`

#### Scenario: A binding equal to the default removes the override

- **GIVEN** `open-git` has an override
- **WHEN** the editor or `keymap.set` records the default keys of `open-git`
- **THEN** `keymap_overrides` SHALL no longer hold `open-git`
