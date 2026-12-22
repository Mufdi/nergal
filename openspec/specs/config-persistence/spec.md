# config-persistence Specification

## Purpose
TBD - created by archiving change resilient-config-load. Update Purpose after archive.

## Requirements

### Requirement: Unparseable config is backed up, not destroyed

When `config.json` exists but fails to deserialize, the system SHALL log the parse error, copy the original file to `config.json.corrupt` before falling back to defaults, and SHALL NOT treat the parse failure identically to a missing file.

#### Scenario: corrupt file is preserved

- **GIVEN** a `config.json` containing invalid JSON (e.g. truncated by a crash)
- **WHEN** the app starts and a later settings change triggers `config.save()`
- **THEN** `config.json.corrupt` contains the original pre-corruption bytes and the parse error is in the logs

#### Scenario: missing file stays silent

- **WHEN** `config.json` does not exist (fresh install)
- **THEN** defaults load, no backup file is created, and no error is logged

#### Scenario: valid file round-trips unchanged

- **WHEN** `config.json` parses successfully
- **THEN** load behaves exactly as before this change (including `theme_mode` normalization)

### Requirement: Backend config writes reach the UI

Every config write made inside the running app SHALL emit the event `config:changed` with `{rev, config}`: the full config as written and a revision number. `rev` SHALL grow by one per emitted write, in write order. This covers every config writer of the app (the Tauri commands that save the config, the dedicated setters, the ctl commands) and the raw-text write of `set_notification_level`. A write that fails SHALL emit nothing. A CLI process that writes the config (no running app in that process) SHALL emit nothing. The Tauri command `get_config_snapshot` SHALL return `{rev, config}` read under the same lock as the writes. The frontend SHALL attach its `config:changed` listener before it calls `get_config_snapshot`. It SHALL keep the last applied `rev` as `null` until the first apply, SHALL apply the first event or snapshot whatever its `rev` (a snapshot may carry `rev` 0), and afterwards SHALL ignore an event or snapshot whose `rev` is not greater than the last applied one. The frontend SHALL keep a baseline: the last config it read from disk or received in `config:changed`. On `config:changed` the frontend SHALL set, in its config atom, each key whose value differs between the new config and the baseline, and SHALL then replace the baseline. Keys that did not change on disk SHALL keep the atom's value, so unsaved Settings edits survive.

#### Scenario: A ctl write shows in the UI

- **GIVEN** the UI shows theme `v1-dark` and the baseline holds `theme_mode: "v1-dark"`
- **WHEN** the backend saves a config with `theme_mode: "v1-light"`
- **THEN** one `config:changed` with `rev` greater than the last applied one SHALL be emitted and the config atom SHALL hold `theme_mode: "v1-light"`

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
- **WHEN** a config write fails
- **THEN** no `config:changed` SHALL be emitted and the change notifier SHALL NOT have been called

#### Scenario: Out-of-order events keep the newest

- **GIVEN** the frontend applied `rev` 7 with `panel_glow: true`
- **WHEN** the event with `rev` 6 and `panel_glow: false` arrives afterwards
- **THEN** the atom SHALL keep `panel_glow: true` and the last applied `rev` SHALL stay 7

#### Scenario: First snapshot with rev 0 applies

- **GIVEN** no config write happened in this process, so the snapshot carries `rev` 0, and the atom holds the defaults
- **WHEN** `get_config_snapshot` resolves with `rev` 0 and `theme_mode: "v1-light"`
- **THEN** the atom and the baseline SHALL hold `theme_mode: "v1-light"` and the last applied `rev` SHALL be 0

#### Scenario: Config-loaded flag follows the first apply

- **GIVEN** the config-loaded flag is false
- **WHEN** the first event or snapshot is applied, whichever arrives first
- **THEN** the flag SHALL be true and a second apply SHALL leave it true

#### Scenario: Early event is not overwritten by a late snapshot

- **GIVEN** the listener is attached and `config:changed` with `rev` 9 was applied
- **WHEN** `get_config_snapshot` resolves with `rev` 8
- **THEN** the atom and the baseline SHALL keep the `rev` 9 values

### Requirement: Config writers do not lose each other's updates

Every config write in the app SHALL go through one function that holds a process-wide lock around load, change and save, so that no writer saves a copy it loaded before another writer saved. The raw-text write of `set_notification_level` SHALL hold the same lock. The one exception is the one-time startup migration of legacy names, which rewrites `config.json` before the daemon, the UI or any other writer exists. The backend-owned `agent_control` switches SHALL NOT revert to an older value because another writer was running.

#### Scenario: A concurrent writer does not revert the kill switch

- **GIVEN** agent control is on and one thread keeps updating `panel_glow` in a loop
- **WHEN** another thread turns `agent_control.enabled` off through the config update function
- **THEN** the disk SHALL hold `agent_control.enabled: false` after both threads finish, and every later `panel_glow` update SHALL have kept it `false`

#### Scenario: No writer bypasses the lock

- **WHEN** the test suite scans the Rust sources outside `config.rs`, the startup migration module and `atomic_write.rs`, ignoring `#[cfg(test)]` code
- **THEN** no source line SHALL call a raw config save, and no code SHALL write `config.json` directly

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
