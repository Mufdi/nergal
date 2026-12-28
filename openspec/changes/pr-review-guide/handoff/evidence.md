# Evidence: frontend of pr-review-guide

## Verification

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run` | 441 files, 3514 tests, all passed. The log holds one happy-dom iframe notice from `ArtifactsPanel.test.tsx` |
| `pnpm build` | built |
| `git hash-object` against `handoff/.red-tests` | the 5 locked files are unchanged |
| `openspec validate pr-review-guide` | valid; only "requirement text is very long" warnings on the delta spec |

Existing PR viewer tests are unedited and green. No mistake was found in the locked files. No cargo command ran.

## Added tests

- `src/lib/prGuide.test.ts`: the lookup of the last chunk of an older diff, and equal chunks in one file (task 5.2).
- `src/components/git/prGuideViewLoad.test.tsx`: the Diff view failed to load while the guide shows (task 5.2).

## Deviations from the plan

- The guide entry keeps the parsed chunks of its diff, not the diff text. Nothing reads the text again.
- Coming back to the Diff view by any route scrolls to its active chunk, not only after `G` or `Open in Diff`.
- A file name shows again when the files of a section alternate, so each chunk stays under its own file.
- Task 6.2 stays open: only `head_ref_oid` in the TypeScript type and the notice are done. The list command does not send the field yet.

## Open

- Tasks 1.1, groups 2 and 3, the Rust part of 6.2, and 7.3 to 7.6.
- `generate_pr_guide` and `cancel_pr_guide` do not exist yet. Until they do, `Write guide` shows the error text of the failed call.
- Only a walk can prove: the scroll to the active chunk, the fit of the view strip, notices and chunk headers in a narrow panel and the full view, `event.code` of `G` under WebKitGTK, focus rings, and the cost of a page of 100 chunks.
