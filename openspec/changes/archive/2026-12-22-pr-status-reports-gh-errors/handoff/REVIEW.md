# Review: pr-status-reports-gh-errors

Findings and verdicts by id: `review-findings.jsonl`.

## Adversarial (round 1, commit c7ecb37a): FAIL, fixed

- **Important, ADV1-1, fixed in ee4897d0.** A checks read that found no open PR was handled as a failed read, so the CI badge kept old checks. Such an answer now removes the checks of its session.
- Nit, ADV1-2, fixed in ee4897d0. An older answer could replace a newer one for the same PR. Answers now keep their order per session.
- Nit, ADV1-3, accepted. A network timeout reported by `gh` itself reaches agents as `command_timeout`. The agent gets an error either way.
- Nit, ADV1-4, fixed in ee4897d0. A comment promised more than the code does, and the checks read returned an option that was never empty.
- Nit, ADV1-5, accepted. The first commit also reworded an unrelated comment.

## Security (round 1, commit c7ecb37a): PASS

- No Important findings. No credential was found in the `gh` errors that reach agents, and no caller reads an error as permission to merge, ship or delete.
- Nit, SEC1-1, fixed in ee4897d0. `gh` reads a branch named `123` as PR 123, so auto-merge could be requested for another PR. The number that `gh pr create` prints now decides.

## Verification of the fixes (round 2, commit ee4897d0): PASS

- The four fixes hold and add no new defect.
- Nit, VER2-1, accepted. For a branch with a numeric name, the panel can still show the PR of that number. It is display only and existed before this change.
- Nit, VER2-2, fixed. A comment repeated the function signature.

## Open

- Task 7.3, the walk on the rendered app, with the frontend review of the CI badge.
