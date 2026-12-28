# Evidence: vault-note-editing, frontend (groups 2 to 8)

## Commands and results

| Command | Result |
|---|---|
| `npx vitest run src/components/scratchpad src/stores src/lib` after group 2 | 287 files, 2454 tests passed, no scratchpad test edited |
| `npx vitest run` | 457 files, 3657 tests passed |
| `npx tsc --noEmit` | clean |
| `pnpm build` | built (only the chunk warnings for dynamic imports) |
| `git hash-object` on the files of `.red-tests` | all equal, no locked test edited |
| `plan-gate.py vault-note-editing` | PASS |
| `openspec validate vault-note-editing` | valid (long requirement warnings only) |

No cargo command was run here: group 1 and tasks 9.1 belong to the Rust Builder.

## Tests added beyond the Red tests

- `src/components/obsidian/vaultNoteExtra.test.tsx`: undo after `Load disk version`, no poll after the tab closes, one log for an unreadable note, focus of a link when the note goes, reopened tab, held offers (pins of the session record, editor reopened, tab left).
- `src/lib/livePreview/frontmatter.test.ts`: the `frontmatter` option.
- `src/lib/fileWork.test.ts`: the list of note stores.

The held offer of a stopped session and of an unpinned note (task 8.2) is covered by its Red test.

## Deviations from the plan

- `useMarkdownEditor` does not own the attach. It takes the view ref and returns the container ref, and `storeTextFollower` holds the `Load disk version` undo rule. The creation effect has to run after the attach effect of the caller, or a new view reads the text of the previous handle.
- `SavedDocView` takes `attach`, so it owns the handle of its document. The React key that separates documents (R7b) is on the component around it, which also holds the header.
- The reading area has a permanent `tabIndex={-1}`. The element of `SavedDocView` gets one only while the focus is on it, so a click never focuses it.
- The frontmatter color is `var(--secondary-foreground, currentColor)`. The fallback matters only without the theme variables: happy-dom drops a declaration whose variable is not defined, and the highlighter color then shows.
- `plan.md`: two line anchors moved from `ScratchpadEditor.tsx` to `useMarkdownEditor.ts`, because the refactor of step 2 shortened the file.

## Left for the translation change (task 8.5, D7)

The translation change is not merged here. Whoever merges second does this: in the vault note view, pass `loaded: null` to the translation hook while the editor is on screen, so its button and notice hide, and add a test. Returning to the reading view brings the translation back when the text is the same. Header order: name, Translate, live preview button, Edit, Pin, Open in Obsidian. `SavedDocView` passes the document state to `header`, and the editor shows when the tab is in editing mode, the record exists and the note is not read-only.

## Only a walk can prove

- Focus after `leader Shift+M`, the `Edit` button, a conflict choice and a deletion, in WebKitGTK.
- The reason of a read-only note on hover of the `Edit` button (`aria-disabled`, not `disabled`).
- `Ctrl+S` and `Ctrl+click` inside the editor with real key codes and coordinates.
- Frontmatter colors in both themes, text scale of the panel in the editor, header at the smallest panel width.
- Scroll position of the editor after the reading view. The reading view itself is mounted again and starts at the top.
- The reading view has no focus ring after a switch by keyboard, like the markdown preview of file tabs.
- With a real vault: an edit from Obsidian, quit in conflict and the recovery copy.

Tasks 9.3 to 9.5 are open.
