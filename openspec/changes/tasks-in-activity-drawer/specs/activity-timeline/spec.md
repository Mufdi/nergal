## ADDED Requirements

### Requirement: Tasks mini panel in the drawer

The drawer SHALL show the tasks of the active session in a mini panel at the left of the timeline. A session without tasks SHALL show no mini panel, and the timeline takes the full width. The sidebar SHALL NOT show tasks. The mini panel SHALL keep the task state icon, the clear-completed button, the delete-all button with its confirmation, and the delete button of each task.

#### Scenario: Tasks sit at the left of the timeline

- **GIVEN** a session with the tasks "Write spec" (in progress) and "Run tests" (pending)
- **WHEN** the drawer opens
- **THEN** a region named "Tasks" lists both tasks and comes before the event list

#### Scenario: No tasks, no mini panel

- **GIVEN** a session without tasks
- **WHEN** the drawer opens
- **THEN** there is no region named "Tasks" and the event list is there

#### Scenario: The sidebar has no tasks

- **GIVEN** a session with the task "Write spec"
- **WHEN** the sidebar is open and the drawer is closed
- **THEN** "Write spec" is not on the screen

### Requirement: Task count in the status bar

The tasks of the active session SHALL load when the session becomes active, with the drawer open or closed. The activity section of the status bar SHALL show the number of tasks that are not completed, and nothing when that number is 0.

#### Scenario: Tasks load with the drawer closed

- **GIVEN** the drawer is closed and the database holds 2 pending tasks and 1 completed task for session S
- **WHEN** S becomes the active session
- **THEN** the activity section of the status bar reads "2 tasks"

#### Scenario: One active task

- **GIVEN** a session with 1 pending task
- **WHEN** the status bar shows
- **THEN** it reads "1 task"

#### Scenario: Only completed tasks

- **GIVEN** a session whose 3 tasks are completed
- **WHEN** the status bar shows
- **THEN** it shows no task count

### Requirement: Keyboard access to the tasks mini panel

The cursor of the drawer SHALL be in one of two lists: the events or the tasks. `ArrowLeft` in the events SHALL move it to the first task, except on an open group, which it closes. `ArrowRight` in the tasks SHALL move it back to the first event. `ArrowUp` and `ArrowDown` SHALL stay inside the tasks while the cursor is there. In the tasks, `D` SHALL delete the selected task and move the cursor to the next one, and `C` SHALL clear the completed tasks and leave the timeline as it is. When the last task goes, the cursor SHALL go back to the events. A drawer without events SHALL open with the cursor on the first task.

#### Scenario: Left goes to the tasks and right comes back

- **GIVEN** the drawer has 3 events and 2 tasks, and the cursor is on the second event
- **WHEN** the user presses `ArrowLeft`, then `ArrowRight`
- **THEN** the cursor goes to the first task, then to the first event

#### Scenario: Left closes an open group first

- **GIVEN** the cursor is on an open group of events
- **WHEN** the user presses `ArrowLeft` twice
- **THEN** the group closes, then the cursor goes to the first task

#### Scenario: Arrows stay inside the tasks

- **GIVEN** the cursor is on the last of 2 tasks
- **WHEN** the user presses `ArrowDown`
- **THEN** the cursor is on the first task

#### Scenario: D deletes the selected task

- **GIVEN** the tasks "A", "B" and "C" with the cursor on "B"
- **WHEN** the user presses `D`
- **THEN** "B" is deleted from the list and the database, and the cursor is on "C"

#### Scenario: The last task goes

- **GIVEN** the only task is selected and the drawer has events
- **WHEN** the user presses `D`
- **THEN** the mini panel goes away and the cursor is on the first event

#### Scenario: C clears by list

- **GIVEN** 1 completed task, 1 pending task and 3 events, with the cursor on a task
- **WHEN** the user presses `C`
- **THEN** only the pending task is left and the 3 events are still there

#### Scenario: Tasks without events

- **GIVEN** a session with 2 tasks and no events
- **WHEN** the drawer opens
- **THEN** the cursor is on the first task
