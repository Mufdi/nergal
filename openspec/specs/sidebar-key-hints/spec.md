# sidebar-key-hints Specification

## Purpose
TBD - created by archiving change sidebar-key-hints. Update Purpose after archive.

## Requirements

### Requirement: The sidebar lists the main row actions after keyboard use
Only a keyboard-originated event SHALL arm the strip. A keyboard-originated event is an arrow or `Enter` key press inside the sidebar zone, or a zone entry caused by a keyboard shortcut (`Alt+←`/`Alt+→` focus walk, a keyboard jump to a workspace). Programmatic entries, such as the launch focus, and pointer entries SHALL NOT arm it. The armed state SHALL start false and SHALL stay true until focus leaves the sidebar zone. The pointer SHALL NOT change the armed state directly; a zone change caused by a click disarms it. While armed, expanded and in the sidebar zone, the workspaces card SHALL show a hint strip below the session list. The strip SHALL list: `↑` `↓` navigate, `↵` open, `Ctrl+↵` open beside, `r` rename, `d` delete. The `r` and `d` presses do not arm it. The strip SHALL NOT render in the collapsed sidebar and SHALL NOT change key handling. On mount, the selected row inside the sidebar zone SHALL scroll into view with block `nearest`. Width rule: 200 px or more shows labels, 120 to 199 px shows keys only, below 120 px hides the strip.

#### Scenario: The hint list matches the main row actions
- **GIVEN** the hint helper `sidebarRowHints()`
- **WHEN** it is called
- **THEN** it returns 5 entries with `keys` `["arrowup","arrowdown"]`, `["enter"]`, `["ctrl+enter"]`, `["r"]`, `["d"]` and `label` `navigate`, `open`, `open beside`, `rename`, `delete`

#### Scenario: The launch entry does not arm
- **GIVEN** the zone was `"terminal"` and no keyboard shortcut signaled an entry
- **WHEN** the launch focus moves the zone to `"sidebar"`
- **THEN** `classifySidebarEntry({prevZone: "terminal", nextZone: "sidebar", keyboardSignal: false})` is `"none"`

#### Scenario: A mouse entry does not arm
- **GIVEN** the user presses the mouse on a row while the terminal has focus
- **WHEN** the zone moves to `"sidebar"`
- **THEN** `classifySidebarEntry({prevZone: "terminal", nextZone: "sidebar", keyboardSignal: false})` is `"none"`

#### Scenario: Alt+← after an in-zone click arms
- **GIVEN** the user entered by keyboard, clicked a workspace header (the zone stayed `"sidebar"`), then clicked the terminal
- **WHEN** the user presses `Alt+←` and the walk handler sets `keyboardSignal`
- **THEN** `classifySidebarEntry({prevZone: "terminal", nextZone: "sidebar", keyboardSignal: true})` is `"keyboard-entry"`

#### Scenario: A keyboard jump to a workspace arms
- **WHEN** the keyboard jump handler sets `keyboardSignal` and the zone moves from `"terminal"` to `"sidebar"`
- **THEN** `classifySidebarEntry({prevZone: "terminal", nextZone: "sidebar", keyboardSignal: true})` is `"keyboard-entry"`

#### Scenario: Leaving the zone is classified as a leave
- **WHEN** the zone moves from `"sidebar"` to `"terminal"`
- **THEN** `classifySidebarEntry({prevZone: "sidebar", nextZone: "terminal", keyboardSignal: false})` is `"zone-left"`

#### Scenario: A keyboard entry arms the strip
- **WHEN** the event `keyboard-entry` occurs
- **THEN** `nextHintsArmed(false, "keyboard-entry")` is true and `sidebarHintMode(false, "sidebar", true, 240)` is `"full"`

#### Scenario: An arrow key in the zone arms the strip
- **WHEN** the event `key-in-zone` occurs with the armed state false
- **THEN** `nextHintsArmed(false, "key-in-zone")` is true

#### Scenario: Leaving the zone disarms the strip
- **WHEN** the event `zone-left` occurs with the armed state true
- **THEN** `nextHintsArmed(true, "zone-left")` is false and `sidebarHintMode(false, "terminal", true, 240)` is `"hidden"`

#### Scenario: The strip stays hidden while not armed
- **WHEN** the strip is not armed and the zone is `"sidebar"`
- **THEN** `sidebarHintMode(false, "sidebar", false, 240)` is `"hidden"`

#### Scenario: The strip never shows in the collapsed rail
- **WHEN** the sidebar is collapsed, the zone is `"sidebar"` and the strip is armed
- **THEN** `sidebarHintMode(true, "sidebar", true, 240)` is `"hidden"`

#### Scenario: Width thresholds
- **GIVEN** the strip is armed in the sidebar zone
- **WHEN** the width is 200, 199, 120 and 119 px
- **THEN** `sidebarHintMode(false, "sidebar", true, width)` is `"full"`, `"keys"`, `"keys"` and `"hidden"`

### Requirement: The Tasks header shows the clear-completed shortcut
The Tasks panel header SHALL show the key of the `clear-completed-tasks` registry entry next to the clear-completed button, only while at least one task is completed. The key SHALL come from the resolved registry, so a rebind or override changes it. A chord key SHALL render as the leader combo followed by the continuation. An empty key SHALL render no hint. The change SHALL NOT add a shortcut.

#### Scenario: The default chord renders as leader plus t
- **GIVEN** the resolved registry holds `leader` as `ctrl+space` and `clear-completed-tasks` as `leader t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `["ctrl+space", "t"]`

#### Scenario: A rebound leader updates the hint
- **GIVEN** the resolved registry holds `leader` as `ctrl+alt+k` and `clear-completed-tasks` as `leader t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `["ctrl+alt+k", "t"]`

#### Scenario: A rebound continuation updates the hint
- **GIVEN** the resolved registry holds `clear-completed-tasks` overridden to `leader shift+t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** the last element is `shift+t`

#### Scenario: A non-chord binding renders as one chip
- **GIVEN** the resolved registry holds `clear-completed-tasks` overridden to `ctrl+shift+t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `["ctrl+shift+t"]`

#### Scenario: A missing or empty binding renders nothing
- **GIVEN** the registry has no `clear-completed-tasks` entry, or its keys are `""`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `[]`

#### Scenario: The Tasks chips hide in a narrow header
- **GIVEN** a completed task exists
- **WHEN** the Tasks island is narrower than 240 px
- **THEN** the shortcut chips do not render and the clear-completed and delete-all buttons stay fully visible
