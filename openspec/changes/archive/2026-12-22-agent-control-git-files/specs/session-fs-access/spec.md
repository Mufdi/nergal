## ADDED Requirements

### Requirement: Agent-driven file access adds protected roots and a .git write rule

The `ctl` file, conflict, OpenSpec and plan-load commands SHALL use the confinement of this capability and SHALL add four rules the webview commands do not have. First, a canonical target inside a protected root (the Nergal config directory, the Nergal data directory, the per-user IPC directory, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh`, `~/.gnupg`, and `~/.nergal-active`) SHALL be rejected for read and write. Second, a write whose target has a `.git` component below the confinement root SHALL be rejected. Third, when the root is the user's home directory or an ancestor of it, a write whose canonical target lies under the home directory and whose first component below it is a dot-entry SHALL be rejected. Fourth, a write whose canonical target below the root starts with `.claude/` (other than `.claude/plans/`), `.codex/` or `.agents/`, or has the file name `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, `CLAUDE.local.md` or `.mcp.json` at any depth, SHALL be rejected, because those files run hooks and MCP servers when any session next starts in the repository. For `plan.load` the base is the resolved plans directory and the `~/.claude` root is waived for it alone. The `ctl` path guard SHALL also reject a path that crosses a dangling symlink and SHALL write without following a symlink at the final component; the webview commands use the guard without those two rules. The webview commands `read_file_content`, `write_file_content`, `list_directory`, `save_conflict_resolution`, `get_file_conflict_versions`, `read_openspec_artifact` and `write_openspec_artifact` SHALL keep their current behavior.

#### Scenario: The extra rule does not reach the webview

- **GIVEN** a session root that holds `.git/info/exclude`
- **WHEN** the webview calls `write_file_content` for `.git/info/exclude`
- **THEN** the write SHALL succeed, and the ctl command `file.write` for the same path SHALL return `path_denied`

#### Scenario: Protected root reached through a relative symlink

- **GIVEN** `proj/link` is a symlink to `../../.ssh` relative to the root
- **WHEN** `file.read path=link/id_rsa` runs through ctl
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Non-protected sibling of a protected name

- **GIVEN** a directory `proj/.config-backup`
- **WHEN** `file.read path=.config-backup/a.txt` runs through ctl
- **THEN** the read SHALL succeed, because the rule matches whole path components of the canonical roots, not name prefixes
