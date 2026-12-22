Linear: FRI-705

## Why

Codex shows an "Update available" dialog at startup when a newer release exists. The dialog holds the session until someone picks an option, so a prompt sent at launch is not delivered. Codex releases almost daily, so this happens often.

## Scope

- Nergal launches Codex with its startup update check turned off, for new and resumed sessions.
- Nergal tells the user about a newer Codex release with a toast that blocks nothing.
- An explicit choice in the user's Codex config wins over both.

## Non-goals

- Nergal does not run the Codex installer. The toast names the command.
- Nergal does not detect the dialog on the terminal screen.
- Nergal adds no setting. The Codex config key is the switch.

## Decisions

- The bug is fixed before the v0.6.0 release (user, 2026-12-22).
- The fix removes the cause, not the symptom: no screen reading (issue FRI-705, option 1).
- The user still learns about a new version (issue FRI-705, closing criterion).

## Capabilities

- `codex-adapter` (modified): launch arguments, their order, and the new-version notice.
- `agent-spawned-worktrees` (modified): the exact arguments of a revived session, which now name the config pairs.

## Risk

risk_tier: medium — one more anonymous HTTPS read of a public GitHub API that the app already uses for its own updates. The answer is compared as a version number and shown as text. It never reaches a shell, a path or a command. The `spawn(` in the specs is the existing Codex launch; this change adds one constant argument pair to it.
