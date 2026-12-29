Linear: FRI-836

## Why

The tasks of a session take room at the foot of the sidebar. They belong next to the activity they produce.

## Scope

- The tasks panel moves from the sidebar to the activity drawer, as a mini panel at the left of the timeline.
- The status bar shows how many tasks are active.
- The arrow keys reach the mini panel, and `D` deletes the selected task there.

## Non-goals

- No change in how tasks are read, stored or updated.
- No new entry in the shortcut registry. `Clear Completed Tasks` keeps its keys.

## Decisions

- The user asked for the place: left of the timeline, as a mini panel (2026-12-29).
- The user approved the plan on 2026-12-29: a session without tasks shows no mini panel, and the count goes in the activity section of the status bar.
- Default, not discussed: `C` in the mini panel clears the completed tasks, as `C` in the timeline clears the timeline.

## Capabilities

Modified: `activity-timeline` (added requirements).

Ceremony: standard.

## Risk

risk_tier: low — it moves a view and its keys. Task data and its commands stay the same.
