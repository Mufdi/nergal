Linear: FRI-826, FRI-802

## Why

The diff panel freezes on large diffs, because it mounts every row. A diff of 5,000 lines takes 1.5 to 2.7 s to paint. A diff of 20,000 lines does not finish in 30 s. The diff is also hard to read.

## Scope

- One diff renderer for the diff panel (tab, git Files chip, full view) and for the Diff view of the PR viewer.
- Only the rows near the viewport are mounted.
- New look: syntax colours, soft row backgrounds, tinted gutter, change bar, word marks, one separator row per chunk.
- Copy gives code only. A new `Copy diff` button copies the diff of the file.
- A diff refresh keeps the scroll position and the active chunk.
- The Guide view of the PR viewer shows the same rows.
- Fix: a `\ No newline at end of file` marker no longer counts as a line.

## Non-goals

- No backend change, so no expansion of unchanged context.
- No `Viewed` button. A later change adds it.
- No change to the conflicts view.
- No new shortcut and no new dependency.
- The Guide view does not get virtual rows. It keeps its pages of 100 chunks.
- PR annotations keep their PR-wide chunk number across refreshes. A separate issue covers it.
- The PR file picker still lists only files with chunks.

## Decisions

1. No new dependency. Syntax colours use the parsers that are already installed. Other languages stay plain.
2. Only blocks of rows near the viewport are mounted, with computed heights for the rest. No positioning per row.
3. No backend change. Chunks are coloured as fragments with a prefix trick.
4. The diff panel and the PR Diff view share one parser and one row. The Guide view keeps its behaviour and shows the same rows.
5. Everything that works today keeps working: chunk keys, collapse, file keys, full view gating, annotations, PR keys, selection, horizontal scroll, split wrapping, panel text size.
6. A copied selection holds code only, and in split only the starting side. `Copy diff` copies the whole file diff. No shortcut.
7. A refresh keeps the scroll position and the active chunk when that chunk still exists.
8. The look follows the spike of 2026-12-28 (outside the repo). The `Viewed` button is not included.
9. Colours reach 4.5:1 on added and removed rows in every built-in theme.
10. UI copy is English.
11. `j`/`k` jumps are instant.
12. With 20,000 lines the mounted rows stay bounded, and `j`/`k` do not re-render the rows of other blocks. Millisecond targets are a manual check, not a unit test.

## Capabilities

- New: `diff-view`. No existing spec describes the diff rows.
- Unchanged, and must still hold: `zen-mode`, `git-panel-v2`, the text size requirements of `adjustable-text-size`, and `pr-review-guide`.

## Risk

risk_tier: medium — The change crosses the diff panel, the full view and the PR viewer, and can lose an annotation draft or a selection. It writes to the clipboard, but only when the user copies or presses `Copy diff`. The diff of a PR is untrusted text: it renders as text nodes only, and no content of it starts an action. The change adds no command, no permission, no lock and no stored data.
