## ADDED Requirements

### Requirement: Codex launches skip the startup update dialog

Nergal SHALL launch every Codex session (fresh, `resume <id>`, `resume --last` and the `resume` picker) with the argument pair `-c check_for_update_on_startup=false`, placed before the `resume` subcommand. Nergal SHALL NOT pass the pair when the user's Codex config sets the top-level key `check_for_update_on_startup` to a boolean, whatever its value. A missing, unreadable or malformed config, an absent key, or a non-boolean value SHALL give the pair. Nergal SHALL NOT edit the file and SHALL NOT log its content.

#### Scenario: A fresh launch skips the update dialog

- **GIVEN** no Codex config file
- **WHEN** a fresh Codex session launches
- **THEN** the argv SHALL contain `-c` followed by `check_for_update_on_startup=false` exactly once

#### Scenario: A resume skips the update dialog

- **GIVEN** no Codex config file
- **WHEN** a Codex session launches with `resume <id>`, `resume --last` or the `resume` picker
- **THEN** the argv SHALL contain the pair exactly once, before `resume`

#### Scenario: An explicit update check choice is left alone

- **GIVEN** the Codex config contains `check_for_update_on_startup = true`, or `check_for_update_on_startup = false`
- **WHEN** a Codex session launches in any mode
- **THEN** the argv SHALL NOT contain any argument that starts with `check_for_update_on_startup`

#### Scenario: A malformed update check choice still skips the dialog

- **GIVEN** the config is malformed TOML, or sets the key to the string `"true"`
- **WHEN** a Codex session launches
- **THEN** the argv SHALL contain the pair

### Requirement: A newer Codex release is announced without blocking

Once per app launch, when Codex is installed, Nergal SHALL compare the installed version with the latest published Codex release. When the latest release is newer, Nergal SHALL show one info toast with the title `Codex update available` and the description `Codex v<latest> is out. Run "codex update" in a terminal.`, both written as given. The toast SHALL NOT replace Nergal's own update toast, and Nergal's toast SHALL NOT replace it, whichever arrives first. Nergal SHALL compare major, minor and patch as numbers. Nergal SHALL make no request and show no toast when Codex is not installed, or when the user's Codex config sets `check_for_update_on_startup` to `false`. A failed request, a tag that is not `rust-v<major>.<minor>.<patch>`, or an installed version that cannot be read SHALL give no toast and no error message to the user. The request SHALL carry no data about the user or the project.

#### Scenario: A newer Codex release shows a toast

- **GIVEN** `codex --version` prints `codex-cli 0.179.0` and the latest release tag is `rust-v0.180.0`
- **WHEN** the app starts
- **THEN** one info toast SHALL read `Codex update available` with `Codex v0.180.0 is out. Run "codex update" in a terminal.`

#### Scenario: Both update toasts stay visible

- **GIVEN** a newer Nergal release and a newer Codex release exist
- **WHEN** the app starts and the two answers arrive in either order
- **THEN** both toasts SHALL be visible at the same time

#### Scenario: Versions compare as numbers

- **GIVEN** the installed version is `0.99.0`
- **WHEN** the latest release tag is `rust-v0.100.0`
- **THEN** the release SHALL count as newer

#### Scenario: An equal or older release stays silent

- **GIVEN** the installed version is `0.179.0`
- **WHEN** the latest release tag is `rust-v0.179.0` or `rust-v0.178.9`
- **THEN** no toast SHALL appear

#### Scenario: An unreadable version stays silent

- **WHEN** the latest release tag is `nightly`, `rust-v0.180.0-alpha.1` or `rust-v1.x.0`, or `codex --version` prints `codex-cli dev`
- **THEN** no toast SHALL appear

#### Scenario: A user who turned the check off gets no request

- **GIVEN** the Codex config contains `check_for_update_on_startup = false`
- **WHEN** the app starts
- **THEN** Nergal SHALL NOT request the latest Codex release and SHALL show no toast

## MODIFIED Requirements

### Requirement: Codex launches enable the update_plan tool

Codex CLI 0.152 and later ship the `update_plan` tool disabled; the config key `tools.update_plan.enabled` turns it on. Nergal SHALL launch every Codex session (fresh, `resume <id>`, `resume --last` and the `resume` picker) with the argument pair `-c tools.update_plan.enabled=true`, placed before the `resume` subcommand. Nergal SHALL NOT pass the pair when the user's Codex config explicitly sets `tools.update_plan.enabled` to the boolean `false`, whether as a `[tools.update_plan]` table, as dotted keys, or as an inline table. The config file is `$CODEX_HOME/config.toml` when `CODEX_HOME` is set and non-empty, else `~/.codex/config.toml`. A missing, unreadable or malformed file, an absent key, or a non-boolean value SHALL give the pair. For this requirement Nergal SHALL read only that key, SHALL NOT log the file content, and SHALL NOT edit the file.

#### Scenario: A fresh launch enables update_plan

- **GIVEN** no Codex config file
- **WHEN** a fresh Codex session launches
- **THEN** the argv SHALL contain `-c` followed by `tools.update_plan.enabled=true` exactly once

#### Scenario: A resume enables update_plan

- **GIVEN** no Codex config file
- **WHEN** a Codex session launches with `resume <id>`, `resume --last` or the `resume` picker
- **THEN** the argv SHALL contain the pair exactly once, before `resume`

#### Scenario: An explicit opt-out is respected

- **GIVEN** the Codex config contains `[tools.update_plan]` with `enabled = false`, or `tools.update_plan.enabled = false`, or `update_plan = { enabled = false }` under `[tools]`
- **WHEN** a Codex session launches in any mode
- **THEN** the argv SHALL NOT contain `tools.update_plan.enabled=true`

#### Scenario: A missing or malformed config enables update_plan

- **GIVEN** the config file is missing, empty, malformed TOML, lacks the key, or sets it to `"false"` as a string
- **WHEN** a Codex session launches
- **THEN** the argv SHALL contain the pair

#### Scenario: CODEX_HOME decides the config path

- **GIVEN** `CODEX_HOME` is `/cx` and the home directory is `/u`
- **WHEN** the config path is resolved
- **THEN** it SHALL be `/cx/config.toml`; with an empty `CODEX_HOME` it SHALL be `/u/.codex/config.toml`

### Requirement: Codex runs without the shared app-server daemon

When the detected Codex version supports `--no-daemon` (or the version is unknown), `CodexAdapter::spawn` SHALL pass `--no-daemon` on every launch, after the `-c` config pairs and before every other argument: a fresh launch and every resume form, with or without a permission preset. Each Codex session then hosts its own app-server, so its hooks inherit the session's PTY environment and its MCP servers are children of its own Codex process.

#### Scenario: Fresh launch carries --no-daemon

- **WHEN** `spawn` builds a fresh launch with no permission preset
- **THEN** the arguments after the `-c` pairs SHALL equal `["--no-daemon"]` and the launch prompt SHALL stay out of `args`

#### Scenario: Resume forms carry --no-daemon

- **WHEN** `spawn` builds `resume_from` = `continue`, `resume_pick` and `abc-uuid`
- **THEN** the arguments after the `-c` pairs SHALL equal `["--no-daemon", "resume", "--last"]`, `["--no-daemon", "resume"]` and `["--no-daemon", "resume", "abc-uuid"]`

#### Scenario: Permission presets keep their flags

- **WHEN** `spawn` builds a fresh launch with the Accept edits preset, and one with the Bypass preset
- **THEN** the arguments after the `-c` pairs SHALL equal `["--no-daemon", "--ask-for-approval", "never", "--sandbox", "workspace-write"]` and `["--no-daemon", "--dangerously-bypass-approvals-and-sandbox"]`

#### Scenario: An older Codex gets no --no-daemon

- **WHEN** the detected Codex version is older than the first release that ships `--no-daemon`
- **THEN** `spec.args` SHALL NOT contain `--no-daemon`

### Requirement: Resume invokes codex resume with the stored thread id

When a Codex session stores a thread id, its resume SHALL launch `codex resume <thread id>`.

#### Scenario: Resume invokes codex resume

- **GIVEN** Codex session S whose `agent_internal_session_id` is `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** S is resumed in "continue" mode
- **THEN** `spawn(ctx)` SHALL return, after the `-c` config pairs, the args `["--no-daemon", "resume", "0199a1b2-0000-7000-8000-000000000001"]`
