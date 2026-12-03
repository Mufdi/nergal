## MODIFIED Requirements

### Requirement: Hooks setup dialog at launch
At app launch the system SHALL invoke the Claude Code hooks status probe and the Codex hooks status probe and wait for both to settle before deciding. A target needs setup when its probe returns `registered: false` (Codex only when `codex_installed` is `true`). When at least one target needs setup, the system SHALL open a dialog that names the file path of each such target and offers a "Configure" action and a "Skip" action. A probe that rejects SHALL make its target ignored. When no target needs setup, the dialog MUST NOT open. Pressing Enter while focus is on the dialog itself SHALL activate "Configure" when it is enabled. Pressing Enter while focus is on a button SHALL activate that button only. Pressing Escape SHALL activate "Skip".

#### Scenario: Fresh install opens the dialog
- **GIVEN** the probe returns `{ registered: false, settings_path: "/home/u/.claude/settings.json", binary_on_path: true }`
- **WHEN** the app mounts
- **THEN** the dialog is open and shows the text `/home/u/.claude/settings.json`

#### Scenario: Configured install sees no dialog
- **GIVEN** the Claude Code probe returns `registered: true` and the Codex probe returns `registered: true` or `codex_installed: false`
- **WHEN** the app mounts
- **THEN** the dialog is not rendered

#### Scenario: Probe error sees no dialog
- **GIVEN** both probes reject with an error
- **WHEN** the app mounts
- **THEN** the dialog is not rendered

#### Scenario: Enter configures
- **GIVEN** the dialog is open, "Configure" is enabled and focus is on the dialog
- **WHEN** the user presses Enter
- **THEN** each command of a target that needs setup (`setup_hooks`, `setup_codex_hooks`) is invoked once and "Skip" is not activated

#### Scenario: Enter on a focused Skip skips
- **GIVEN** the dialog is open and the user moved focus to "Skip" with Tab
- **WHEN** the user presses Enter
- **THEN** the dialog closes and `setup_hooks` has been invoked 0 times

### Requirement: Binary must be on PATH before configuring
When the probe of a target that needs setup returns `binary_on_path: false`, the dialog SHALL disable "Configure" and show that `nergal` is not on `PATH`. The system MUST NOT write hooks that cannot run.

#### Scenario: AppImage without nergal on PATH
- **GIVEN** the probe returns `{ registered: false, binary_on_path: false }`
- **WHEN** the dialog opens
- **THEN** "Configure" is disabled, the dialog shows that `nergal` is not on `PATH`, and pressing Enter invokes `setup_hooks` 0 times

### Requirement: Consented hooks configuration
The system MUST NOT write `~/.claude/settings.json` from the GUI without the user activating "Configure". Activating "Configure" SHALL invoke `setup_hooks` for Claude Code when it needs setup and `setup_codex_hooks` for Codex when it needs setup. On success of every invoked command the dialog closes; a target that cannot run (for example a Codex probe error or `nergal` missing from PATH) is not invoked and does not keep the dialog open. On failure the dialog stays open and shows the rejection message of each failed target.

#### Scenario: No write before consent
- **GIVEN** the dialog is open
- **WHEN** no action is activated
- **THEN** `setup_hooks` has been invoked 0 times

#### Scenario: Configure succeeds
- **GIVEN** the dialog is open
- **WHEN** the user activates "Configure" and `setup_hooks` resolves
- **THEN** `setup_hooks` has been invoked exactly 1 time and the dialog is closed

#### Scenario: Configure fails
- **GIVEN** the dialog is open
- **WHEN** the user activates "Configure" and `setup_hooks` rejects with a message
- **THEN** the dialog stays open and shows that message

#### Scenario: Setup is idempotent
- **GIVEN** the settings file is the output of a completed hooks setup
- **WHEN** `setup_hooks` runs again
- **THEN** the settings file content is unchanged and no hook entry is duplicated

### Requirement: Skip lasts one launch
Activating "Skip" SHALL close the dialog without invoking `setup_hooks` or `setup_codex_hooks`. The system MUST NOT persist the skip. The next app launch SHALL probe again and open the dialog if a target's hooks are still not registered.

#### Scenario: Skip closes without writing
- **GIVEN** the dialog is open
- **WHEN** the user activates "Skip"
- **THEN** the dialog is closed and `setup_hooks` has been invoked 0 times

#### Scenario: Next launch asks again
- **GIVEN** the user skipped on the previous launch and the hooks are still not registered
- **WHEN** the app mounts again
- **THEN** the dialog is open

## ADDED Requirements

### Requirement: Codex target of the launch dialog

The dialog SHALL treat Codex as a target with its own copy and error state.


"Configure" SHALL be disabled when no target is runnable (every target has an `error` or `binary_on_path: false`). The dialog SHALL show a title, a file path and a backup name per target: for Codex the file is `hooks_path` and the backup is `hooks.json.bak`; for Claude Code the file is `settings_path` and the backup is `settings.json.bak`. When the Codex probe returns `codex_installed: true` and an `error`, the dialog SHALL open, show that error for the Codex target and exclude Codex from "Configure". When `codex_installed` is `false`, the Codex target SHALL be ignored whatever the `error` says. After Codex setup succeeds, the success toast SHALL tell the user to approve the hooks with `/hooks` in Codex.

#### Scenario: Only Codex needs setup

- **GIVEN** the Claude Code probe returns `registered: true` and the Codex probe returns `{ registered: false, codex_installed: true, binary_on_path: true, hooks_path: "<home>/.codex/hooks.json", error: null }`
- **WHEN** the app mounts
- **THEN** the dialog is open and shows `<home>/.codex/hooks.json` and `hooks.json.bak`
- **AND** activating "Configure" invokes `setup_codex_hooks` once and `setup_hooks` 0 times

#### Scenario: Codex not installed

- **GIVEN** the Claude Code probe returns `registered: true` and the Codex probe returns `registered: false, codex_installed: false`
- **WHEN** the app mounts
- **THEN** the dialog is not rendered

#### Scenario: Malformed Codex file is shown

- **GIVEN** the Codex probe returns `registered: false, codex_installed: true, error: "invalid JSON in hooks.json"`
- **WHEN** the app mounts
- **THEN** the dialog is open and shows `invalid JSON in hooks.json`
- **AND** "Configure" is disabled when Codex is the only target, and invokes `setup_codex_hooks` 0 times

#### Scenario: Rejected Codex probe

- **GIVEN** the Codex probe rejects and the Claude Code probe returns `registered: false`
- **WHEN** the app mounts
- **THEN** the dialog is open, mentions only the Claude Code path, and "Configure" runs only `setup_hooks`

#### Scenario: Codex error without a codex binary

- **GIVEN** the Claude Code probe returns `registered: true` and the Codex probe returns `codex_installed: false, error: "invalid JSON in hooks.json"`
- **WHEN** the app mounts
- **THEN** the dialog is not rendered

#### Scenario: Binary not on PATH blocks Configure

- **GIVEN** the Codex probe returns `registered: false, codex_installed: true, binary_on_path: false`
- **WHEN** the dialog opens
- **THEN** "Configure" is disabled and neither command is invoked

### Requirement: Configure runs the targets in order and reports each

"Configure" SHALL run Claude Code first and Codex second. A failure SHALL NOT stop the later target. The dialog SHALL record the result per target. Targets that succeeded SHALL NOT run again on a retry within the same dialog session. The dialog SHALL close, and a success toast SHALL show, once every invoked target succeeded. When only some invoked targets succeeded, a toast SHALL report the successful ones (including the `/hooks` hint for Codex) and the dialog SHALL stay open. The dialog description SHALL NOT mention plan review or questions when Codex is the only target.

#### Scenario: Both need setup and both succeed

- **GIVEN** both probes return `registered: false` and `binary_on_path: true`, and Codex is installed
- **WHEN** the user activates "Configure"
- **THEN** `setup_hooks` runs before `setup_codex_hooks`, each exactly 1 time, and the dialog closes

#### Scenario: Claude Code succeeds and Codex fails

- **GIVEN** both targets need setup
- **WHEN** `setup_hooks` resolves and `setup_codex_hooks` rejects with `boom`
- **THEN** the dialog stays open, shows `boom` for Codex and a success mark for Claude Code
- **AND** a second "Configure" invokes `setup_hooks` 0 times and `setup_codex_hooks` 1 time

#### Scenario: Claude Code fails and Codex still runs

- **GIVEN** both targets need setup
- **WHEN** `setup_hooks` rejects
- **THEN** `setup_codex_hooks` is still invoked once
