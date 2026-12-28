Linear: FRI-777

## Why

A new worktree holds only tracked files. Files that git ignores, such as `.env` or a private `CLAUDE.md`, are missing, so the agent starts without them. Today the user copies them by hand each time.

## Scope

- A `.worktreeinclude` file at the repository root lists the ignored files that each new worktree gets.
- Nergal copies them before the session starts, on every path that creates a session worktree.
- A notice names what was not copied and why.
- Creating a worktree session no longer runs on the window's main thread.

## Non-goals

- No setup or teardown scripts and no settings. The rest of the original issue stays for later.
- No links to shared files. Each worktree gets its own copy.
- No copy into worktrees that already exist, and no copy back to the main folder.
- No cleanup of files that containers leave behind.
- Worktrees that the agent CLI creates itself. Claude Code applies the file there.

## Decisions

Settled by the user:

- **Only `.worktreeinclude`.** It solves the reported problem without a script runner.
- **Root of the repository, gitignore syntax, same behavior as Claude Code.** One file then serves both tools. Claude Code copies, never links, and takes only files that match and that git ignores.
- **A missing file is not an error.** Most repositories have none.
- **Never copy everything that git ignores.** That can be many gigabytes, and some of it breaks a worktree.

Chosen in planning; the user can overrule them:

- **A line enters an ignored folder only when it writes the name of that folder.** Wildcards may stand for the folders above it. So `packages/*/.claude/settings.local.json` works, and `.env`, `*/.env` and `apps/**/.env` never search `node_modules/`. A line that stays out raises no notice.
- **Two cases are stricter than the Claude Code documentation.** There, `**/.claude/*/a.md` also enters a separately ignored `.claude/cache/`; here the line must write `cache`. The same holds for lines that do not start with `**/`: `vendor/**/config.json` does not enter a separately ignored `vendor/a/b/`.
- **Limit of 1,000 files and 256 MiB for each worktree.** What does not fit is left out whole and named. Claude Code documents no limit.
- **Symbolic links are not copied.** They are named in the notice.
- **A file that the new branch does not ignore is not copied.** There, git would offer a secret for the next commit.
- **Silence when everything was copied.** The notice appears only when a matched file was left out.
- **The ClickUp path gets the same change.** ClickUp is frozen, but it creates worktrees through the same place.

## Capabilities

### New Capabilities

- `worktree-include`: which ignored files a new worktree gets, the limits, and the notice.

### Modified Capabilities

None. `agent-spawned-worktrees`, `local-branches` and `worktree-removal` keep their requirements.

## Risk

risk_tier: critical — the change copies files with secrets into folders whose content a branch controls. A branch could redirect a write through a link or stop ignoring a secret.
