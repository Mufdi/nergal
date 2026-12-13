## ADDED Requirements

### Requirement: Backend config writes reach the UI

Every config write made inside the running app SHALL emit the event `config:changed` with the full config as written. This covers `Config::save` from any caller, `save_config`, and the raw-text write of `set_notification_level`. A write that fails SHALL emit nothing. A CLI process that writes the config (no running app in that process) SHALL emit nothing. The frontend SHALL keep a baseline: the last config it read from disk or received in `config:changed`. On `config:changed` the frontend SHALL set, in its config atom, each key whose value differs between the new config and the baseline, and SHALL then replace the baseline. Keys that did not change on disk SHALL keep the atom's value, so unsaved Settings edits survive.

#### Scenario: A ctl write shows in the UI

- **GIVEN** the UI shows theme `v1-dark` and the baseline holds `theme_mode: "v1-dark"`
- **WHEN** the backend saves a config with `theme_mode: "v1-light"`
- **THEN** one `config:changed` SHALL be emitted and the config atom SHALL hold `theme_mode: "v1-light"`

#### Scenario: Unsaved edit to another key survives

- **GIVEN** the user typed `nvim` into the editor field in Settings without saving, so the atom holds `preferred_editor: "nvim"` and the baseline holds `preferred_editor: ""`
- **WHEN** `config:changed` arrives with `panel_glow: true` and `preferred_editor: ""`
- **THEN** the atom SHALL hold `panel_glow: true` and `preferred_editor: "nvim"`

#### Scenario: Disk wins on the same key

- **GIVEN** the atom holds an unsaved `panel_glow: false` and the baseline holds `panel_glow: false`
- **WHEN** `config:changed` arrives with `panel_glow: true`
- **THEN** the atom SHALL hold `panel_glow: true`

#### Scenario: Failed write emits nothing

- **GIVEN** the config directory is not writable
- **WHEN** `Config::save` fails
- **THEN** no `config:changed` SHALL be emitted

### Requirement: Frontend saves send only changed keys

Every frontend call to `save_config` SHALL send only the keys whose atom value differs from the baseline, never the whole config. The Settings Save button SHALL send the changed keys of its form. A save with no changed key SHALL make no call. The backend merge SHALL stay a key-level overlay over the on-disk config that drops backend-owned keys.

#### Scenario: A backend write is not rolled back by Settings Save

- **GIVEN** the backend saved `notification_level: "none"` and the Settings form, opened earlier, changed only `preferred_editor` to `code`
- **WHEN** the user clicks Save before any `config:changed` reached the form
- **THEN** `save_config` SHALL receive `{"preferred_editor":"code"}` only, and the disk SHALL hold `notification_level: "none"`

#### Scenario: Nothing changed

- **GIVEN** the Settings form has no change against the baseline
- **WHEN** the user clicks Save
- **THEN** `save_config` SHALL NOT be called
