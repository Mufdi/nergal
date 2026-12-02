---
status: archived
implemented: 2026-03-25
archived: 2026-04-04
files:
  - src/stores/layout.ts
  - src/components/layout/Workspace.tsx
---

## Purpose

Define preset-driven panel layout modes with animated transitions, minimum size guarantees, and session-scoped persistence.

## Implementation Notes

All requirements implemented. Presets: terminal-focus (12/88/0), doc-review (12/44/44), tool-workspace (12/44/44). Animated via requestAnimationFrame. Terminal min 25% enforced. Session-scoped via sessionLayoutMapAtom. Sidebar auto-collapse framework exists (sidebarAutoCollapse flag) but currently set to false. Collapsed sidebar width: 32px (updated from 20px for polymorphic session indicators).

## Requirements

### Requirement: Layout presets define panel proportions
The system SHALL support three layout presets: `terminal-focus` (sidebar 15%, center 85%, right collapsed to 40px), `doc-review` (sidebar 15%, center 50%, right 35%), and `tool-workspace` (sidebar auto-collapsed to 40px, center 30%, right 55%).

#### Scenario: Terminal-focus when no panel is open
- **WHEN** no right panel is open (all panels closed)
- **THEN** center column SHALL occupy 85% of available width and right panel SHALL collapse to 40px

#### Scenario: Doc-review when opening a document viewer
- **WHEN** user opens a document panel (plan, spec, transcript, or file)
- **THEN** center column SHALL resize to 50% and right panel SHALL expand to 35%

#### Scenario: Tool-workspace when opening a tool panel
- **WHEN** user opens a tool panel (git or diff)
- **THEN** center column SHALL resize to 30%, right panel SHALL expand to 55%, and left sidebar SHALL auto-collapse to 40px icon strip

### Requirement: Animated transitions between presets
The system SHALL animate panel size transitions with a 200-300ms ease curve when switching between layout presets.

#### Scenario: Smooth resize on panel open
- **WHEN** layout preset changes (e.g., terminal-focus → tool-workspace)
- **THEN** panel sizes SHALL transition smoothly over 200-300ms, not snap instantly

#### Scenario: No animation during manual drag
- **WHEN** user is actively dragging a resize handle
- **THEN** the system SHALL disable transition animations until the drag ends

### Requirement: Terminal minimum size guarantee
The system SHALL enforce a minimum size of 25% for the terminal center panel. The terminal SHALL never be fully collapsed or hidden in normal layout mode.

#### Scenario: Terminal visible in tool-workspace mode
- **WHEN** layout is in `tool-workspace` preset (center at 30%)
- **THEN** the terminal panel SHALL be visible with at least 25% of total width

#### Scenario: Manual resize respects minimum
- **WHEN** user drags the resize handle to shrink the center panel below 25%
- **THEN** the center panel SHALL stop at 25% minimum and not shrink further

### Requirement: Deterministic splits via shortcuts
The system SHALL provide keyboard shortcuts to switch between layout presets directly. Splits SHALL be preset-driven and predictable, not free-form drag-dependent.

#### Scenario: Shortcut cycles presets
- **WHEN** user presses the layout cycle shortcut
- **THEN** the system SHALL cycle through presets in order: terminal-focus → doc-review → tool-workspace → terminal-focus

#### Scenario: Preset shortcut overrides manual adjustments
- **WHEN** user has manually adjusted panel sizes and presses a preset shortcut
- **THEN** the layout SHALL snap to the target preset proportions

### Requirement: Manual override within presets
The system SHALL allow users to manually drag resize handles to adjust proportions after a preset is applied. The manual adjustment SHALL persist until a new preset is triggered by opening a different-category panel or using a preset shortcut.

#### Scenario: User adjusts after preset
- **WHEN** a preset has been applied and user drags a resize handle
- **THEN** the panel sizes SHALL follow the drag position (respecting min/max bounds)

#### Scenario: New panel category resets to preset
- **WHEN** user has manually adjusted sizes and opens a different-category panel
- **THEN** the layout SHALL snap to the new panel's category preset

### Requirement: Layout preset persisted per session
The system SHALL store the current layout preset for each session. With 1 pane, when switching between sessions, the layout SHALL restore to the target session's last preset. With 2 or more panes, a pane focus is a session switch that SHALL NOT apply the target session's preset: the center width and the right panel's open or closed state stay as they are, while a preset change inside the same session still applies.

#### Scenario: Session switch restores layout
- **WHEN** one pane is open and the user switches from session A (in tool-workspace) to session B (in doc-review)
- **THEN** the layout SHALL transition to doc-review proportions

#### Scenario: New session defaults to terminal-focus
- **WHEN** a new session is created with no panels open
- **THEN** the layout SHALL default to terminal-focus preset

#### Scenario: A pane focus does not restore the preset
- **GIVEN** the layout holds `[s1, s2]`, `s1` uses tool-workspace and `s2` last used doc-review
- **WHEN** the user focuses pane 2
- **THEN** the center width and the right panel's open or closed state SHALL NOT change

### Requirement: Left sidebar auto-collapse in tool-workspace
The system SHALL auto-collapse the left sidebar to a 40px icon strip when entering `tool-workspace` preset. The sidebar SHALL restore to its previous size when leaving tool-workspace or when manually expanded via Ctrl+B.

#### Scenario: Sidebar collapses for tool panels
- **WHEN** layout enters `tool-workspace` preset
- **THEN** left sidebar SHALL collapse to 40px icon strip

#### Scenario: Sidebar restores on preset change
- **WHEN** layout transitions from `tool-workspace` to `doc-review` or `terminal-focus`
- **THEN** left sidebar SHALL restore to its previous expanded size (15%)

#### Scenario: Manual expand overrides auto-collapse
- **WHEN** sidebar is auto-collapsed in tool-workspace and user presses Ctrl+B
- **THEN** sidebar SHALL expand, and auto-collapse SHALL not re-trigger until next preset change

### Requirement: Layout mode indicator in status bar
The system SHALL display the current layout preset name in the status bar.

#### Scenario: Status bar shows current mode
- **WHEN** layout transitions to a new preset
- **THEN** the status bar SHALL display the preset name

### Requirement: Right panel default width
The right panel's default width SHALL be one third of the useful width, the window width minus the sidebar, so the panes keep two thirds. It SHALL apply when the right panel opens from collapsed, when a layout preset with a right panel applies, and when the sidebar collapses or expands while the right panel is open. For a sidebar of `S` percent of the group, the right panel SHALL be `(100 − S) / 3` percent and the center `2 × (100 − S) / 3` percent.

#### Scenario: Preset with a right panel
- **GIVEN** the sidebar is 15 percent of the group
- **WHEN** the doc-review or tool-workspace preset applies
- **THEN** the right panel is about 28.33 percent and the center about 56.67 percent

#### Scenario: Sidebar collapses with the right panel open
- **GIVEN** the right panel is open
- **WHEN** the sidebar collapses
- **THEN** the right panel becomes one third of the group and the center two thirds, not 50 and 50

#### Scenario: Right panel opens from collapsed
- **GIVEN** the right panel is collapsed and the sidebar is 15 percent
- **WHEN** the user opens the right panel
- **THEN** the right panel is about 28.33 percent of the group
