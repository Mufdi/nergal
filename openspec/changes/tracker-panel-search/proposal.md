Linear: FRI-838

## Why

The Linear and ClickUp panels have no text search. The user has to walk the groups to find one issue or task.

## Scope

- Both panels get a search field above the list.
- The field is a step of the arrow keys, between the filters and the list.
- `Ctrl+F` focuses the field while the panel has the focus.
- The search covers the identifier and the title.

## Non-goals

- No search in descriptions or comments, and no request to Linear or ClickUp.
- The text is not stored. It goes away when the panel closes.
- No new entry in the shortcut registry: the key belongs to the panel, as in Settings.

## Decisions

- The user asked for the field in both panels by name (2026-12-29). ClickUp stays frozen for other work.
- The search runs inside the current filters. A filter that hides an issue still hides it.
- While there is text, folded groups open and matching sub-issues show on their own. A hidden match would read as "not found".
- Vault issues are included while they are visible.
- `Escape` clears the text first. With no text it goes back to the list.

## Capabilities

Modified: `linear-task-panel`, `clickup-task-panel` (one added requirement each).

Ceremony: standard.

## Risk

risk_tier: low — it filters lists that are already in memory. It stores nothing, sends nothing and changes no issue.
