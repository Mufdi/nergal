Linear: FRI-707

## Why

The project instructions live in `CLAUDE.md`, which only Claude Code reads. Codex and other agents read `AGENTS.md`. Keeping one source of truth lets any agent work on the repo with the same rules.

## Scope

- The project instructions move to `AGENTS.md`, with their git history.
- `CLAUDE.md` imports `AGENTS.md` and keeps only Claude Code notes.
- Three specs that require content "in CLAUDE.md" name the project instructions instead.

## Non-goals

- No change to the content of the instructions.
- No rewrite of the implementation detail already in the three requirements.
- No change to app behaviour.

## Decisions

- `AGENTS.md` is the source of truth; `CLAUDE.md` imports it with `@AGENTS.md`. Reason: Claude Code reads `AGENTS.md` only when no `CLAUDE.md` exists.
- The rename uses `git mv`, so `git log --follow AGENTS.md` keeps the history.

## Capabilities

- Modified: `release-ci-signed`, `platform-distribution`, `contributor-docs-accuracy`.

## Risk

risk_tier: low — documentation only; no code, secret or release step changes.
