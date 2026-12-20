# Plan: agents-md-instructions

## Verified codebase facts

- `CLAUDE.md:58` holds "Release commands" and `CLAUDE.md:64` its "Key rotation" subsection (`release-ci-signed`).
- `CLAUDE.md:62` states that macOS and Windows bundles are unsigned (`platform-distribution`).
- `CLAUDE.md:54` documents the sanctioned reinstall flow (`contributor-docs-accuracy`).
- `openspec/config.yaml:5` points the context at `CLAUDE.md`.

## Execution order

1. `git mv CLAUDE.md AGENTS.md`. Risk: Claude Code loses the instructions. Mitigation: step 2 in the same commit.
2. New `CLAUDE.md`: `@AGENTS.md` plus the Claude Code skills of the repo.
3. `openspec/config.yaml` context line names `AGENTS.md`.
