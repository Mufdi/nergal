## MODIFIED Requirements

### Requirement: The panel is reachable and keyboard driven

The top bar and the command palette SHALL open the panel. The top bar button SHALL be named "Claude Artifacts" and SHALL show the Claude mark, and so SHALL the panel tab and the empty state; no other right panel SHALL use that icon. The mark SHALL NOT add a tooltip of its own. The panel SHALL move with `ArrowUp` and `ArrowDown`, preview with `Enter`, return with `Escape` and open the link with `O`. It SHALL take keyboard focus only when the user opened it. The keys SHALL keep working after the mouse used the preview.

#### Scenario: Top bar and palette reach the panel

- **GIVEN** a session with every optional panel disabled
- **WHEN** the top bar renders and the user runs "Open Artifacts Panel" from the palette
- **THEN** the top bar lists a "Claude Artifacts" button
- **AND** the right panel shows the Artifacts view, with the mark of that button in its tab and in its empty state

#### Scenario: Enter previews after the mouse opened a link

- **GIVEN** the panel lists `A` and `B`, both with link and preview, and the user clicked "Open" on `A`
- **WHEN** the user presses `ArrowDown` and `Enter`
- **THEN** the page of `B` is previewed and the browser received only the link of `A`, once

#### Scenario: Keyboard moves, previews and opens

- **GIVEN** the panel lists two entries with link and preview, and the first is selected
- **WHEN** the user presses `ArrowDown`, `Enter`, `Escape`, then `O`
- **THEN** the second page is previewed, the list returns with the second entry selected, and the browser receives the second link

#### Scenario: Leaving the preview with the mouse keeps the keys

- **GIVEN** the preview frame holds keyboard focus
- **WHEN** the mouse leaves the frame and the user presses `Escape`
- **THEN** focus is on the panel and the list returns

#### Scenario: An agent opens the panel without taking focus

- **GIVEN** the terminal has keyboard focus
- **WHEN** an agent runs "Open Artifacts Panel"
- **THEN** the panel shows and the focused element is unchanged

#### Scenario: Each right panel has its own icon

- **GIVEN** every optional panel is enabled and the agent of the active session supports plans
- **WHEN** the top bar renders
- **THEN** it shows 12 panel buttons with 12 different icons, and only "Claude Artifacts" has the Claude mark

#### Scenario: Holding the pointer shows one tooltip

- **GIVEN** the Artifacts view is open next to a document tab
- **WHEN** the user holds the pointer for 5 seconds on the "Claude Artifacts" button, and then on the panel tab
- **THEN** the only tooltip shown is the one of the app, and no "Claude" tooltip of the mark covers it
