## MODIFIED Requirements

### Requirement: React overlays hide the page
Because a child webview is a native widget, React elements cannot draw over it. While any visible overlay element intersects the slot rectangle, the panel SHALL hide the active child webview, and SHALL show it again within one animation frame after the last intersecting overlay closes. Overlays are modals, the command palette, the search modal, confirm dialogs, popovers, menus, floating panels other than the browser's own, and the which-key hint, identified by the selector list in `src/lib/browser/overlayBlock.ts`. Only elements inside the page slot and the browser's own floating panel, whatever id it stores its geometry under, are excluded from the scan; the toolbar and tab strip are scanned, because their menus open over the page. Tooltips of the toolbar and tab strip open upward and are not scanned, so hovering tabs never hides the page. Toasts are not scanned either; while any child webview is visible, toasts and the card of agents' worktree and session-resume requests SHALL sit at the browser corner setting (default bottom-left, outside the right dock), and SHALL return to the other corner setting (default bottom-right) when none is visible. An overlay that does not intersect the slot SHALL NOT hide the page.

#### Scenario: Command palette hides the page
- **GIVEN** the browser panel is visible with an active child webview
- **WHEN** the user opens the command palette over the slot
- **THEN** the child webview SHALL be hidden
- **AND** after the palette closes the child webview SHALL be visible again with its scroll position unchanged

#### Scenario: Toolbar port menu hides the page
- **GIVEN** a visible child under the toolbar
- **WHEN** the user opens the ports menu of the toolbar and it overlaps the slot
- **THEN** the child webview SHALL be hidden until the menu closes

#### Scenario: The browser's own floating panel does not hide the page
- **GIVEN** the browser is in floating mode with its floating window at `{x:100, y:40, w:1200, h:800}` and a loaded page in the slot inside it
- **WHEN** no other overlay is open
- **THEN** the child SHALL be visible and its floating window SHALL NOT count as an overlay
- **AND** a scratchpad floating panel opened over the same slot SHALL hide the child

#### Scenario: Toasts stay visible beside the dock
- **GIVEN** a child webview is visible in the right dock and the corner settings have their defaults
- **WHEN** a toast such as "Session closed" with an Undo button is shown
- **THEN** it SHALL render at the bottom-left of the window, not under the page

#### Scenario: Worktree and resume requests stay visible beside the dock
- **GIVEN** a child webview is visible in the right dock and the corner settings have their defaults
- **WHEN** an agent asks for a new worktree session or to resume a session
- **THEN** the request card SHALL render at the bottom-left of the window, not under the page
- **AND** with no visible child webview the card SHALL render at the bottom-right

#### Scenario: Tab strip tooltip does not hide the page
- **WHEN** the mouse rests on a tab and its tooltip shows
- **THEN** the child webview SHALL stay visible

#### Scenario: Fullscreen terminal and quake cover the page
- **GIVEN** a visible child in the right dock
- **WHEN** the user toggles the fullscreen terminal or opens the quake terminal
- **THEN** the child webview SHALL be hidden until it closes

#### Scenario: Tab overflow and editors dropdown cover the page
- **WHEN** the user opens the "Show all tabs" overflow of the right panel tab bar or the editors dropdown of the top bar over the slot
- **THEN** the child webview SHALL be hidden until it closes

#### Scenario: Floating panel over the page hides it
- **GIVEN** the scratchpad or quick capture floating panel overlaps the slot
- **THEN** the child webview SHALL be hidden

#### Scenario: Overlay outside the slot is ignored
- **GIVEN** a visible child at `{x:600, y:80, w:500, h:700}`
- **WHEN** a popover opens at `{x:10, y:10, w:200, h:150}`
- **THEN** the child webview SHALL stay visible

#### Scenario: Nested overlays keep it hidden
- **GIVEN** a modal and a menu both intersect the slot
- **WHEN** the menu closes while the modal stays open
- **THEN** the child webview SHALL stay hidden
