Linear: FRI-788

## Why

Nergal writes a session log and per-session MOC notes into the Obsidian vault. The user does not read them, and nothing else reads them. Session search and session summaries already cover the lookup by an agent. FRI-788 continues FRI-467.

## Scope

- **BREAKING** Remove the session log, the MOC notes and the reverse backlinks.
- **BREAKING** Remove the `nergal post-session` subcommand, its markers, its lock, its startup recovery and its toasts.
- **BREAKING** Remove the settings `session_log_path`, `moc_path` and `backlinks_enabled` from Settings and agent control.
- Remove the "Add a project note to your Obsidian vault?" dialog, with its command and its "Apply suggested layout" switch. A new workspace keeps getting the shared vault, without a dialog.
- Update the README and the specs.

## Non-goals

- No file in any vault changes, moves or disappears.
- No database migration. The three columns stay.
- No new feature replaces the notes.
- Quick capture, pins, templates, links and summaries keep their behaviour.

## Decisions

- Retire the feature: the user does not read the notes, and the lead found no other reader (2026-12-26).
- Existing logs and MOCs stay as they are, on upgrade too.
- Remove the project note dialog (user, 2026-12-26). Existing project notes stay, and `obsidian.create-project-note` of agent control stays.
- Lead default, which the user may overrule: the vault that the dialog passed to a new workspace is now shared when the user adds it.
- The columns stay unread, so a downgrade still works. An old config loads without an error.
- A ctl call with a removed argument gets the normal unknown-argument refusal.

## Capabilities

Removed (the whole spec is retired): `obsidian-session-log`, `obsidian-session-moc`, `post-session-runner`.

Modified: `obsidian-vault-config`, `obsidian-project-bootstrap`, `agent-control`, `agent-adapter`, `codex-adapter`, `platform-compat`, `platform-desktop-integration`, `db-lock-discipline`, `session-summary`, `obsidian-wikilink-rendering`.

Checked, no change: `pi-adapter` (its "session log" is Pi's own transcript), `platform-ipc-transport`, `obsidian-context-injection`.

## Risk

risk_tier: critical — the change breaks a public surface.

- Breaking: the vault notes stop. `nergal post-session` disappears. Agent control and Settings lose three settings.
- Data loss: none. No vault file and no column changes. Worktree removal logic does not change.
- No schema migration, no new lock, no new process spawn, no new input. Agent control accepts fewer arguments.
