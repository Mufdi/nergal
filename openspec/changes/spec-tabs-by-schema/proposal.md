Linear: FRI-766

## Why

The Specs panel orders its tabs for one schema only. A spec-lean change shows proposal, tasks, plan and specs, in that wrong order (continues FRI-692).

## Scope

- The order of the tabs follows the schema that the change declares.
- A spec-lean change shows proposal, specs, plan and tasks.
- A spec-driven-impl change keeps today's order: proposal, design, implementation, tasks, specs.
- A custom schema of the project sets its own order.
- Every Markdown file of the change keeps its tab. Archived changes follow the same rules.
- A change opens on its remembered tab. Without one, or when the change does not have it, it opens on its first tab.
- A panel opened from a single spec shows that spec. Its tab choices stay with that panel, also when the user reopens it.
- A change that the list does not have shows the "moved or archived" message.
- The panel starts clean on a session switch and ignores late reads.

## Non-goals

- Scenario coverage in the panel.
- Editing the schema.
- New views other than the tabs.
- A tab or placeholder for an artifact that does not exist yet.
- Reading schema definitions that live outside the change's OpenSpec directory.

## Decisions

- The panel shows its tabs according to the change's schema (user, FRI-766).
- Spec-lean and spec-driven-impl changes live side by side, archived changes included (user, FRI-766).

## Capabilities

- Modified: `spec-annotations`. It holds the artifact tab bar requirement. This change adds four requirements next to it.

## Risk

risk_tier: medium — The schema name comes from a file in the repository and selects a second file to read. The name is restricted to letters, digits, `-` and `_`. The definition only reorders tabs that already exist, so none of its text reaches the screen.
