## ADDED Requirements

### Requirement: The editor save stays inside the session root

`save_file_if_unchanged` SHALL confine its path to the session root like the other session filesystem commands. It SHALL follow a symlink, also a dangling one, only when the end of the chain is inside the root, and SHALL return an error without a write otherwise. When the path leads to another file than it did when the tab last read it, and that file is below `.git` or is an agent configuration file (the names and folders that `file.write` refuses), it SHALL return an error without a write. While a save runs, the new text SHALL NOT wait on disk under a name that `git add -A` would stage.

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

- **GIVEN** `CLAUDE.md` and `GEMINI.md` were symlinks to `AGENTS.md` when their tabs read them, and `.git/info/exclude` holds `x`
- **WHEN** `save_file_if_unchanged` is called for `CLAUDE.md`, `GEMINI.md` or `.git/info/exclude` with the current text
- **THEN** `AGENTS.md` or `.git/info/exclude` SHALL hold the new text
