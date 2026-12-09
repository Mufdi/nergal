Linear: FRI-673

## Why

In the Linear and ClickUp panels the keyboard cursor shows the row's action icons, like the mouse hover does. With the keyboard those icons only add noise: every action already has a key. The keys themselves are not visible anywhere in these panels, while the sidebar already shows its keys in a fixed footer.

## What Changes

- The keyboard cursor (`data-nav-selected`) no longer shows the row action icons in the Linear and ClickUp panels. Mouse hover still shows them.
- In ClickUp, the list name stays visible on the keyboard cursor (it only yielded its place to the icons).
- Both panels get a fixed footer with the keyboard hints of the panel, built with the shared `HintBar`/`Hint` components the sidebar uses. The footer stays at the bottom and does not scroll with the list.
- ClickUp is frozen since 2026-10-04; the user approved this exception on 2026-12-09.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `linear-task-panel`: the row action scenario no longer shows the icons on the keyboard cursor; new footer requirement.
- `clickup-task-panel`: new requirements for row actions on hover only and for the footer.

## Impact

- `src/components/linear/LinearPanel.tsx`: row action class (`group-data-[nav-selected=true]:flex` removed) and the footer.
- `src/components/clickup/ClickUpPanel.tsx`: row action class, list-name class, footer.
- Possibly a small hints list module per panel (like `src/lib/sidebarHints.ts`) so the footer content is testable.
- No backend change.
