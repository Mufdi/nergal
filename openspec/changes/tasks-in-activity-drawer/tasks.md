## 1. Loading and count

- [x] 1.1 Test (Red): "Tasks load with the drawer closed", "One active task", "Only completed tasks"
- [x] 1.2 Move the load to a hook that the status bar runs, and show the count

## 2. Place

- [x] 2.1 Test (Red): "Tasks sit at the left of the timeline", "No tasks, no mini panel", "The sidebar has no tasks"
- [x] 2.2 Mount the mini panel in the drawer and remove it from the sidebar

## 3. Keys: moving

- [x] 3.1 Test (Red): "Left goes to the tasks and right comes back", "Left closes an open group first", "Arrows stay inside the tasks"
- [x] 3.2 Two lists in the key handler

## 4. Keys: acting

- [x] 4.1 Test (Red): "D deletes the selected task", "The last task goes", "C clears by list"
- [x] 4.2 Test (Red): "Tasks without events"
- [x] 4.3 Add `D`, `C` by list, the cursor after a delete and the cursor on open

## 5. Verification

- [x] 5.1 `npx tsc --noEmit` and `npx vitest run`
- [x] 5.2 Update `docs/patterns.md`, `docs/shortcuts.md` and `docs/design.md`
- [x] 5.3 Walk in the sandbox: the drawer with tasks and events, a long task name, a narrow window, the count with the drawer closed

## 6. The deb15 review

- [x] 6.1 Test (Red): "The accent moves to the drawer", "The shortcut finds an open drawer", "Ctrl+W closes the drawer"
- [x] 6.2 Make the drawer a focus zone, with the accent border and the open, focus, close cycle of its shortcut
- [x] 6.3 Test (Red): "The hints follow the cursor", "A click chooses the list", "The tasks after a cleared timeline"
- [x] 6.4 Add the hint bar, the cursor by mouse and `ArrowLeft` after a cleared timeline
