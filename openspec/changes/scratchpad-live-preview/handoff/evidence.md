# Evidence: groups 1 to 8

## Runs

Rust, through the worktree wrapper:

```
clippy --all-targets -- -D warnings : Finished `test` profile (no warnings)
full-test                           : test result: ok. 5388 passed; 0 failed; 8 ignored
rtk proxy cargo fmt --check         : exit 0
```

Frontend:

```
pnpm vitest run  : Test Files 4 failed | 440 passed (444), Tests 12 failed | 3560 passed (3572)
npx tsc --noEmit : clean
pnpm build       : built
```

The 12 failures:

- 8 in `scratchpadPreviewWiring.test.tsx`: group 12, not built here.
- 4 locked tests: a fault of the locked harness, described below.

## Per group

- 1, 2 (backend write, watcher, cleanup): covered by the Rust full suite, the Red tests of `scratchpad/mod.rs` and `scratchpad_tests.rs` included.
- 3 to 6, and 7.2 to 7.4, 8.1 to 8.4, 8.6 to 8.10: `scratchpadDisk`, `scratchpadChoice`, `scratchpadExit`, `scratchpadInvariant`, `scratchpadCtlWrite`, `scratchpadHandlers` tests.
- 7.1 and 8.5 stay open: one Red test of each cannot pass with the locked harness.

## Fault in the locked harness

`src/test/scratchpadWorld.tsx`: `launch` returns `{ ...backend, ... }`, a copy. The disk handlers read `failWrites`, `reportWrites` and `onText` from the original object, so a test that sets them on the world changes nothing. Consequences:

- `failWrites` never fails a write: "A failed save keeps the text" and "Closing a tab after a failed save asks" cannot pass.
- `onText` is never called, so the invariant test never marks a text as shown: seeds 2 and 3 count a correct `Keep mine` as a loss.
- "Own-writes are suppressed" passes, but with reports on.

Checked with a temporary copy of the harness that forwards the three properties (removed afterwards): the four locked files passed 49 of 49. The same copy also passed 150 more seeds of the invariant passed, and 500 seeds of a wider variant with outside deletes, tab close and restore, discard, held reads and held saves.

The fix for the harness: return the world with accessors that forward those three properties to the disk object.

## Deviations

- R6: `Close without saving` and `Discard note` drop the controller after the close answered, not before, so a failed close keeps the text.
- R6: an attached note whose tab left the list is dropped when its editor detaches, not at the list answer, so no editor ever writes into a dropped controller. If it gets unsaved text meanwhile, its tab comes back.
- `createSavedText` takes one more option than the plan table, `onMissing`.
- An attached note that already holds text is read again, in case the watcher missed a change.
- `scratchpad_tests.rs`: besides the own-write assertion, the then unused `sha256` import was removed.
- `write_note` is now `#[cfg(test)]`.

## Paths the tests do not cover

- An outside delete that lands after a write reached the disk but before its answer: the note leaves as a deleted note without unsaved text, because the text was on disk.
- A quit where the recovery copy itself fails loses the unsaved text, as for file tabs; it is only logged.
- A folder change made by an agent saves nothing first; the compare turns a difference into a conflict (accepted in plan.md).

Orchestrator, after the Builder: the locked helper `src/test/scratchpadWorld.tsx` returned a copy of the fake disk, so `failWrites`, `reportWrites` and `onText` set by a test had no effect. One change (the helper returns the same object) and a new hash. No assertion changed.

## Review round 1 (group 13)

- The new TS tests failed first on their findings; `scratchpadReview.test.tsx` and `loadDiskUndo.test.tsx` are locked. The Rust test of `read_tab_text` shares its file with production code, so it has no lock.
- `Load disk version` is undoable instead of a reset of the history: one undo gives the text of the user back.
- 13.7 has no test: the test DOM has no layout, so its visible part is the whole note.

## Walk fixes and gates (2026-12-28)

- "A discarded note leaves no message" failed first: one message about the discarded note.
- The walk in WebKitGTK of 14.4 passed on every item of its list.

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | the manifest change belongs to `markdown-translation`, on the same branch |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | `clippy::type_complexity` on a test module of the translation, for its tuple fixtures |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PASS | round 1 done, findings in `review-findings.jsonl` |
| 2. Red locks | PASS | 15 locked files, 0 edited by a later change |

## Rust mutation of the block (2026-12-28)

55 mutants of the changed lines (whole block against main), run with the tests of the changed modules only: 34 caught, 8 did not compile, 13 missed. An earlier partial run had found one more, a read error taken for a missing note; it was fixed with `a_folder_that_cannot_be_read_is_not_a_missing_note` before this run. Five of the missed ones now have a test (size limit in `save_note` and `write_checked`, a missing note, the temporary file cleanup): a second run of those functions caught 18 of 18 that compile.

The 8 left have no unit test, because they need a running Tauri app: `ScratchpadState::rewatch`, the commands `scratchpad_read_tab` (3) and `scratchpad_close_tab`, and `handle_event` of the watcher (3).
