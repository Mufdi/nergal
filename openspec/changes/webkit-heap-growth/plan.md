# Plan

- `src/components/ui/row-tooltip.tsx`: one Base UI tooltip whose positioner takes the hovered `[data-tip]` element as its anchor. It listens to `pointerover`, `pointerleave` and `pointerdown` on the panel root.
- `LinearPanel.tsx`, `VaultIssueRow.tsx`, `StatePicker.tsx`: the rows carry `data-tip` and no tooltip of their own.

Measured in the sandbox with 231 real issues, the panel opened four times and left open:

| | Before | After |
|---|---|---|
| Anonymous memory, peak | 941 MB | 300 MB |
| Memory maps, peak | 7,964 | 4,277 |

A tooltip costs 63 KB of heap in a test render of 2,000. A plain element with `data-tip` costs 12 KB.
