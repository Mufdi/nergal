Linear: FRI-645

## Why

The collapsed sidebar shows session icons in one flat column. With 2 or more workspaces, the user cannot tell where one workspace ends. The user also cannot move through the icons with the keyboard. Arrow keys and Enter today act on invisible rows of a hidden sidebar copy.

## What Changes

- Draw a thin separator between workspace groups in the collapsed sidebar. No separator comes before the first group.
- Show the workspace name in an immediate tooltip when the user hovers a separator.
- Let ArrowUp and ArrowDown move a cursor over the session icons, with the same cursor mechanics as the expanded sidebar.
- Give the cursor icon a visible background highlight and a name label, because the 16px icons carry no text.
- Open the highlighted icon with Enter (focused pane) or Ctrl+Enter (beside), with the same result as the expanded sidebar.
- Make a plain click and Enter on a collapsed icon use the expanded open path. A non-live session now resumes its own conversation and moves the keyboard to the terminal.
- Stop rendering the hidden `WorkspacesView` copy while collapsed. The signal effects, hydration and modals that lived in it move into a controller hook mounted by `Sidebar`.
- Make Ctrl+Shift+N (jump to project) work while collapsed by selecting the first icon of that workspace.

## Capabilities

### New Capabilities

None. The collapsed-sidebar behavior extends the session open rules, so it belongs to an existing spec.

### Modified Capabilities

- `keyboard-shortcuts`: the requirement "One-shot shortcut signals" says a press while collapsed acts when the sidebar expands. With a single always-mounted consumer, add-workspace and jump act at the press, and the new-session input survives the toggle. The delta rewrites that one sentence and adds one scenario.
- `session-open-side`: this spec already owns the open placement rules for collapsed-sidebar icons and the `Ctrl+Enter` sidebar rule. The change adds requirements for workspace separators, collapsed keyboard navigation, the cursor indicator, project jump while collapsed, and the shared open path. No existing requirement text changes.

## Impact

- `src/components/layout/Sidebar.tsx`: `CollapsedSidebar`, `handleSidebarKeyDown`, and the removal of the hidden `WorkspacesView` wrapper. `WorkspacesView` becomes presentational; a new controller hook owns its effects and modals.
- `src/stores/shortcuts.ts`: nothing structural; verified in implementation.md.
- `openspec/specs/keyboard-shortcuts/spec.md`: the one-shot signals requirement (delta).
- `src/styles/globals.css`: one rule for the collapsed cursor label.
- New pure helpers in `src/lib/` with vitest tests.
- No Rust, database or config changes. FRI-496 is not claimed (see design.md).
