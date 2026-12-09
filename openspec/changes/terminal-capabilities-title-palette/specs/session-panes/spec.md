## MODIFIED Requirements

### Requirement: Pane session label
Each pane that draws its frame border SHALL show a label on its top border, centered horizontally. The label SHALL hold the session status dot (`SessionIndicator` size `xs`) and the session name. A pane with no session, or with no border (single pane in fullscreen), SHALL show no label. The label SHALL be a filled tab hanging from the top border: on the accent border its background SHALL be the primary color and its text the primary foreground color; otherwise its background SHALL be the opaque secondary color and its text the foreground color. The status dot SHALL sit on a terminal-surface backdrop so it stays visible on the primary tab in every state. A long name SHALL truncate with an ellipsis and show in full in a tooltip. When the program in a session pane has set a window title (`OSC 0` or `OSC 2`), the label SHALL show that title after the name as secondary text: smaller, muted, separated from the name by a gap. The title SHALL never replace the session name and SHALL NOT show when it is empty or equal to the session name. Control characters SHALL be removed from the title and its length SHALL be capped at 200 characters. The title SHALL truncate with an ellipsis before the name does, and SHALL show in full in its own tooltip. A shell pane SHALL show no program title.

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

#### Scenario: Program title shows after the name
- **GIVEN** the layout holds `[s1]`, `s1` is named `api`, and the program set the title `✳ Fix login`
- **WHEN** the center area renders
- **THEN** the label shows `api` followed by the muted text `✳ Fix login`

#### Scenario: Title never replaces the name
- **GIVEN** the layout holds `[s1]`, `s1` is named `api`, and the program set the title `vim`
- **WHEN** the user renames `s1` to `api-v2`
- **THEN** the label shows `api-v2` followed by `vim`

#### Scenario: Empty or equal title is hidden
- **GIVEN** `s1` is named `api`
- **WHEN** the program sets the title `api` or an empty title
- **THEN** the label shows only `api`

#### Scenario: Title is sanitized and capped
- **GIVEN** the program sets a title of `a\x1b[31mb` followed by 300 `x` characters
- **WHEN** the label text is computed
- **THEN** the control characters are removed and the text holds at most 200 characters

#### Scenario: Long title truncates before the name
- **GIVEN** a pane narrower than `api` plus its title
- **WHEN** the center area renders
- **THEN** the name `api` shows in full, the title ends with an ellipsis, and hovering the title shows a tooltip with the full title

#### Scenario: Shell pane shows no title
- **GIVEN** the layout holds `[s1, shell:x1]` and the shell sets the title `user@host: ~`
- **WHEN** the center area renders the shell pane
- **THEN** its label reads `Shell` and shows no program title
