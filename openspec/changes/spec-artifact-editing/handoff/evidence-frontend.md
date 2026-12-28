# Evidence, frontend (groups 2 to 6)

## Commands

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run` | 464 files, 3686 tests passed |
| `npx vitest run src/components/spec/specArtifactExtra.test.tsx` | 4 passed (one added after the full run) |
| `pnpm build` | built |
| `plan-gate.py spec-artifact-editing` | PASS |
| `openspec validate spec-artifact-editing` | valid |

The locked tests were not edited. The tab tests of the panel, the vault note tests and the scratchpad tests are unchanged and green.

## Tests added beyond the Red ones

`src/components/spec/specArtifactExtra.test.tsx`: a failed first read, a read in flight when annotation mode starts, the message and the removal of a document with no view, one recovery copy when a session goes during an exit.

## Deviations

- A file whose read failed disables Edit with `This file could not be read.`. R2 names no text for this case, and without one the button would be enabled and do nothing.
- The toggle event is `nergal:toggle-doc-edit` (`TOGGLE_DOC_EDIT_EVENT`), shared by vault notes and spec artifacts.
- The exit and prune copy loop is `copyForPrune` in `src/stores/savedTextWork.ts`, used by the spec documents. `fileAutosave.ts` keeps its own.

## Open

- 6.1: the translation change is not merged in this worktree. The coordinator does the wiring after the merge.
- Only a walk can show: focus after the key and the button in WebKitGTK, the header at the smallest panel width with the annotation toolbar open, both themes (7.3 to 7.5).
