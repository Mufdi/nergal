Linear: FRI-802

## Why

The agent changes files in rounds. After each round the user reviews every file again, because nothing says which files are new since the last look.

## Scope

- The user marks a file of the session diff as viewed, with a button or `V`.
- The user marks a file of a pull request diff the same way.
- When the diff of a viewed file changes, the mark turns into "Changed since viewed".
- The file lists show both states: the Files list, the file list of the full view, the PR file picker and the PR file list.
- The marks survive a closed panel and a restart of the app.

Ceremony: standard.

## Non-goals

- No mark on a file of a past commit. A commit does not change.
- No mark from a list without an open diff. The mark says that the user saw the diff.
- No sync with the "Viewed" boxes of GitHub.
- No diff between the viewed version and the new one.
- No jump to the next file after a mark.
- No agent command for the marks.

## Decisions

Settled by the user:

- The mark belongs to Nergal and is built with the new diff panel, so it is built once.
- A mark survives when the panel closes and opens again.
- A viewed file that the agent changes again shows as changed since the last review.

Defaults taken by the orchestrator (reversible):

- A mark compares the text of the diff. Staging a file keeps the mark. An edit, or a base that moves under the lines, ends it.
- A mark belongs to one session, or to one pull request of a workspace.

## Capabilities

- New: `diff-viewed-files`.
- Checked and unchanged: `git-panel-v2`, `zen-mode`, `keyboard-shortcuts`, `pr-review-guide`.

## Risk

risk_tier: critical — a schema migration adds two tables to the user's database. The tables are new and hold no existing data.
