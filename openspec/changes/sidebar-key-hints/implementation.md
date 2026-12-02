# Implementation: sidebar-key-hints

Tier S, quick-fix ceremony, risk low. Two issues, one change: FRI-649 and FRI-650.

## Verified codebase facts (do not re-assume)

- `src/components/ui/hint-bar.tsx:4-27`: `HintBar` is a `shrink-0` bar with `border-t`, `px-3 py-1.5`, `text-[10px]`. `Hint keys={string|string[]}` renders one `<Kbd size="md">` per key plus a label.
- `src/components/ui/kbd.tsx`: `Kbd` takes a `keys` string split on `+` and formats it OS-aware. It does not understand `leader ...` strings. Pass the leader combo and the continuation as separate `Kbd` elements, as `src/components/command/WhichKeyPopover.tsx:102` does.
- `src/lib/keymap.ts:47-58`: `isChord` and `chordContinuation` parse `leader <combo>`.
- `src/stores/shortcuts.ts:813`: `clear-completed-tasks` has keys `leader t`. `resolvedShortcutsAtom` (:894) applies user overrides. The `leader` entry defaults to `ctrl+space` (see `src/components/layout/StatusBar.tsx:243`).
- `src/components/layout/Sidebar.tsx:74-75`: `isActive` is `focusZone === "sidebar"`.
- `src/components/layout/Sidebar.tsx:91-125`: window listener handles hardcoded `d` and `r` (rename, delete).
- `src/components/layout/Sidebar.tsx:137-192`: `handleSidebarKeyDown` handles `ArrowUp`, `ArrowDown`, `Enter` and `Ctrl+Enter` (by `e.code`). These keys are hardcoded and not in the registry.
- Expanded layout in `Sidebar.tsx` (after the handler): a flex column holds the workspaces card (logo header, then `flex-1 overflow-y-auto` with `WorkspacesView`), then `<TasksIsland />`. The card is `min-h-0 overflow-hidden`.
- `src/components/tasks/TasksIsland.tsx:61`: `hasCompleted`. Line 83-93: the clear-completed icon button, rendered only when `hasCompleted`. The header is a `<button>`, so chips inside it must stay non-interactive.
- vitest runs without jsdom (`package.json` script `test` is `vitest run`); helpers must be pure.

## Invariant

The pointer never changes `armed` directly. Only a keyboard-originated event arms the strip: a key press inside the zone, or a zone entry that a keyboard shortcut signaled. Programmatic entries (the launch focus in `Workspace.tsx:237-249`) and pointer entries never arm it. A zone change caused by a click disarms it, because it is a zone leave. Armed starts false at launch.

Keyboard entry points (the `Alt+←`/`Alt+→` walk, the focus-sidebar shortcut, the keyboard jump to a workspace) set a one-shot atom before they switch the zone, only when the previous zone is not the sidebar. The pure helper `classifySidebarEntry({prevZone, nextZone, keyboardSignal})` turns a zone change into `keyboard-entry`, `zone-left` or `none`. `nextHintsArmed(prev, event)` applies the event. The atom is cleared after each zone change and on every mousedown in the sidebar, so a stale signal never arms a later pointer entry. `r` and `d` go through a global capture listener (`Sidebar.tsx:91-125`) that stops propagation, so they do not arm the strip.

## Decision: strip placement and height

The strip mounts only while armed in the sidebar zone. A mousedown that keeps the zone changes nothing, so the list does not shift under the pointer. A row click that opens a session leaves the zone and disarms the strip after the click completes.

- Alternative A, always reserve the height: no layout shift, but a permanent empty band wastes space.
- Alternative B, overlay on the list: hides the last row.
- Chosen: conditional mount, single `HintBar`. The strip shrinks the list by about two to three lines in full mode (2-3 lines at 200-260 px) on keyboard entry, and the selected row scrolls into view on mount. Width rule: at 200 px or more the strip shows labels; at 120 to 199 px it shows keys only; below 120 px it hides. The minimum sidebar is `minSize="6%"` (`Workspace.tsx:369`), so the hidden mode is reachable.

## Decision: Tasks hint placement

The chips sit before the clear-completed icon and only while `hasCompleted`. The shortcut clears completed tasks, so the hint pairs with that button and the header stays compact without it. `Kbd size="sm"` follows `docs/design.md` §3.4.

## Files to touch

- New `src/lib/sidebarHints.ts`: `sidebarRowHints(): {keys: string[]; label: string}[]`, `classifySidebarEntry`, `nextHintsArmed(prev, event)`, `sidebarHintMode(collapsed, focusZone, armed, widthPx): "full" | "keys" | "hidden"`, `chordHintKeys(registry, id): string[]`.
- New `src/lib/sidebarHints.test.ts`.
- `src/components/layout/Sidebar.tsx`: render the strip and apply the classification on zone changes.
- The keyboard entry points (walk focus handler, focus-sidebar shortcut, keyboard jump) and `src/stores/shortcuts.ts` for the one-shot atom: locate them with a search for `focusZoneAtom` sets before editing.
- `src/components/tasks/TasksIsland.tsx`: render the chips. The island is an `@container` and the chips show only from `@[240px]`, because the header buttons have no `min-w-0` and would clip.
- `docs/design.md` §3.4: document the keyboard-gated sidebar variant of `HintBar` (the existing text covers only data-driven git views).
- Chip text: `Kbd` renders `enter` as `↵`, so walks expect `↵` and `Ctrl+↵`.

## Execution order

1. Test file (Red), then helpers (Green).
2. `Sidebar.tsx` strip.
3. `TasksIsland.tsx` chips.
4. Verification group in `tasks.md`.

## Risks

- Strip wraps at narrow widths. Mitigation: the width rule above (full, keys only, hidden) removes the unsatisfiable case.
- The `ResizeObserver` breaks if it observes the node of a collapsed card. Mitigation: callback ref.
- A mounted strip covers the selected row. Mitigation: `scrollIntoView({block: "nearest"})` on mount.
- Hint drifts from the real keys. Mitigation: a vitest case pins the list. This test is cosmetic: it pins the helper to its own constant and cannot detect a change in `handleSidebarKeyDown`. The list leaves out `←`/`→` (expand and collapse) because the issue names four actions.
- Chips inside the header `<button>` change its accessible name (`Kbd` sets `aria-label`). Mitigation: wrap them in an `aria-hidden` element.
- Builder rules: WHY-only comments, English UI copy, no new shortcut, no real machine paths in repo files.
