# worktree-include Specification

## Purpose

TBD - created by archiving change worktree-include. Update Purpose after archive.

## Requirements

### Requirement: A new worktree gets the ignored files the project lists

When the system creates a worktree for a session, it SHALL read `.worktreeinclude` at the root of the workspace repository, in gitignore syntax. It SHALL copy each file that matches the list, that git ignores in the repository, and that is not tracked. Each copy keeps its relative path. The copy SHALL end before the session starts. Without that file the system SHALL copy nothing and raise no notice.

#### Scenario: A listed ignored file is copied

- **GIVEN** git ignores `.env` and `apps/web/.env`, both exist with the contents `A=1` and `B=2`, and `.worktreeinclude` holds the line `.env`
- **WHEN** a session worktree `docs-1` is created
- **THEN** the worktree has `.env` with `A=1` and `apps/web/.env` with `B=2`

#### Scenario: Only ignored files qualify

- **GIVEN** `.worktreeinclude` lists `.env`, `notes.txt` and `README.md`; git ignores only `.env`; `notes.txt` is untracked; `README.md` is committed as `v1` and edited to `v2` without a commit
- **WHEN** a session worktree is created
- **THEN** the worktree has `.env`, has no `notes.txt`, and its `README.md` holds `v1`

#### Scenario: A negated line excludes a file

- **GIVEN** git ignores `config/a.json` and `config/b.json`, and `.worktreeinclude` holds `config/*.json` and then `!config/b.json`
- **WHEN** a session worktree is created
- **THEN** the worktree has `config/a.json` and has no `config/b.json`

#### Scenario: A file is taken once

- **GIVEN** git ignores `*.json` but not the folder `config`, which holds only `a.json`, and `.worktreeinclude` holds `config/*.json`
- **WHEN** a session worktree is created
- **THEN** the worktree has `config/a.json`, and no notice appears

#### Scenario: No list copies nothing

- **GIVEN** git ignores `.env`, it exists, and the repository has no `.worktreeinclude`
- **WHEN** a session worktree is created
- **THEN** the worktree has no `.env` and no notice appears

#### Scenario: Braces in a line are part of the name

- **GIVEN** git ignores `.env.local`, `.env.test` and `.env.{local,test}`, all three exist, and `.worktreeinclude` holds `.env.{local,test}`
- **WHEN** a session worktree is created
- **THEN** the worktree has `.env.{local,test}` and has neither `.env.local` nor `.env.test`

#### Scenario: A list line that is not UTF-8 is skipped

- **GIVEN** git ignores `.env`, and `.worktreeinclude` holds a comment with the Latin-1 byte `0xE9` and then `.env`
- **WHEN** a session worktree is created
- **THEN** the worktree has `.env`, and no notice appears

### Requirement: A pattern reaches into an ignored folder only when it names it

When a pattern matches a folder, the system SHALL take every ignored file in it as one match. Otherwise, a pattern SHALL match files inside a folder that git ignores as a whole only when a leading part of the pattern matches the path of that folder and ends with the folder's own name, written without wildcards. Wildcards MAY stand for the names above it.

#### Scenario: A listed ignored folder is copied whole

- **GIVEN** git ignores `.claude/`, which holds `settings.local.json` and `skills/a.md`, and `.worktreeinclude` holds `.claude/`
- **WHEN** a session worktree is created
- **THEN** the worktree has `.claude/settings.local.json` and `.claude/skills/a.md`

#### Scenario: Lines that name an ignored folder enter it

- **GIVEN** git ignores `.claude/` and `vendor/`; the files `.claude/skills/a.md`, `tools/.claude/skills/b.md`, `packages/a/.claude/settings.local.json`, `vendor/lib/a.json` and `vendor/x/config.json` exist
- **WHEN** a session worktree is created with one of these lines in `.worktreeinclude`
- **THEN** the line copies only the files beside it, and no notice appears

| Line | Copied files |
|---|---|
| `packages/*/.claude/settings.local.json` | `packages/a/.claude/settings.local.json` |
| `**/.claude/skills/*.md` | `.claude/skills/a.md`, `tools/.claude/skills/b.md` |
| `vendor/lib/*.json` | `vendor/lib/a.json` |
| `/vendor/lib/*.json` | `vendor/lib/a.json` |
| `vendor/**/config.json` | `vendor/x/config.json` |

#### Scenario: Lines that do not name an ignored folder stay out

- **GIVEN** git ignores `.env`, `node_modules/` and `vendor/a/b/`; `vendor/keep` is tracked; the files `.env`, `apps/.env`, `apps/web/.env`, `apps/web/node_modules/pkg/.env`, `node_modules/.env`, `node_modules/pkg/config.json` and `vendor/a/b/config.json` exist
- **WHEN** a session worktree is created with one of these lines in `.worktreeinclude`
- **THEN** the line copies only the files beside it, and no notice appears

| Line | Copied files |
|---|---|
| `.env` | `.env`, `apps/.env`, `apps/web/.env` |
| `*/.env` | `apps/.env` |
| `**/*/config.json` | none |
| `apps/**/.env` | `apps/.env`, `apps/web/.env` |
| `vendor/**/config.json` | none |

### Requirement: Other repositories and worktrees are never copied

The system SHALL NOT copy the folder that holds the session worktrees, nor a folder that is a repository or worktree of its own, even when a pattern matches it.

#### Scenario: Other worktrees and repositories are left out

- **GIVEN** git ignores `.worktrees/` and `tools/`; another session worktree exists; `tools/` holds `a.txt` and the repository `lib`; `.worktreeinclude` holds `.worktrees/` and `tools/`
- **WHEN** a session worktree is created
- **THEN** the worktree has `tools/a.txt`, has no `.worktrees` and no `tools/lib`
- **AND** the notice names `.worktrees/` and `tools/lib/` with the reason `another repository or worktree`

### Requirement: The window stays usable while a worktree is created

Work that the user does while a worktree is created SHALL NOT be lost or repeated. The end of one approval SHALL change only the state of its own request. A second start of a Linear or ClickUp item SHALL be ignored until the first one ends, with success or failure. When a start ends, the system SHALL close the open detail only when it shows the started item.

#### Scenario: Approving one request keeps the edit of another

- **GIVEN** the requests `a` and `b` wait, `a` is approved and still being created, and the prompt of `b` is being edited
- **WHEN** the creation of `a` ends
- **THEN** the edit of `b` is still open with its text

#### Scenario: Each approval keeps its own request busy

- **GIVEN** the requests `a` and `b` were both approved and are being created
- **WHEN** the creation of `a` ends
- **THEN** the approve button of `b` stays disabled

#### Scenario: A repeated start of an item is ignored

- **GIVEN** a worktree start of the item `i1` is in progress
- **WHEN** the user starts `i1` again
- **THEN** one worktree and one session are created

#### Scenario: A finished start can be repeated

- **GIVEN** a worktree start of the item `i1` ended with success or with a failure
- **WHEN** the user starts `i1` again
- **THEN** a new start runs

#### Scenario: A detail opened during the wait stays open

- **GIVEN** a start of the item `i1` is in progress and the user opens the detail of `i2`
- **WHEN** the start ends
- **THEN** the detail of `i2` stays open

### Requirement: The copy never replaces a file and never leaves the repository

The system SHALL NOT replace a file that exists in the new worktree. It SHALL NOT follow or copy a symbolic link, in the source or in the new worktree. It SHALL NOT copy a file that git does not ignore in the new worktree. A copied file and each folder made for it SHALL have the permission bits of the original, at most narrowed by the process mask. A new folder SHALL always give its owner read, write and search. A copied file SHALL NOT be readable by more users than its original at any moment. When a copied file, or a folder made for it, belongs to another group than its original, or one of the two carries an access list, its group SHALL get no more than all other users get. When a folder of the new worktree lets in the group, users of an access list or the other users that the original folder keeps out, a file below it SHALL give that class no access. A worktree whose real place is not inside the `.worktrees` folder of the repository SHALL get no copy, and the notice says `the worktree folder is not inside .worktrees`; this includes a `.worktrees` that the user linked to another place on purpose.

#### Scenario: An existing file is kept

- **GIVEN** the main folder has an ignored, untracked `local.json` with `mine`, the branch `nergal/a-1` tracks `local.json` with `branch`, and `.worktreeinclude` holds `local.json`
- **WHEN** a session opens on `nergal/a-1`
- **THEN** `local.json` in the worktree holds `branch`, and the notice names `local.json` with the reason `already in the worktree`

#### Scenario: A link in the main folder is not copied

- **GIVEN** the ignored `CLAUDE.md` is a link to a file outside the repository, and `.worktreeinclude` holds `CLAUDE.md`
- **WHEN** a session worktree is created
- **THEN** the worktree has no `CLAUDE.md`, and the notice names it with the reason `symbolic link`

#### Scenario: A linked folder in the branch does not redirect the copy

- **GIVEN** the branch `nergal/a-1` tracks `config` as a link to an empty folder outside the repository; the main folder has the ignored `config/secrets.json`; `.worktreeinclude` holds `config/secrets.json`
- **WHEN** a session opens on `nergal/a-1`
- **THEN** the outside folder stays empty, and the notice names `config/secrets.json` with the reason `symbolic link`

#### Scenario: A file in the place of a folder is kept

- **GIVEN** the branch `nergal/a-1` tracks a file `config` with `branch`; the main folder has the ignored `config/secrets.json`; `.worktreeinclude` holds `config/`
- **WHEN** a session opens on `nergal/a-1`
- **THEN** `config` in the worktree is a file with `branch`, and the notice names `config/secrets.json` with the reason `already in the worktree`

#### Scenario: A file the branch does not ignore is not copied

- **GIVEN** the main folder ignores `.env`, the `.gitignore` of the branch `nergal/old-1` does not, and `.worktreeinclude` holds `.env`
- **WHEN** a session opens on `nergal/old-1`
- **THEN** the worktree has no `.env`, and the notice names `.env` with the reason `not ignored on this branch`

#### Scenario: A linked list is not read

- **GIVEN** `.worktreeinclude` is a link to a file outside the repository that holds `.env`
- **WHEN** a session worktree is created
- **THEN** the worktree has no `.env`, and the notice says `.worktreeinclude is a symbolic link`

#### Scenario: A linked worktrees folder gets no copy

- **GIVEN** `.worktrees` is a link to a folder outside the repository, and the ignored `.env` is listed
- **WHEN** a session worktree is created
- **THEN** the worktree is created, the outside folder has no `.env`, and the notice says `the worktree folder is not inside .worktrees`

#### Scenario: A new folder in another group gives it no more than others

- **GIVEN** the worktree folder gives new folders the group `devs`, and the listed `secrets/` has mode `0750` and the group of the user
- **WHEN** a session worktree is created
- **THEN** the new `secrets` folder has the group `devs` and no bits for the group or the other users

#### Scenario: A file below a more open folder is closed to it

- **GIVEN** the tracked folder `config` has mode `0700` in the main folder and `0775` in the new worktree, and the listed `config/local.env` has mode `0644`
- **WHEN** the file is copied
- **THEN** the copy has mode `0600`

#### Scenario: A file below a folder of another group is closed to it

- **GIVEN** `config` has mode `0750` in both folders, the group `devs` only in the new worktree, and the listed `config/local.env` has mode `0644`
- **WHEN** the file is copied
- **THEN** the copy has mode `0604`

#### Scenario: An access list on the worktree folder lets nobody else in

- **GIVEN** the listed `own.env` has mode `0640`, and `.worktrees` has a default access list that gives one more user `r-x`
- **WHEN** a session worktree is created
- **THEN** the `own.env` of the worktree has mode `0600`

#### Scenario: A file with an access list gives its group no more than others

- **GIVEN** the listed `.env` has mode `0600` and an access list that lets one more user read it
- **WHEN** a session worktree is created
- **THEN** the copy has mode `0600`

#### Scenario: An existing folder is never taken as new

- **GIVEN** a folder that Nergal is about to make already exists with mode `0070`
- **WHEN** Nergal makes it
- **THEN** the step fails and the mode stays `0070`

#### Scenario: Permissions are kept

- **GIVEN** a process mask of `022`; ignored `.env` with mode `0600`, `run.sh` with `0755` and `secrets/key.txt` with `0644` in a folder with `0700`; all listed
- **WHEN** a session worktree is created
- **THEN** the copies have the modes `0600`, `0755` and `0644`, and the new `secrets` folder has `0700`

### Requirement: The copy has a limit

For each new worktree the system SHALL copy at most 1,000 files and 256 MiB. It SHALL take the matches in path order and count each file once. A match that does not fit in what is left SHALL be left out whole, with every file in it, and the later matches SHALL still be tried.

#### Scenario: A folder over the file limit is left out whole

- **GIVEN** ignored `node_modules/` with 1,001 files, ignored `z.env`, and both listed
- **WHEN** a session worktree is created
- **THEN** the worktree has `z.env` and has no `node_modules`, and the notice names `node_modules/` with the reason `over the limit of 1,000 files or 256 MiB`

#### Scenario: A folder that git does not ignore itself is one match

- **GIVEN** git ignores `*.log` but not the folder `fixtures`, which holds 1,001 `.log` files; `z.env` is ignored; `.worktreeinclude` holds `fixtures/` and `z.env`
- **WHEN** a session worktree is created
- **THEN** the worktree has `z.env` and has no `fixtures`, and the notice names only `fixtures/`

#### Scenario: Matches share one limit

- **GIVEN** ignored folders `a/` and `b/` with 600 files each, ignored `z.env`, and all three listed
- **WHEN** a session worktree is created
- **THEN** the worktree has the 600 files of `a/` and `z.env`, has no `b`, and the notice names only `b/`

#### Scenario: A file over the size limit is left out

- **GIVEN** ignored `dump.sql` of 268,435,457 bytes and ignored `z.env`, both listed
- **WHEN** a session worktree is created
- **THEN** the worktree has `z.env` and has no `dump.sql`, and the notice names `dump.sql` with the reason `over the limit of 1,000 files or 256 MiB`

### Requirement: A failed copy never costs the worktree

A failure to read the list, to ask git or to copy a file SHALL NOT fail, undo or stop the creation of the worktree and its session. After a failed file the system SHALL go on with the next one and leave no partial copy. The user SHALL get one notice for each worktree with something left out, except for what lies inside a folder that cannot be opened and that no line names. The notice gives the count, the first 5 names in path order with their reasons, and the number of further names. The notice and the log SHALL contain names and reasons, and never file content.

The reasons for one name are `symbolic link`, `already in the worktree`, `not ignored on this branch`, `another repository or worktree`, `over the limit of 1,000 files or 256 MiB`, `not a regular file`, `permission denied` and, for any other failure, `could not be copied`.

A problem with the whole list copies nothing. Its texts are `.worktreeinclude is a symbolic link`, `.worktreeinclude could not be read`, `git could not list the ignored files` and `git could not check the new worktree`.

#### Scenario: An unreadable file does not stop the rest

- **GIVEN** ignored `a.env` with mode `0000` and ignored `b.env`, both listed
- **WHEN** a session worktree `docs-1` is created
- **THEN** the session exists, the worktree has `b.env` and has no `a.env`, and the notice names `a.env` with the reason `permission denied`

#### Scenario: Git cannot list the ignored files

- **GIVEN** `.worktreeinclude` holds `.env`, and the index of the main folder holds the bytes `garbage`
- **WHEN** a session worktree is created
- **THEN** the session exists, the worktree has no `.env`, and the notice says `git could not list the ignored files`

#### Scenario: Git cannot check the new worktree

- **GIVEN** `.worktreeinclude` holds the ignored `.env`, and a checkout hook leaves the index of the new worktree with the bytes `garbage`
- **WHEN** a session worktree is created
- **THEN** the session exists, the worktree has no `.env`, and the notice says `git could not check the new worktree` and names no file

#### Scenario: The list cannot be read

- **GIVEN** `.worktreeinclude` is a folder
- **WHEN** a session worktree is created
- **THEN** the session exists, and the notice says `.worktreeinclude could not be read`

#### Scenario: The notice names what was left out

- **GIVEN** the worktree `docs-1` was created without `CLAUDE.md` (symbolic link) and `node_modules/` (over the limit)
- **WHEN** the notice appears
- **THEN** its title is `2 items not copied to docs-1`
- **AND** its text is `CLAUDE.md (symbolic link), node_modules/ (over the limit of 1,000 files or 256 MiB)`

#### Scenario: An unreadable folder that no line matches stays silent

- **GIVEN** git ignores `data/`, which holds `seed.json` and the folder `pg` with mode `0000`, and `.worktreeinclude` holds `data/seed.json`
- **WHEN** a session worktree is created
- **THEN** the worktree has `data/seed.json`, and no notice appears

#### Scenario: A long notice is shortened

- **GIVEN** the links `l1` to `l7` were left out of the worktree `docs-1`
- **WHEN** the notice appears
- **THEN** its title is `7 items not copied to docs-1`, and its text names `l1` to `l5` and ends with `and 2 more`

#### Scenario: The report carries no content

- **GIVEN** ignored `.env` with `TOKEN=made-up-123`, listed, and a branch that tracks its own `.env`
- **WHEN** a session opens on that branch
- **THEN** the data sent to the window holds `.env` and does not hold `made-up-123`

### Requirement: Every new session worktree gets the copy

The system SHALL apply the list on every path that creates a session worktree: a new session, an approved agent request, a session opened on a branch, a session started from a tracker item, and agent control. It SHALL NOT apply it to a worktree that already existed. No path SHALL do this work on the main thread of the window.

#### Scenario: Each way to create a worktree applies the list

- **GIVEN** ignored `.env` with `A=1` and `.worktreeinclude` with `.env`
- **WHEN** worktrees are created by a new session, by an approved agent request and by opening a session on the branch `nergal/a-1`
- **THEN** each of the 3 worktrees has `.env` with `A=1`

#### Scenario: An existing worktree is not filled again

- **GIVEN** the worktree folder `x-1` exists without `.env`, and `.worktreeinclude` lists the ignored `.env`
- **WHEN** a worktree with the name `x-1` is requested again
- **THEN** the same folder is returned and it still has no `.env`

#### Scenario: Creating a session does not hold the window

- **GIVEN** a copy that takes 5 seconds
- **WHEN** the user creates a session, approves an agent request, or starts a session from a tracker item
- **THEN** the work runs outside the main thread, and the window processes input during those 5 seconds

### Requirement: Copied files do not count as work

The check that names the work a workspace delete would lose SHALL NOT count files copied from the list, since git ignores them in the new worktree.

#### Scenario: A worktree with copies is not at risk

- **GIVEN** a session worktree with no changes besides a copied `.env`
- **WHEN** the user asks to delete the workspace
- **THEN** the dialog lists no work that would be lost for that worktree
