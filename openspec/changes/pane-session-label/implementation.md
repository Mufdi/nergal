## Verified codebase facts (do not re-assume)

- `paneFrameClass` returns `base` only for single-pane fullscreen, else `rounded-lg border-2 ${border} p-2 nergal-panel-focus ${base}` with `base = "overflow-hidden bg-terminal-surface"`: `src/components/terminal/paneFrameClass.ts:9-15`. `showAccent` is computed at :11-12.
- `paneFrameClass` has one non-test caller, `TerminalPane.tsx`, which applies it to the root div together with `h-full w-full`, `data-pane-id` and `onMouseDown` (focus pane, set zone, `focusActive`): `src/components/terminal/TerminalPane.tsx:128-143`.
- The terminal host is `<div ref={hostRef} className="relative h-full w-full">`, and the `ResizeObserver` on it fits the pane: `TerminalPane.tsx:102-110,144`.
- `session` is resolved from `workspacesAtom` at `TerminalPane.tsx:44-48`. A rename already updates `workspacesAtom` (Sidebar rename flow), so `session?.name` is live.
- `pane.sessionId === null` marks an empty pane: `TerminalPane.tsx:173-178`.
- `SessionIndicator` takes `{ sessionId, sessionStatus, size }` and `size="xs"` is `size-1.5`: `src/components/session/SessionIndicator.tsx:13-31`. TopBar usage: `src/components/layout/TopBar.tsx:580`.
- The TopBar tab name uses `<span className="min-w-10 truncate">`: `TopBar.tsx:584`.
- `Tooltip`, `TooltipTrigger`, `TooltipContent` live in `src/components/ui/tooltip.tsx`. The provider delay is 0 app-wide (docs/design.md section 3.7), and buttons use the render-prop form.
- The single-pane class string is pinned in `src/components/terminal/paneFrameClass.test.ts:16-30` and in the spec scenario "Single pane frame" (`openspec/specs/session-panes/spec.md`, requirement "One pane looks and behaves as today").
- vitest runs without jsdom, so tests cover pure helpers only.

## Files to touch

- `src/lib/paneLabel.ts` (new): pure `paneLabel`.
- `src/lib/paneLabel.test.ts` (new): helper tests.
- `src/components/terminal/paneFrameClass.ts`: top padding, exported `paneShowsAccent` and `paneFrameDrawn`.
- `src/components/terminal/paneFrameClass.test.ts`: update the pinned single-pane token set, add padding tokens, add tests for the two new exports.
- `src/components/terminal/TerminalPane.tsx`: outer wrapper, label.
- `src/components/ui/tooltip.tsx`: optional `positionerClassName` prop on `TooltipContent`.
- `src/styles/globals.css`: one rule moving the label to `top: -1px` under glow on.
- In fullscreen the terminal container is `fixed inset-0 z-[60]` (`src/components/layout/Workspace.tsx:394-395`) and the tooltip positioner is `z-50` (`tooltip.tsx:40-46`).
- `docs/design.md`: short note in section 3.10 or 3.6 about the pane legend (dot, 16px top padding, wrapper because of `overflow-hidden`).

## Functions to reuse

- The existing `showAccent` expression (extract it, do not duplicate it).
- `SessionIndicator`, `Tooltip` family, `cn`.

## Execution order

1. Write the Red tests (paneLabel, paneFrameClass update).
2. Add `paneLabel.ts`, then the `paneFrameClass.ts` changes.
3. Wire `TerminalPane.tsx`: root becomes `relative h-full w-full` wrapper that keeps `data-pane-id` and `onMouseDown`. The old frame div becomes the child with `paneFrameClass` and `h-full w-full`. The label is a sibling before it: `absolute top-0 left-3 z-10 flex h-4 max-w-[calc(100%-1.5rem)] items-center gap-1.5 bg-terminal-surface px-1.5 text-[11px] leading-4 transition-colors duration-200`, text color `text-primary` or `text-muted-foreground` by `tone`. Name span: the same render-prop span as `TopBar.tsx:589-591`, with `{name}` as children: `<TooltipTrigger render={<span className="min-w-0 truncate" />}>{name}</TooltipTrigger>`. Add `data-pane-label` to the label and an unlayered rule in `globals.css`, next to the panel-glow rules at `globals.css:785`: `:root[data-panel-glow="on"] [data-pane-label] { top: -1px; }`. Add an optional `positionerClassName` prop to `TooltipContent` in `src/components/ui/tooltip.tsx` (positioner classes become `cn("isolate z-50", positionerClassName)`) and pass `z-[70]` from the label. Never use the children form of `TooltipTrigger`: it renders a `<button>` that steals focus from the terminal. Mark the label `select-none`.
4. Update `docs/design.md`.
5. Run the verification commands.

## Risks and mitigation

- Wrapper changes the DOM that `measurePaneCapacity` and `TerminalManager` read. Mitigation: they read `[data-pane-row]` and the Panel, not `data-pane-id`. Confirm with a grep for `data-pane-id` before moving it.
- Label z-order against the frame border and the canvas. Mitigation: `z-10` on the label, and a walk check on a focused and an unfocused pane.
- Tooltip trigger must not break the wrapper click handling. Mitigation: the trigger is a render-prop `span` (never a `<button>`), and `onMouseDown` bubbles to the wrapper. Walk step 4.10 checks it.
- Glow on: the 1px outer ring is covered by the label (`top: -1px` only under `data-panel-glow="on"`); the soft glow stays visible. Walk step 4.11 checks it.
- A fresh worktree has no `node_modules`: run `pnpm --dir <worktree> install` before `tsc` and `pnpm test`.
- The WebKitGTK tooltip may not open on a non-focusable span. Mitigation: walk check; fall back to `title` only if the tooltip fails, and say so in the walk notes.
