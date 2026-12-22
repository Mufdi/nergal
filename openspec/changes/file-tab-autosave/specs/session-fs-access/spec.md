## ADDED Requirements

### Requirement: The editor save stays inside the session root

`save_file_if_unchanged` SHALL confine its path to the session root like the other session filesystem commands. It SHALL follow a symlink, also a dangling one, only when the end of the chain is inside the root, and SHALL return an error without a write otherwise. It SHALL refuse a link that leads to a file below `.git` or to an agent configuration file (the names and folders that `file.write` refuses), unless the requested path is itself such a file. While a save runs, the new text SHALL NOT wait on disk under a name that `git add -A` would stage.

#### Scenario: A path outside the root is refused

- **GIVEN** the session root `/home/u/proj` and a file `/home/u/outside.ts` that holds `A`
- **WHEN** `save_file_if_unchanged` is called with `../outside.ts`, with `/home/u/outside.ts`, or with a link in the root to that file
- **THEN** it SHALL return an error, and the file SHALL still hold `A`

#### Scenario: A dangling symlink that ends outside the root is refused

- **GIVEN** `proj/link.ts` is a symlink to `/home/u/later.ts`, which does not exist
- **WHEN** `save_file_if_unchanged` is called with `link.ts` and no expected file
- **THEN** it SHALL return an error, and `/home/u/later.ts` SHALL NOT exist

#### Scenario: A link into git or agent configuration is refused

- **GIVEN** the tab `tool.sh` was read as `A`, and an agent replaced the file with a link to `.git/hooks/pre-commit`, which holds `H`
- **WHEN** `save_file_if_unchanged` is called for `tool.sh` with the expected text `H`
- **THEN** it SHALL return an error, and `.git/hooks/pre-commit` SHALL still hold `H`
- **AND** a dangling link to `.claude/settings.json` SHALL be refused, and that file SHALL NOT exist

#### Scenario: A protected file opened as itself is saved

- **GIVEN** `CLAUDE.md` is a symlink to `AGENTS.md`, and `.git/info/exclude` holds `x`
- **WHEN** `save_file_if_unchanged` is called for `CLAUDE.md` and for `.git/info/exclude` with their current text
- **THEN** both files SHALL hold the new text
