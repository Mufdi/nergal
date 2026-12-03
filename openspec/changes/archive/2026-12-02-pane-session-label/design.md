## Context

A pane frame is `rounded-lg border-2 p-2 overflow-hidden` (`paneFrameClass.ts`). The terminal host sits inside it. The frame has no title today, so a pane does not say which session it shows. The user chose a legend-style label that cuts the top border, like a fieldset legend.

## Goals / Non-Goals

**Goals:**
- Show the status dot and session name on the top border of each drawn pane frame.
- Lose no terminal rows beyond a fixed, small top-padding increase.
- Keep the decision logic in a pure helper that vitest can test without jsdom.

**Non-Goals:**
- No label in a frame-less pane (single pane in fullscreen).
- No label text for panes without a session. The helper stays generic (text, tone, visible) so FRI-644 can add a "Shell" label later.
- No change to the TopBar tabs, the halo, or pane focus rules.

## Decisions

### D1. Label cuts the top border, shown by an outer wrapper

The frame is `overflow-hidden`, so a child label would be clipped. `TerminalPane` gets an outer `relative h-full w-full` wrapper. The wrapper holds the label (absolute, `top-0 left-1/2 -translate-x-1/2`) and the existing frame as a sibling. The wrapper keeps `data-pane-id` and the `onMouseDown` focus handler, so a click on the label also focuses the pane. The frame keeps `overflow-hidden`, so its clipping behavior does not change.

The label stays inside the pane bounds by default. Its box is 16px tall (`h-4`), starts at the wrapper top edge (`top-0`), and covers the 2px border and 14px below it. Only under `:root[data-panel-glow="on"]` does an unlayered CSS rule on a `data-pane-label` attribute, placed next to the panel-glow rules at `globals.css:785`, move it to `-top-px`, so it also covers the 1px outer ring. With glow off the label never leaves the pane. It is a filled tab with `rounded-b-sm`: `bg-primary text-primary-foreground` on the accent border, `bg-secondary text-foreground` otherwise. `--border` is translucent, so a tab filled with it would barely show and let the 2px border through; `--secondary` is opaque in every theme and lands close to the inactive border color over the terminal surface, so the tab stays tied to the border it hangs from. The status dot sits in a `rounded-full bg-terminal-surface p-px` backdrop so the attention (`bg-primary`) and error (red) dots stay visible on the primary tab. Centering keeps it clear of the 6px corner radius at any width (walk 2026-12-02 replaced the original top-left legend with colored text: it read poorly on the terminal surface).

**Glow on.** With `data-panel-glow="on"`, the focused frame also draws a 1px outer ring (`box-shadow: 0 0 0 1px var(--primary)`) and a soft glow outside the border (`globals.css:785-791`). The 1px ring sits outside the wrapper edge, so with glow on the label extends 1px above it and covers the ring behind the label. The soft glow outside stays visible around the label. This is accepted: the glow is a halo, not a line to cut.

Alternatives:
- Move `overflow-hidden` to an inner element and let the label overflow the frame. Rejected: it changes which element clips the terminal canvas, and the canvas bounds are measured from the frame.
- Position the label above the frame with a negative offset. Rejected: the pane Panel parent may clip it, and the label would leave the pane bounds.

### D2. Top padding grows from 8px to 16px

The label is 16px tall. The border takes 2px, so the first terminal row must start at 16px or lower. The frame changes from `p-2` to `px-2 pb-2 pt-4`. The terminal host loses 8px of height. Width does not change. The label never overlaps the first terminal row. A pane may lose one row when the 8px crosses a row boundary. No other change to rows or columns.

Alternative: keep `p-2` and let the label overlap the first row by 6px. Rejected: it hides terminal text.

### D3. Rejected alternatives for the label itself

- A thin header band inside the pane. Rejected: it costs about one full terminal row in every pane.
- A translucent floating chip at the top-right. Rejected: it covers terminal text, and the text under it changes at any time.

### D4. Pure helper `paneLabel`

`paneLabel({ text, frameDrawn, accent })` returns `{ visible, text, tone }`.
- `visible` is true only when `frameDrawn` is true and `text` is a non-empty string.
- `tone` is `"primary"` when `accent` is true, else `"muted"`.
- `text` is the input text, or an empty string when not visible.

`paneFrameClass.ts` exports two small helpers that its class builder and the label share: `paneFrameDrawn(multiPane, fullscreen)` and `paneShowsAccent({ focused, zoneFocused, pulseEnabled, pulsing })`. The accent rule is the existing `showAccent` expression, extracted unchanged. `paneFrameClass` and `TerminalPane` pass the same four fields, so the border and the label cannot diverge. The label color and the border color therefore never disagree. The component passes `session?.name ?? null` as text, so a pane with no session shows no label.

### D5. Name, dot, truncation, tooltip

- The name comes from `session.name` in `workspacesAtom`, which `TerminalPane` already reads. A rename updates the pane with no new wiring.
- The dot is `SessionIndicator size="xs"` (design.md section 3.10: wrap, never recreate).
- The text uses `min-w-0 truncate text-[11px] leading-4`, the label adds `transition-colors duration-200` to follow the 200ms border-color fade, and the label has `max-w-[calc(100%-1.5rem)]` so it stays inside the pane width.
- The full name shows in the delay-0 `Tooltip` (design.md section 3.7), using the same render-prop span as `TopBar.tsx:589-591`, with `{name}` as children: `<TooltipTrigger render={<span className="min-w-0 truncate" />}>{name}</TooltipTrigger>`. The children form is forbidden: base-ui then renders its own `<button>`, which takes focus after the wrapper `onMouseDown` and pulls it from the terminal input. The provider delay is already 0, so no local override is needed.

**Tooltip above fullscreen.** In fullscreen the terminal container is `fixed inset-0 z-[60]` (`Workspace.tsx:394-395`), and `TooltipContent` renders its positioner at `z-50` (`tooltip.tsx:40-46`), so the tooltip would hide behind it. `TooltipContent` gets a new optional `positionerClassName` prop. The positioner classes become `cn("isolate z-50", positionerClassName)`. The label tooltip passes `z-[70]`. Alternative: accept a hidden tooltip in fullscreen. Rejected: the requirement promises the full name in a tooltip.

## Risks / Trade-offs

- The `onMouseDown` handler moves to the wrapper. The frame is the only child except the label, so the click area is unchanged. Mitigation: walk check that clicking the label focuses the pane.
- The 8px extra top padding can cost one terminal row. Accepted by the user.
- The label tab covers the center of the top border. This is the intended look: the tab reads as part of the border (opaque `--secondary` for inactive panes).

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- Old 4.11, panel glow on: no ring or border line behind the focused pane label, on 1, 2 and 3 panes: visual edge case. The label look is covered by the approved rows R1 and D3.
- Old 4.12, the tooltip of a truncated label above the fullscreen container with two panes: edge case outside daily use. The tooltip itself is covered by row D2.
