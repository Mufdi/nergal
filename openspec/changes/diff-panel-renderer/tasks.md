## 1. Model

- [ ] 1.1 Test (Red): "Missing final newline", "Separator content"
- [ ] 1.2 Extend the parser in `src/lib/prDiff.ts`: chunk ranges, the no-newline mark, the no-chunk reasons (binary, rename, empty new or deleted file, mode).
- [ ] 1.3 Add `src/lib/diffModel.ts`: trailing newline, CRLF, split pairs, gaps, chunk mapping by `ownFile` (active and collapsed, merge and split), per-section raw text. Delete `parseDiff` from `DiffView.tsx`.

## 2. Virtual rows in the diff panel

- [ ] 2.1 Test (Red): "A very large diff mounts few rows", "A view that grows with its content stays bounded"
- [ ] 2.2 Add `diffLayout.ts`, `diffMetrics.ts`, `DiffRows.tsx` and `DiffRow.tsx` with today's colours; unified and split; sticky separators; unified `min-width`.
- [ ] 2.3 Use the list in `DiffView.tsx`; make the Files list wrapper a flex column so the inline diff scrolls.
- [ ] 2.4 Update the filler guard in `panelTextScale.test.tsx` (split cells stretch) and record the new hash and ruling in `adjustable-text-size/handoff/.red-tests`.

## 3. Keys and collapse

- [ ] 3.1 Test (Red): "Keys move between chunks", "Only the full view answers while it is open", "Collapse from the middle of a huge chunk"
- [ ] 3.2 Move chunk navigation to the height table; collapse restores the separator; keep the gating code.
- [ ] 3.3 Test (Red): "A chunk key renders no other block again"
- [ ] 3.4 Memoize blocks and add `diffProbe.blockRendered`.

## 4. Refresh and states

- [ ] 4.1 Test (Red): "Lines added above keep the top line", "The active chunk disappears", "A collapsed chunk stays collapsed and a late answer is dropped"
- [ ] 4.2 Key state by session, file and commit; restore anchor, active and collapsed chunks; drop stale answers.
- [ ] 4.3 Test (Red): "The top line is deleted", "A repeated top line follows its own copy"
- [ ] 4.4 Anchor on the nearest line that is unique before and after.
- [ ] 4.5 Test (Red): "Two chunks merge", "A chunk splits"
- [ ] 4.6 Apply the chunk mapping to the active and collapsed chunks.
- [ ] 4.7 Test (Red): "Loading, refresh and error", "Diffs without text chunks"
- [ ] 4.8 Add the no-chunk messages in their priority order.

## 5. Size changes

- [ ] 5.1 Test (Red): "A wider split panel wraps less", "A live text size change", "Wide characters and measured rows"
- [ ] 5.2 Add column counting, measured heights, invalidation on width, font and scale, and the above-view correction.

## 6. Copy

- [ ] 6.1 Test (Red): "A selection across changed lines", "Split copies one side", "A selection longer than the view"
- [ ] 6.2 Test (Red): "A selection that ends outside the code", "A drag from the separator copies the new side", "A collapsed chunk inside a selection"
- [ ] 6.3 Add the `copy` listener on `document`, gated to the active view, with the one end rule, selection pinning and the split side lock (no cell: right).
- [ ] 6.4 Test (Red): "Copy diff in the diff panel", "CRLF, renames and very long lines"
- [ ] 6.5 Add the `Copy diff` button, the toasts and the `old → new` header.

## 7. PR Diff view

- [ ] 7.1 Test (Red): "The PR view centres the chunk", "Copy diff in the PR viewer"
- [ ] 7.2 Test (Red): "Copy diff covers a quoted file name", "Another pull request starts fresh", "Collapsed chunks survive a file round trip"
- [ ] 7.3 Use the list in `PrViewer.tsx` with the separator and note slots; derive the parse from the text of the current PR; reset only on another PR, keep the collapsed chunks across files and open a file at its active chunk; delete `hunkRefs`; add `Copy diff` and `No text changes`.
- [ ] 7.4 Run the existing PR tests, the locked guide tests included.

## 8. Annotations

- [ ] 8.1 Test (Red): "A draft survives a long scroll", "A saved annotation keeps its place in the height", "Annotating a chunk that scrolled away"
- [ ] 8.2 Add note items, their measured height, draft pinning and the scroll on `a`.
- [ ] 8.3 Test (Red): "A background refresh keeps the draft", "A focused annotation control stays mounted"
- [ ] 8.4 Keep note keys stable, pin the focused item, map active and collapsed chunks on PR refresh.

## 9. Look: rows and header

- [ ] 9.1 Test (Red): "Header proportion"
- [ ] 9.2 Add the separator, gutter, change bar, header, active state in `--primary` and empty-cell pattern.
- [ ] 9.3 Screenshot check: unified and split, dark and light, against plan.md "Colour values".

## 10. Look: word marks

- [ ] 10.1 Test (Red): "Word marks"
- [ ] 10.2 Add `src/lib/wordDiff.ts` and the marks.

## 11. Look: syntax colours

- [ ] 11.1 Test (Red): "Colours in a CSS fragment", "A chunk that starts inside a comment", "A language without a parser"
- [ ] 11.2 Add `src/lib/diffHighlight.ts`: parsers, segments, prefixes, 8 ms queue, mounted blocks only.

## 12. Themes and Guide view

- [ ] 12.1 Test (Red): "Contrast in all themes", "Guide rows"
- [ ] 12.2 Add the variables to `globals.css` with the dracula and monokai overrides.
- [ ] 12.3 Use `DiffRow` in `PrGuide.tsx` with marks and colours; delete `PrDiffRow.tsx`.

## 13. Verification

- [ ] 13.1 `npx tsc --noEmit` and `npx vitest run` pass; every `.red-tests` hash of the touched tests matches.
- [ ] 13.2 `pnpm build` passes and `package.json` has no new dependency. No Rust file changes.
- [ ] 13.3 Sweep the added comments (WHY only) and `git diff` for machine paths.
- [ ] 13.4 gui-sandbox, built app, 3 runs each, with the load noted: 5,000 lines and 20,000 lines, unified and split, one chunk and many. First paint under 200 ms; no scroll frame over 100 ms; `j`/`k` and `Space` answer; no blank frame.
- [ ] 13.5 gui-sandbox walk in WebKitGTK: mouse selection with drag-scroll and Shift+click then Ctrl+C in unified and split; a triple click then Ctrl+C; a drag that ends on a separator and on the header; Ctrl+A with the diff focused; horizontal scroll of a long line; split after resizing the panel; `Ctrl` `+`/`-` with a diff open; an annotation typed, scrolled away and saved; the inline diff of the Files list; chunk keys and `Ctrl+←/→` in panel, full view and PR view; dark, light, dracula and monokai.
- [ ] 13.6 Update `openspec/specs/` through the archive flow and check `docs/design.md` for the new diff colours.
