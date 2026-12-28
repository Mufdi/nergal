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

- Only a walk can show: focus after the key and the button in WebKitGTK, the header at the smallest panel width with the annotation toolbar open, both themes (7.3 to 7.5).

## Translation wiring (task 6.1 here, 8.5 of vault-note-editing), during the merge

- `loaded` is `null` while the editor shows, else the text of the document store. Tests: `specArtifactTranslation.test.tsx` and `vaultNoteTranslation.test.tsx`; the "never takes the text of the editor" case of each fails when `!editing` is removed from `loaded`.
- The plan scroll area carries `data-focus-fallback`, which the link keys skip. Without it the focus fallback of the translation took the place of the panel as the view, and the locked scenario "Escape returns to the view" failed.
- After the merge: `npx tsc --noEmit` clean, `npx vitest run` 477 files and 3776 tests passed, `pnpm build` built.

## Review round 1 (group 7)

- `heldArtifactsAtom` of `savedDocs.ts` names the artifacts with unsaved text. `SpecPanel` adds them to what the change list says (`heldChange.ts`), and `SpecListView` lists a change that the backend no longer has while it holds text.
- A tab offered for held text stays while the panel is mounted, so a save that lands does not take it away.
- The exit waits for the running prune copies, skips dropped documents, and a prune copy marks the text as copied.
- `npx tsc --noEmit` clean, `npx vitest run` 478 files and 3784 tests passed, `pnpm build` built.
