Linear: FRI-643

## Why

With two or three panes open, the user cannot tell which session a pane belongs to without reading the TopBar tabs. A label on the top edge of each pane removes that lookup.

## What Changes

- Each pane frame shows a legend-style label on its top border, centered: the session status dot and the session name.
- The label shows whenever the frame border is drawn, including with a single pane. A single pane in fullscreen draws no border, so it shows no label.
- The label is a filled tab hanging from the top border. On the pane that shows the accent border it has a primary background with primary-foreground text; on every other pane it has the opaque secondary background with foreground text; the status dot sits on a terminal-surface backdrop so it stays visible on the primary tab (walk 2026-12-02: colored text on the terminal surface read poorly).
- A long name truncates with an ellipsis. A delay-0 tooltip shows the full name.
- The name follows session renames live.
- A pane with no session shows no label.
- The frame gets a larger top padding (`pt-4`, 16px instead of 8px) so the label never overlaps the first terminal row.
- The frame class string of a single pane changes (`p-2` becomes `px-2 pb-2 pt-4`). This is a deliberate change to the pinned test and spec scenario.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-panes`: adds the requirement "Pane session label". Modifies "One pane looks and behaves as today" (the single pane now shows the label and has the new top padding).

## Impact

- `src/components/terminal/TerminalPane.tsx`: new outer wrapper, label element, tooltip.
- `src/components/terminal/paneFrameClass.ts`: new top padding, exported accent and frame-drawn helpers.
- `src/lib/paneLabel.ts` (new): pure label decision helper.
- `src/components/terminal/paneFrameClass.test.ts`: pinned class string updated (deliberate Red change).
- `docs/design.md`: one short note on the pane legend, next to the status dot rules.
- No backend, no IPC, no persistence change.
