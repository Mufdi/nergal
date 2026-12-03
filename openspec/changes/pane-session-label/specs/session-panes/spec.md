## ADDED Requirements

### Requirement: Pane session label
Each pane that draws its frame border SHALL show a label on its top border, centered horizontally. The label SHALL hold the session status dot (`SessionIndicator` size `xs`) and the session name. A pane with no session, or with no border (single pane in fullscreen), SHALL show no label. The label SHALL be a filled tab hanging from the top border: on the accent border its background SHALL be the primary color and its text the primary foreground color; otherwise its background SHALL be the opaque secondary color and its text the foreground color. The status dot SHALL sit on a terminal-surface backdrop so it stays visible on the primary tab in every state. A long name SHALL truncate with an ellipsis and show in full in a tooltip.

#### Scenario: Label shows on every pane of a split
- **GIVEN** the layout holds `[s1, s2, s3]` with names `api`, `web`, `docs`
- **WHEN** the center area renders
- **THEN** pane 1 shows `api`, pane 2 shows `web`, pane 3 shows `docs`, each centered on its top border

#### Scenario: Label shows on a single pane
- **GIVEN** the layout holds `[s1]`, `s1` is named `api`, and fullscreen is off
- **WHEN** the center area renders
- **THEN** the pane shows the label `api`

#### Scenario: Focus moves the primary label
- **GIVEN** the layout holds `[s1, s2]`, pane 1 is focused, the terminal zone has focus, and the pulse setting is off
- **WHEN** the user moves the focus to pane 2
- **THEN** the label of pane 2 has the primary background with primary foreground text, and the label of pane 1 has the secondary background with foreground text

#### Scenario: Label is muted when another zone has focus
- **GIVEN** the layout holds `[s1, s2]` and the file panel has focus
- **WHEN** the center area renders
- **THEN** both labels have the secondary background with foreground text

#### Scenario: Rename updates the label
- **GIVEN** the layout holds `[s1]` and `s1` is named `api`
- **WHEN** the user renames `s1` to `api-v2`
- **THEN** the label shows `api-v2` without a reload

#### Scenario: Fullscreen single pane hides the label
- **GIVEN** the layout holds `[s1]` and the user presses `Ctrl+Enter`
- **WHEN** the single pane fills the window with no border
- **THEN** the pane shows no label

#### Scenario: Fullscreen with two panes keeps the label
- **GIVEN** the layout holds `[s1, s2]`, pane 2 is focused and fullscreen is on
- **WHEN** pane 2 fills the window with its frame kept
- **THEN** pane 2 shows its label

#### Scenario: Empty pane shows no label
- **GIVEN** the layout holds one pane with no session and fullscreen is off
- **WHEN** the center area renders
- **THEN** the pane shows no label

#### Scenario: Long name truncates
- **GIVEN** a pane narrower than its session name
- **WHEN** the center area renders
- **THEN** the label text ends with an ellipsis inside the pane width, and hovering it shows a tooltip with the full name

#### Scenario: Terminal rows are not hidden
- **GIVEN** a pane with a label
- **WHEN** the frame renders
- **THEN** the frame top padding is 16px and the first terminal row starts below the label box

## MODIFIED Requirements

### Requirement: One pane looks and behaves as today
With exactly 1 pane, the center area SHALL render one frame with the same border, radius and halo as before this change, no resize handle, and no TopBar pane marker. The frame top padding SHALL be 16px and the other sides 8px, so the pane session label fits on the top border. A single pane that draws its border SHALL show the pane session label. In fullscreen (`Ctrl+Enter`) the pane row SHALL fill the window. With 1 pane the fullscreen frame SHALL show no border and no label, as before. With 2 or more panes, fullscreen SHALL show only the focused pane, filling the window with its frame kept; the other panes SHALL stay mounted and keep their terminals alive (no PTY restart, no unmount), and SHALL come back when fullscreen ends. Moving the pane focus during fullscreen SHALL show the newly focused pane.

#### Scenario: Single pane frame
- **GIVEN** the layout holds `[s1]` and the terminal zone has focus
- **WHEN** the center area renders
- **THEN** it renders 1 frame with classes `rounded-lg border-2 border-primary bg-terminal-surface px-2 pb-2 pt-4 nergal-panel-focus` and no resize handle
- **AND** the pane shows its session label

#### Scenario: Fullscreen with two panes
- **GIVEN** the layout holds `[s1, s2]` and pane 2 is focused
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** pane 2 fills the window with `border-primary` and pane 1 is hidden but still mounted, with its terminal and PTY untouched

#### Scenario: Fullscreen follows the pane focus
- **GIVEN** the layout holds `[s1, s2, s3]`, pane 1 is focused and fullscreen is on
- **WHEN** the user moves the focus to pane 3
- **THEN** pane 3 is the only pane shown and panes 1 and 2 stay mounted and hidden

#### Scenario: Leaving fullscreen brings the panes back
- **GIVEN** the layout holds `[s1, s2]` and fullscreen shows only pane 2
- **WHEN** the user presses `Ctrl+Enter` again
- **THEN** both panes are shown side by side again with no terminal restarted

#### Scenario: Ctrl+Tab skips sessions in other panes
- **GIVEN** the TopBar tabs are `[s1, s2, s3, s4]`, the layout holds `[s1, s2]`, and `focusedIndex` is 0
- **WHEN** the user presses `Ctrl+Tab` twice
- **THEN** the layout holds `[s4, s2]` after the second press, with `[s3, s2]` after the first
- **AND** pane 2 keeps `s2` the whole time

#### Scenario: Ctrl+Tab with every tab in a pane
- **GIVEN** the TopBar tabs are `[s1, s2]` and the layout holds `[s1, s2]`
- **WHEN** the user presses `Ctrl+Tab`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is unchanged

#### Scenario: Ctrl+number focuses a pane session
- **GIVEN** the target workspace lists `s1`, `s2` and `s3`, and the layout holds `[s1, s2]` with `focusedIndex` 0
- **WHEN** the user presses `Ctrl+2`
- **THEN** `focusedIndex` is 1 and the layout holds `[s1, s2]`
