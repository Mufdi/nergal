## 1. Pure helpers

- [x] 1.1 Test (Red): in `src/lib/collapsedSidebar.test.ts`, cover scenarios "Two workspaces get one separator", "One workspace gets no separator", "A workspace with only completed sessions is skipped", "Three workspaces get two separators and none at the edges", plus an invariant test over several inputs (never two adjacent separators, never a separator first or last). Cover "ArrowDown with no cursor starts at the first icon", "ArrowUp with no cursor starts at the last icon", "Entering the zone marks the first icon and ArrowDown moves on" (`currentIndex` returns 0, `moveCursor` gives 1), "The cursor crosses a separator without stopping on it" (the icon list excludes separators), "The cursor stops at the last icon". Cover the three `resolveSessionOpen` outcomes, which back "Enter on an idle session resumes it", "A plain click on an idle icon resumes it", "A fresh session does not resume" and "Enter on a live session focuses the terminal". Add the "Ctrl+Enter with no highlighted icon keeps fullscreen" case to `src/lib/sessionOpenIntent.test.ts` (`sidebarSessionSelected` false gives `"fullscreen"`). Written by a separate test-writer.
- [x] 1.2 Create `src/lib/collapsedSidebar.ts` with `buildCollapsedLayout`, `currentIndex`, `moveCursor` and `resolveSessionOpen`.

## 2. Controller and hidden copy

- [x] 2.1 Extract `useOpenSession` from `handleSessionClick` using `resolveSessionOpen`.
- [x] 2.2 Create `useSidebarController` holding hydration, the signal consumers (resume, new session, add workspace), the focused-workspace clear, the pins load, the jump effect, the picker state and `spawnSession`. Also move `newSessionName`, `handleCreateSession`, `handleAddWorkspace` and the `setExpandedIds` wrapper (`Sidebar.tsx:402-407`); the row input writes `newSessionName` and `handleCreateSession` reads it, so they move together and go down as props. Keep `addingSessionFor` and `newSessionName` across toggles on purpose. Render `ProjectPickerModal` and `AgentPickerModal` from `Sidebar`. Make `WorkspacesView` presentational.
- [x] 2.3 Add the collapsed branch to the jump effect: one query `[data-focus-zone='sidebar'] [data-icon-workspace-id="<id>"]`, first match, or nothing. Keep `Sidebar` fetching workspaces as today.
- [x] 2.4 Delete the hidden `WorkspacesView` wrapper from `Sidebar`.

## 3. Collapsed list, cursor and open path

- [x] 3.1 Screenshot check: collapsed sidebar with 2 workspaces and the cursor on an icon vs the spec (separator line and width, background on the cursor icon, label to the right, highlight visible on the active icon). (user walk 2026-12-02, rows E1, E2)
- [x] 3.2 Render the collapsed list from `buildCollapsedLayout`. Separators are `role="separator"`, `w-full`, 8px tall, in a `Tooltip` under the existing `delay={0}` provider. Icons render as `render={<div role="button" tabIndex={-1} .../>}` with `data-nav-item`, `data-collapsed-icon`, `data-session-id`, `data-icon-workspace-id` and `data-cursor-label`.
- [x] 3.3 Route the icon `onClick` through `useOpenSession` with `openPlacement(e)`.
- [x] 3.4 In `handleSidebarKeyDown`, derive the index with `currentIndex` and move with `moveCursor`. Delete `sidebarSelectedIdxAtom`, which nothing reads after this. Make `Alt+↑/↓` in the sidebar zone move the same DOM cursor through `nextSidebarCursor` without moving DOM focus.
- [x] 3.5 Add the cursor-background and cursor-label rules to `src/styles/globals.css` (no ring), exclude `[data-collapsed-icon]` from the global tint, both scoped with `[data-focus-zone='sidebar']:focus-within`. The label is `position: absolute` with an explicit `z-index`, and the icon is `position: relative`.

- [x] 3.6 Test (Red then Green): `src/lib/sidebarCursor.test.ts` for the `Alt+↑/↓` target index.
- [x] 3.7 `revealNewSessionInput` in the controller: a new-session press and the picker's pick expand a collapsed sidebar, set `addingSessionFor` and set the focus zone to the sidebar.

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change expected; run to confirm). (passed on the batch branch, 2026-12-02)
- [x] 4.2 `rustfmt --edition 2024 --config skip_children=true` on any touched Rust file (none expected). (passed on the batch branch, 2026-12-02)
- [x] 4.3 `npx tsc --noEmit` and `pnpm test`.
- [x] 4.4 Walk "separators": with 2 workspaces and the sidebar collapsed, a thin line sits between the groups and none above the first. Hovering it shows the second workspace name at once. (user walk 2026-12-02, row E1)
- [x] 4.5 Walk "cursor": focus the collapsed sidebar and press ArrowDown and ArrowUp. The highlight and the label move over icons only and skip the separator. The label is not hidden under the terminal. (user walk 2026-12-02, row E2)
- [x] 4.6 Walk "open": press Enter on a non-live session (it resumes) and Ctrl+Enter on another icon (it opens beside, no fullscreen) (user walk 2026-12-02, row E2). A live session only opens and a non-live one resumes (test: `src/lib/collapsedSidebar.test.ts`, `resolveSessionOpen`)
- [x] 4.8 Walk "jump and flows": the new-session shortcut while collapsed expands the sidebar and focuses the name input (user walk 2026-12-02, row E3). Alt+↓ moves the cursor from the marked icon (test: `src/lib/sidebarCursor.test.ts`, "moves down from the marked item")
