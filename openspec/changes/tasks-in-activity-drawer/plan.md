# Plan: tasks-in-activity-drawer

## Decisions

- **Loading in a hook** run by a component that is always mounted (`StatusBar`, which shows the count). Alternative: keep it in the tasks component. It would then depend on opening the drawer.
- **Two lists in one focus zone.** Each list has its own container attribute, and the key handler works on the list that holds the cursor. Alternative: a new focus zone. The drawer would then need a second set of zone rules for one small list.
- **Width 16rem, at most 40% of the drawer.** The header chips of the clear shortcut need 240 px.

## Verified codebase facts

- The tasks view, its database load and its empty return: `src/components/tasks/TasksIsland.tsx`. Its only mount: `src/components/layout/Sidebar.tsx:350`. A comment at line 326 names it.
- The drawer handles its keys on `window`, only for targets inside `[data-focus-zone='activity']`, and collects every `[data-nav-item]` of the drawer: `src/components/activity/ActivityDrawer.tsx`. It seeds the cursor 50 ms after it opens. `c` clears the timeline and `ArrowLeft` acts only on groups.
- The activity section of the status bar: `src/components/layout/StatusBar.tsx:254-282`. With no event it reads "No activity".
- `clear-completed-tasks` is a registry entry with the keys `leader t`: `src/stores/shortcuts.ts:992`.
- The task atoms already write deletes to the database: `src/stores/tasks.ts:18-50`.

## Execution order

1. The loading hook and the count. Risk: a load that answers after live updates overwrites them. Load only when the session has no entry, and keep an entry that arrived meanwhile.
2. The mini panel in the drawer; remove it from the sidebar. Rename the component to match its place. Remove its collapse toggle: the drawer already closes.
3. The keys. Risk: the queries of the event list see task rows. Scope each query to its list.
4. `docs/patterns.md`, `docs/shortcuts.md` and `docs/design.md` where they name the old place.
