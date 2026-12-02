## UI brief

Existing design system, no new visual language (docs/design.md tokens only).
- Product type: desktop app sidebar, 32px collapsed rail. Style: unchanged. Tokens: `--primary` ring, `--border` separator, `--popover`/`--popover-foreground` label.
- Primitives: `Tooltip` under the existing `delay={0}` provider for separators and icons; icons are `div role="button" tabIndex={-1}` via `render` (same as SessionRow), so the zone's Enter guard never skips them; separators are `role="separator"`, not nav items.
- Nav: list-nav mechanics per patterns.md section 5 (`data-nav-item` / `data-nav-selected`, no `focus()` on items, DOM focus stays on the `data-focus-zone='sidebar'` container).
- UX laws in play: feedback under 400 ms (ring and label are pure CSS off the attribute, no state), consistent styling with the expanded list, tolerant target (separator hover area 8px tall by full column width).
- Ring and label are scoped with `[data-focus-zone='sidebar']:focus-within` because `data-nav-selected` persists after focus leaves.
- Not checked in a rendered app: label paint order over the terminal panel and the ring on the active icon (task 3.1 and walks 4.4-4.8 stay open).

## Build results (builder)

Files: `src/lib/collapsedSidebar.ts` (implemented), `src/components/layout/useSidebarController.ts` (new: `useOpenSession`, `useSidebarController`), `src/components/layout/Sidebar.tsx`, `src/styles/globals.css`. Locked test `src/lib/collapsedSidebar.test.ts` untouched (hash 7d3dd730... matches `.red-tests`).

- `pnpm exec vitest run src/lib/collapsedSidebar.test.ts`: 25 passed.
- `rtk tsc --noEmit`: No errors found.
- `pnpm test`: Test Files 126 passed, Tests 1365 passed.
- Rust untouched: clippy, cargo test and rustfmt (tasks 4.1, 4.2) not run, left open.

Deviations: none from design. The `sessionOpenIntent.test.ts` Ctrl+Enter case already existed ("a workspace row" gives fullscreen). Hydration and the signal effects now live in the controller and run once per Sidebar mount.
Open: 3.1 screenshot, 4.1, 4.2, 4.4-4.8 (walk).

## Orchestrator gates (2026-12-02)

work-gates.sh 1836a7be: 6a/6c/6d PASS, Red lock PASS (1 file). 6b flagged one eslint-disable in useSidebarController.ts: moved verbatim from Sidebar.tsx:491 on main (pre-existing), not a new suppression.

## Review fixes

- Alt+Up/Down in the sidebar zone now moves the `data-nav-selected` cursor (new pure `src/lib/sidebarCursor.ts`, test `src/lib/sidebarCursor.test.ts`, 6 cases); other zones unchanged.
- Collapsed cursor is a background (22% foreground mix), excluded from the global tint and scoped to `[data-focus-zone='sidebar']:focus-within`; label hidden under the mouse. `docs/patterns.md` §5.2 lists the three collapsed-icon attributes.
- `revealNewSessionInput` (controller): new-session press and the picker's pick expand a collapsed sidebar (toggleSidebarAtom), mark the workspace expanded, set `addingSessionFor` and `focusZoneAtom = "sidebar"` at the press.
- `sidebarSelectedIdxAtom` deleted (no reader left). Stale comment, double blank lines, specs (keyboard-shortcuts MODIFIED block, session-open-side), design Decisions 2 and 8 and Risks, implementation "Files to touch" updated.
- `pnpm exec tsc --noEmit`: no errors. `pnpm test`: Test Files 127 passed, Tests 1371 passed. `openspec validate collapsed-sidebar-nav`: valid (2 pre-existing length warnings).
- Locked `src/lib/collapsedSidebar.test.ts` untouched. Open: 3.1, 4.1, 4.2, 4.4-4.8 (walk).
