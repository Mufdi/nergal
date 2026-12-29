# Plan: diff-panel-renderer

The reference prototype is the spike of 2026-12-28 (outside the repo). Its numbers: the current panel paints 5,000 lines in 1,483 ms (unified) and 2,739 ms (split). Blocks of 50 rows with 0.25 viewport of overscan paint 20,000 lines in 69 to 101 ms, answer a key in 33 to 82 ms and keep scroll frames under 51 ms.

## Decisions

**Modules.** `src/lib/diffModel.ts` (file model on top of `parsePrDiff`), `src/lib/diffLayout.ts` (blocks, heights, range, anchor; pure), `src/lib/wordDiff.ts`, `src/lib/diffHighlight.ts`, and `src/components/diff/` (`DiffRows.tsx` list, `DiffRow.tsx`, `diffMetrics.ts`, `DiffHeader.tsx` parts shared by both headers). `parseDiff` of the panel and `PrDiffRow.tsx` are deleted.

**Blocks.** The list holds two item kinds: a row block (at most 50 rows, never across chunks; the separator is the first row of a chunk) and a note (the annotation of a chunk, between the separator and its lines, so the first block of an annotated chunk is split there). Alternative: a window of single rows. It changes the DOM on every scroll step and re-renders more.

**Heights.** Each item has a computed height: 28 px per separator, 18 px per row, both times the panel text scale. An unmeasured note is 12 px plus 18 px per text line (saved) or 110 px (draft), times the scale. In split a row is the larger wrap count of its two cells: `ceil(columns / cellColumns)`, with tabs to stops of 4 and East Asian wide and emoji code points as 2 columns. `cellColumns = floor((width / 2 - (digits + 3) * charWidth - 10) / charWidth)`. A mounted item reports its real height, which replaces the computed one until width or scale changes. Alternative: computed only. Wide characters in fallback fonts and notes would drift.

**Restore.** An anchor is (line, its offset from the view top). After collapse, width or scale change the lines are the same objects: the anchor is the top line, and a collapsed one falls to its separator. After a refresh the lines are new: a line's key is `(type, old number, text)`, or `(add, text)` without an old number. The anchor is the line nearest to the top, in rows, whose key occurs once among the file's visible lines both before and after (ties: below). A pair row qualifies through either line. With no such line, `scrollTop` stays. A measured height of an item entirely above the view adds its difference to `scrollTop` (WebKitGTK has no `overflow-anchor`). Alternatives: raw `scrollTop` (added lines move the text); match the top line by number or nearest equal text (repeated and edited lines jump); a full line diff (more code for the same cases).

**Chunk identity across refresh.** New chunk N continues old chunk O when both have the same `ownFile` and their old-side ranges overlap (an empty range counts as its start line). Active: the first N that continues the old active one; else the first N after it in diff order (a later old start in the same `ownFile`, or a file that the old diff lists later), else the last. Old numbers are never compared across files. Collapsed: N only when it continues at least one chunk and all of them were collapsed, so a merge never hides visible lines and a split keeps both halves hidden. Alternative: compare the text, as `locateChunk` does. The agent edits that text. The old side is stable only while `HEAD` does not move. After a commit the same rules run on a diff against another version, and a clean file reads as all added; the view may move, which is accepted.

**Scroll targets** come from the height table, never from `scrollIntoView`, and are instant. Panel: separator top at the view top. PR: centred. Both clamp to `[0, total - viewport]`. A request made before metrics exist is applied when they arrive (the PR view switch needs this).

**Mounted range.** Items that intersect `[top - 0.25 * h, top + 1.25 * h]`, plus pinned items. `h = min(clientHeight || window.innerHeight, window.innerHeight)`, so a container that grows with its content cannot mount everything. A zero size after a real one (hidden panel) is ignored. Scroll events commit with `flushSync`; other changes use a layout effect.

**Pinned items.** Computed at each range pass, from live state, not from blur events: the items of the selection anchor and focus, the item that contains `document.activeElement`, and the note with an open draft. Keys are stable (`ownFile:oldStart:block number`, `note:hunkIndex`) and order never changes, so React never moves a pinned node. Spacers are keyed by the item that follows them.

**Row DOM.** One row element with the line numbers as a `::before` of a data attribute, then a sign element, then a code element. Split is a flex row of two such cells; the empty cell stretches. No `position` per row (in the spike it cost 44 to 205 ms per scroll frame). Alternative: the spike's single element per row. A locked test reads the sign as the element before the code. Separators and notes are `position: sticky; left: 0` with the view width. Unified content gets `min-width` from the longest line of all chunks, mounted or not.

**Copy.** One rule. The `copy` listener sits on `document`, and only the list of the active view answers (the same gate as the keys, passed as a prop). It acts when the selection range touches a row of its list, the event does not come from a text field, and the result has at least one line. Each end becomes (row, column): inside the code of the chosen side, its character offset; elsewhere in a row, column 0 if it is before that code in document order, else the row end. A separator or note is the boundary at its place; an end outside the list is the edge of what shows at the copy (first row before it, last row after it, from the height table and `scrollTop`), never past the other end; with both ends outside (Ctrl+A) it is the list start and end. The text is then built from the model for all rows between, so unmounted rows are included. A row without the chosen side adds nothing. The side is the cell of the anchor, else always the new one (right). `mousedown` and `selectionchange` set a side attribute by that same rule, so CSS highlights only what is copied. A collapsed chunk has no rows, so a selection skips its lines. Alternative: act only when both ends are in code, else native. Native copy silently drops unmounted rows.

**Copy diff** uses the existing `terminal_clipboard_write` command (alternative: `navigator.clipboard`, which is not the Wayland-safe path of this app) and shows a toast `Diff copied` or `Copy failed`. It copies the `diff --git` sections of the `ownFile` of every shown chunk, in diff order; a file without chunks gives its own section.

**Colours.** CSS variables in `globals.css`, not `currentHighlightStyle()`: it gives 2.8:1 on light strings, knows two themes only and needs a remount. Parsers come from the installed language packages (`ts tsx mts cts js jsx mjs cjs json md markdown mdx css scss html htm rs`). Each chunk side is parsed once, in segments of 2,000 lines, only for mounted blocks, in slices of 8 ms after paint. A line over 2,000 characters is parsed as empty. A segment with error nodes is retried with the prefixes `function _(){`, `class _{`, `const _={` (Rust `fn _(){`, `impl _{`, `struct _{`; CSS `a{`), plus `/*` when the first `*/` comes before any `/*`; the first result with fewest error nodes wins. Never a prefix that opens a string.

**Word marks.** Lazy, per mounted pair, paired by position inside a removed/added group (as split does today). Token LCS after trimming common ends; no marks over 500 characters, over 40,000 matrix cells, or under 40% common non-space characters.

**Test seam.** happy-dom has no layout. `diffMetrics` exposes `viewport(el)`, `charWidth(probe)`, `itemHeight(el)` (null keeps the computed value) and `observe(el, callback)` (a `ResizeObserver` on the scroller, a 100-character probe and mounted items). `diffProbe.blockRendered(key)` is a no-op that the render test spies on. Tests replace these with `vi.spyOn`; text scale is set through the real config atom.

| Scenarios | Injected |
|---|---|
| Bounded rows, keys, collapse, copy | viewport 720 high; `itemHeight` null |
| Refresh, anchor, merge, split | viewport 100 high; second answer of the mocked diff command |
| Split wrap | `charWidth` 7, width set so a cell holds 44 then 94 columns; `observe` callback fired by hand |
| Wide characters | viewport 720 high, 44 columns; `itemHeight` null, then 100 for the whole first block (separator 28 + row 72) |
| Annotations | viewport 100 or 720 high; `itemHeight` 80 for the note |
| Grows with content | `window.innerHeight` 720; `viewport` returns 360,028 |
| Colours, word marks, rows, contrast | none (contrast parses `globals.css` as text) |

### PR draft states

```mermaid
stateDiagram-v2
  [*] --> None
  None --> Open: a (mount note, scroll separator to top if the field is not fully in view, focus)
  Open --> Pinned: scrolls out of view (stays mounted)
  Pinned --> Open: scrolls back
  Open --> Saved: Ctrl+Enter or Save (focus to scroller)
  Open --> None: Esc, or empty save
  Saved --> Open: a
  Open --> Hidden: file switch, Guide view, chunk gone
  Hidden --> Open: chunk shown again (text from the draft atom)
  Saved --> Unmounted: out of view, not focused (height kept)
  Unmounted --> Saved: in view
```

A `Pinned` state is also `Open`: the same transitions apply. `a` on another chunk stores the open text first, as today.

### Focus destinations

Save and `Esc`: the scroller, as today. Delete button, or a draft whose chunk disappears on refresh: the PR viewer's layout effect puts focus on the scroller. Collapse never unmounts a note. A focused element inside the list is pinned, so scrolling never drops focus. A refresh or size change never calls `focus()`.

### Edge cases

| Case | Behaviour |
|---|---|
| Trailing `\n` of the diff | stripped by the model, so no extra empty row |
| `\ No newline at end of file` | parser marks the previous line; rows show the text from a pseudo-element, so copy omits it |
| CRLF | `\r` removed from row content; `Copy diff` keeps the raw text |
| No chunks | panel message by priority: binary, rename, empty new, empty deleted, mode, else `No changes`; the PR picker still lists only files with chunks, and a PR with none reads `No text changes` |
| Rename with chunks | header `old → new` |
| 100,000-character line | one row; no colour, no word marks |
| Chunk with a collapsed separator | `N lines hidden` (`1 line hidden`); the note stays |
| Quoted file name | two files can show under one `filePath`; keys, chunk mapping and `Copy diff` use `ownFile` |
| Another file, commit or session (panel); another PR (viewer) | full reset. The viewer has no `key` prop, so its state carries `(workspace, PR)` |
| File change inside a PR | collapsed set (all files) stays and is mapped on every refresh; the file opens at its active chunk, so `Open in Diff` lands on its chunk. The line anchor applies only between two reads of the same file |
| Out-of-order refresh answers | a request counter in the panel drops all but the last |
| Refresh error | error replaces the rows, as today |

## Verified codebase facts

- The panel has its own parser and drops nothing on `\`: `src/components/plan/DiffView.tsx:34-106`. A refetch resets the active chunk and the collapsed set and has no stale guard: `src/components/plan/DiffView.tsx:429-454`.
- Panel keys are window capture listeners gated by Zen and file picker state: `src/components/plan/DiffView.tsx:509-574`. Arrows and `j`/`k` act only with more than one chunk.
- The scroller is `src/components/plan/DiffView.tsx:712-718`. Split is a table with a fixed-height filler: `src/components/plan/DiffView.tsx:312`, `src/components/plan/DiffView.tsx:338-395`.
- `parsePrDiff` treats any line without `+`, `-` or `@@` inside a chunk as context, so `\ No newline` advances both line numbers: `src/lib/prDiff.ts:110-123`. Header prefixes are skipped only before the first chunk: `src/lib/prDiff.ts:72-87`. A quoted file name keeps the previous file as owner: `src/lib/prDiff.ts:57-69`.
- The PR viewer parses in two places (`src/components/git/PrViewer.tsx:249`, `src/components/git/PrViewer.tsx:322`) and filters rows by the selected file: `src/components/git/PrViewer.tsx:950`. Its region label is `PR #N diff for <file>`: `src/components/git/PrViewer.tsx:944`.
- A quoted name shows under the previous file; a locked fixture has old starts 1, 20, 1 under `a.ts`: `src/components/git/prGuideViewKeys.test.tsx:172-178`. The viewer is mounted without a `key`: `src/components/git/chips/PrsChip.tsx:220`.
- The panel diff is against `HEAD`, with a `--no-index` fallback that shows a clean or untracked file as all added: `src-tauri/src/worktree.rs:1216-1246`.
- Draft and annotations are keyed by the chunk number of the whole PR: `src/stores/git.ts:301-306`. An open draft blocks `M`: `src/components/git/PrViewer.tsx:624`.
- The PR viewer focuses its scroller when a focused control is removed: `src/components/git/PrViewer.tsx:557-563`. After a view switch it scrolls to the active chunk: `src/components/git/PrViewer.tsx:549-555`.
- The Guide view renders `hunk.body` with `PrDiffRow`: `src/components/git/PrGuide.tsx:353`.
- A locked test helper reads the sign as the previous sibling of the code text: `src/test/prGuideWorld.tsx:260-262`.
- The text size test requires every CSS rule that uses `--panel-text-scale` to be under `[data-text-scope]`: `src/styles/panelTextScale.test.tsx:192-197`. Its filler guard requires the literal filler class in `DiffView.tsx` when no `h-[18px]` exists: `src/styles/panelTextScale.test.tsx:315-326`. The file is locked by `adjustable-text-size`.
- The scale atom is `src/stores/textSizeAtoms.ts:29`.
- The inline diff of the Files list sits in a `max-h-64 overflow-hidden` box without a definite height: `src/components/git/chips/FilesChip.tsx:489-491`.
- Other hosts: `src/components/layout/RightPanel.tsx:618`, `src/components/zen/ZenMode.tsx:262`.
- `@lezer/highlight` is a direct dependency, `@lezer/common` is not (`package.json:42`): import no types from it. Language choice today: `src/components/editor/CodeEditor.tsx:57-85`.
- Clipboard command: `src-tauri/src/pty.rs:3015`. Theme blocks start at `src/styles/globals.css:55`; light is `src/styles/globals.css:144`; custom themes inherit their base theme.
- Checked with the installed parsers on 2026-12-28: `a{` turns `color: red;` from 2 error nodes into 0 with `color` as a property. `/*` turns ` * Returns the id.` / ` */` / `const id = 1;` from 6 error nodes into 0.

### Colour values

| Variable | Dark | Light |
|---|---|---|
| keyword / string / number | `#d8a0ea` `#a9d18c` `#e0ac7a` | `#6d28d9` `#0f5a25` `#0b5c73` |
| comment / type / function | `#a4abba` `#e9c989` `#7fc0f5` | `#52525b` `#0b5c73` `#1e40af` |
| property / tag / operator / meta | `#f0a0a7` `#f0a0a7` `#8ed3dc` `#a4abba` | `#18181b` `#a11616` `#a11616` `#52525b` |
| add / remove base | `#22c55e` `#ef4444` | `#16a34a` `#dc2626` |
| row / gutter / word alpha | 10% 16% 20% | 9% 15% 14% |

Code text is `--foreground` 88% over `--card`. Line numbers are `--foreground` 62% on context and 70% on changed rows (62% gives 3.46:1 on a light removed gutter). The added word alpha is 13% in `v9-dracula` (4.60:1, was 4.03) and 15% in `v10-monokai` (about 4.7:1, was 4.24). `--diff-add-word` and `--diff-del-word` are therefore separate. `v11-tokyo-night` overrides `--diff-add-gutter` to 13%: with 16% its line numbers reach 4.34:1, with 13% 4.55:1. The active separator uses `--primary`. The empty split cell has a diagonal pattern in `--border`.

## Execution order

1. **Model** (`prDiff.ts`, `diffModel.ts`): add chunk ranges, the no-newline mark, the no-chunk reasons, chunk mapping, per-section raw text. Risk: `prGuide` and `fileLineCounts` share the parser; run their tests.
2. **Layout and list** (`diffLayout.ts`, `diffMetrics.ts`, `DiffRows.tsx`, `DiffRow.tsx`) with today's colours. Risk: blank frames; mitigation: `flushSync` and overscan.
3. **Panel** (`DiffView.tsx`, `FilesChip.tsx` wrapper as flex column with `min-h-0` child): keys, collapse, header, states, refresh. Keep the key handler and gating code; only the scroll calls change. Update the filler guard and record the new hash and ruling in `adjustable-text-size/handoff/.red-tests`.
4. **PR viewer and Guide** (`PrViewer.tsx`, `PrGuide.tsx`): keep text with its PR key in state and derive the parse; the list takes the existing `scrollRef`; `hunkRefs` goes away. The list takes a separator slot (collapse button, note icon) and a note slot. Block props stay stable so typing does not re-render rows. A PR file switch keeps the collapsed set and scrolls to the active chunk of the new file. Risk: the locked guide tests; run them after this step.
5. **Copy** (listener, side lock, `Copy diff`).
6. **Look**: CSS variables, separator, header, word marks, highlighting. New CSS that uses the scale goes under `[data-text-scope="panel"]`. Use no new `text-[..]` size.

## Builder coordination

One Builder at a time, in task order.

| Group | Shared files | Trap |
|---|---|---|
| 1-3 model and list | `prDiff.ts`, `diffLayout.ts`, `DiffRows.tsx` | the list must not know about annotations beyond the two slots |
| 4-6 panel | `DiffView.tsx` | the locked text size test; `event.code` only |
| 7-8 PR viewer | `PrViewer.tsx`, `DiffRows.tsx` | keep the region label, the `Previous chunk (K)` button with the counter before it, and ASCII `+N`/`-N` |
| 9-12 look | `globals.css`, `DiffRow.tsx` | spans change the DOM, never `textContent` |

Every prompt carries: WHY-only comments, English UI copy, no new dependency, no positioning per row, never edit a locked test without the recorded ruling.
