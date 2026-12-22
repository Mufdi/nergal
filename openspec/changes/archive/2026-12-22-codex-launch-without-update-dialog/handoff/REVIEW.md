# Review: codex-launch-without-update-dialog

Findings and verdicts by id: `review-findings.jsonl`. Both reviewers also read the FRI-714 follow-up (27087cdb), which has no change of its own.

## Adversarial (round 1, commits 826d673e and 27087cdb): PASS

- No Important findings. Every requirement has an implementing line, and no interactive Codex launch skips the shared argument builder.
- Nit, ADV1-1, fixed (FRI-714). Nergal started from one of its own Claude Code sessions kept `CLAUDE_CODE_DISABLE_AGENT_VIEW`, so the check for a session busy in the background was skipped. It is removed when a Nergal session id came with it.
- Nit, ADV1-2, fixed (FRI-714). `GIT_EDITOR=true` came along from a Claude Code shell and made `git commit` without a message abort. It is removed when Claude Code exported it.
- Nit, ADV1-3, accepted. The Codex version is read twice at startup by two parsers. They differ only for an alpha build, where the spec asks for silence.
- Nit, ADV1-4, fixed. A comment spoke of one config pair where there are two.
- Nit, ADV1-5, fixed. The module `update_plan_flag` held every launch argument; it is now `launch_args`.

## Security (round 1, same commits): PASS

- No Important findings. The remote tag is reduced to three numbers, the request carries no data of the user or project, and the removal of the variables is sound on every path into the app.
- Nit, SEC1-1, fixed. A malformed answer could be copied whole into the debug log. The log now holds a fixed text.
- Nit, SEC1-2, accepted. Only the user's own Codex config is read, as for the other Codex options.
- SEC1-3 and SEC1-4 repeat the two above.

## Open

- Task 6.3, the manual check with a Codex older than the latest release.
