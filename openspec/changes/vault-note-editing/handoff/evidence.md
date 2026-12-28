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

## Translation wiring (task 8.5, D7)

Done during the merge of the translation change. The note view passes `loaded: null` while the editor shows, else the text of the document store. Header order: name, Translate, live preview button (only while editing), Edit, Pin, Open in Obsidian. Test: `src/components/obsidian/vaultNoteTranslation.test.tsx`; its first case fails when `!editing` is removed from `loaded`.

## Only a walk can prove

- Focus after `leader Shift+M`, the `Edit` button, a conflict choice and a deletion, in WebKitGTK.
- The reason of a read-only note on hover of the `Edit` button (`aria-disabled`, not `disabled`).
- `Ctrl+S` and `Ctrl+click` inside the editor with real key codes and coordinates.
- Frontmatter colors in both themes, text scale of the panel in the editor, header at the smallest panel width.
- Scroll position of the editor after the reading view. The reading view itself is mounted again and starts at the top.
- The reading view has no focus ring after a switch by keyboard, like the markdown preview of file tabs.
- With a real vault: an edit from Obsidian, quit in conflict and the recovery copy.

Tasks 9.3 to 9.5 are open.

# Evidence: frontend review, walks and gates (2026-12-28)

- Whole Rust suite on the integration branch: 5485 passed, 0 failed, 8 ignored; clippy with `--all-targets` clean; format clean. `npx vitest run`: 485 files, 3805 tests, all passed.
- Walks C, D and E in WebKitGTK with an isolated profile and a temporary vault. No text was lost in any run. The first one froze the app in a long note (4 of 4): an endless loop of `@codemirror/view` 6.44.4. With 6.44.5 and `view.focus()`: 0 of 22 runs froze.
- Tests cannot cover the freeze, the jump to the top or typing at the DOM selection: happy-dom has no layout and no native editing.

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | `@codemirror/view` 6.44.4 to 6.44.5, whose changelog names the loop; the other manifest change belongs to `markdown-translation` |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | `clippy::type_complexity` on a test module of the translation, for its tuple fixtures |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PASS | round 1, no open finding |
| 2. Red locks | PASS | 0 locked files edited by a later change |
