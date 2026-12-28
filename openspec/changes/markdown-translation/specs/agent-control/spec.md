## MODIFIED Requirements

### Requirement: Keymap commands

The registry SHALL hold `keymap.list`, `keymap.set`, `keymap.reset` and `keymap.reset-all`, executed by the frontend. `keymap.list` SHALL return, for every shortcut action, `{id, label, default_keys, keys, locked, overridden}`. `keymap.set` SHALL take `{action, keys}` and SHALL apply the validator of the Settings keymap editor: it SHALL return `unknown_shortcut` for an id that is not in the registry, `keymap_locked` for a locked action, `keymap_invalid` for keys that do not parse or break the plain-combo and leader-continuation rules, `keymap_reserved` for an OS-reserved combo, and `keymap_collision` when another action already uses the keys. A `keymap_collision` message SHALL name the conflicting action id. A valid call SHALL save only `keymap_overrides`, the stored value SHALL be the canonical keys string produced by a new `canonicalKeys(keys)` helper in `keymap.ts` (parse with `parseKeys`, re-emit in the modifier order and key token of `eventToKeys`, chords included), and bindings SHALL be compared through `comboSignature`, whose value is never stored, so `alt+ctrl+g` and `ctrl+alt+g` are the same binding, and a binding equal to the action's default under that comparison SHALL remove the override instead of storing it. The locked check SHALL live in the handler, since the editor validator does not know it. The shared validator SHALL keep returning `{ok:true}` for a valid combo, so the existing editor and its tests are unchanged. A protected action SHALL be an action that has a rule other than `never` in the `ui.action` table (push, merge, clear completed tasks, close and the like) or one of two ids whose rule is `never`: `browser-agent-stop`, the stop shortcut of the browser agent, and `toggle-translation`, which sends a document to the model of the user. `keymap.set` and `keymap.reset` SHALL be destructive with rule `depends` when the target action is protected, because an agent could otherwise move that action onto keys the user presses by habit, or return it to a default the user has since given to another action; rebinding or resetting any other action SHALL stay without a dialog. The dialog SHALL name the action (and the new keys for `keymap.set`). `keymap.reset` SHALL remove one override. `keymap.reset-all` SHALL be destructive with rule `always`, so it asks whenever a protected action has an override.

#### Scenario: Collision names the other action

- **GIVEN** the action `focus-worktree-gate` uses `leader g`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-files keys="leader g"`
- **THEN** the error reason SHALL be `keymap_collision`, the message SHALL contain `focus-worktree-gate`, and `keymap_overrides` SHALL NOT change

#### Scenario: Valid override saves

- **GIVEN** no action uses `ctrl+alt+y`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+y`
- **THEN** `keymap_overrides` SHALL hold `open-git` as `ctrl+alt+y` and the resolved shortcut SHALL use it at once

#### Scenario: Rebinding a guarded action asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=push-session keys=ctrl+alt+y`
- **THEN** a dialog SHALL show naming `push-session` and `ctrl+alt+y`, and `keymap_overrides` SHALL NOT change until the user clicks "Allow"

#### Scenario: Rebinding browser-agent-stop asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=browser-agent-stop keys=ctrl+alt+y`
- **THEN** a dialog SHALL show naming `browser-agent-stop` and `ctrl+alt+y`, and `keymap_overrides` SHALL NOT change until the user clicks "Allow"

#### Scenario: Rebinding toggle-translation asks

- **GIVEN** agent control is on, free mode is off and `toggle-translation` has the override `ctrl+alt+u`
- **WHEN** an agent runs `nergal ctl keymap.set action=toggle-translation keys=ctrl+alt+y`, and then `nergal ctl keymap.reset action=toggle-translation`
- **THEN** each time a dialog SHALL show naming `toggle-translation`, and the override SHALL stay `ctrl+alt+u` until the user clicks "Allow"

#### Scenario: Rebinding a harmless action does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+y`
- **THEN** no dialog SHALL show and `keymap_overrides` SHALL hold `open-git` as `ctrl+alt+y`

#### Scenario: Locked action

- **WHEN** an agent runs `nergal ctl keymap.set action=command-palette keys=ctrl+alt+y`
- **THEN** the error reason SHALL be `keymap_locked`

#### Scenario: Reserved combo

- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+t`
- **THEN** the error reason SHALL be `keymap_reserved`

#### Scenario: Unknown action

- **WHEN** an agent runs `nergal ctl keymap.set action=nope keys=ctrl+alt+y`
- **THEN** the error reason SHALL be `unknown_shortcut`

#### Scenario: Setting the default removes the override

- **GIVEN** `open-git` has an override and its default is `ctrl+shift+g`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+shift+g`
- **THEN** `keymap_overrides` SHALL NOT hold `open-git`

#### Scenario: A non-canonical binding is stored canonically

- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=alt+ctrl+y`
- **THEN** `keymap_overrides` SHALL hold `open-git` as the canonical form of that combo

#### Scenario: A non-canonical default still removes the override

- **GIVEN** the default of `open-git` is `ctrl+shift+g` and an override exists
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=Shift+Ctrl+G`
- **THEN** `keymap_overrides` SHALL NOT hold `open-git`

#### Scenario: Reset of a harmless action does not ask

- **GIVEN** agent control is on, free mode is off and `open-git` has an override
- **WHEN** an agent runs `nergal ctl keymap.reset action=open-git`
- **THEN** the override SHALL be gone and no dialog SHALL show

#### Scenario: Reset of a protected action asks

- **GIVEN** agent control is on, free mode is off and `push-session` has an override
- **WHEN** an agent runs `nergal ctl keymap.reset action=push-session`
- **THEN** a dialog SHALL show and the override SHALL stay until the user clicks "Allow"

#### Scenario: Reset all asks

- **GIVEN** agent control is on, free mode is off and two overrides exist
- **WHEN** an agent runs `nergal ctl keymap.reset-all`
- **THEN** a dialog SHALL show and both overrides SHALL stay until the user clicks "Allow"

### Requirement: Destructive rules of the integration commands

The commands with rule `always` SHALL be `linear.add-workspace`, `linear.remove-workspace`, `linear.comment`, `linear.close-out`, `linear.vault-write`, `obsidian.config-set`, `summary.set-api-key`, `hooks.setup`, `hooks.setup-codex`, `updater.download`, `app.restart`, `crosssession.clear`, `browser.kill-port`, `keymap.reset-all` and `theme.custom-delete`. The commands with rule `depends` SHALL be `keymap.set` and `keymap.reset` (the target action is protected: it has a rule other than `never` in the `ui.action` table, or it is `browser-agent-stop` or `toggle-translation`), `summary.set` (the backend is not `off`, or `agent_command` or `api_base_url` is set), `scratchpad.write` (`mode` is `replace`), `summary.set-project-disabled` (`disabled` is `false`), `linear.send-issue` (the target runs with bypassed permissions), `linear.spawn-worktree` (an escalation input is present) and `settings.set` (see "Settings commands"). Every other command of this change SHALL be `never`. A test SHALL assert the `always` set by name, so a change of class shows in review.

#### Scenario: The always set is pinned

- **WHEN** the test suite lists the registry commands with rule `always` that this change adds
- **THEN** the list SHALL equal the fifteen names above

#### Scenario: A read never asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.issues`, `obsidian.pins session_id=S1` and `crosssession.threads`
- **THEN** no dialog SHALL show for any of them
