## MODIFIED Requirements

### Requirement: The region stays clear of the browser page and is not a dialog

The region SHALL sit at the chosen corner, and at the chosen browser corner while a browser page is visible. A toast SHALL NOT count as an open dialog, for keyboard handling or for hiding the browser page.

#### Scenario: The region moves left while a page is visible

- **GIVEN** both corner settings have their defaults, a toast is showing and no browser page is visible
- **WHEN** 1 browser page becomes visible, and later 0
- **THEN** the region is bottom-right, then bottom-left, then bottom-right, with the same toast

#### Scenario: A toast is not a dialog

- **GIVEN** no dialog is open
- **WHEN** a toast with an action is showing
- **THEN** the dialog-open check answers `false` and the page overlay scan finds 0 overlays

## ADDED Requirements

### Requirement: The user chooses the corner of toasts and agent requests

Toasts and the request card SHALL sit at the corner `notice_corner` (default `bottom-right`), and at `notice_corner_browser` (default `bottom-left`) while a browser page is visible. Each SHALL be `top-left`, `top-right`, `bottom-left` or `bottom-right`; another stored value acts as the default. A top corner SHALL be below the top bar. Settings, Notifications and agent control SHALL set both, without confirmation.

#### Scenario: A chosen corner moves toasts and the card

- **GIVEN** `notice_corner` is `top-left`, no page is visible, 1 toast and 1 agent request show
- **WHEN** the window renders
- **THEN** the toast and the request card are in the top-left stack, below the top bar

#### Scenario: The browser corner applies while a page is visible

- **GIVEN** `notice_corner` is `top-right`, `notice_corner_browser` is `top-left` and 1 toast shows
- **WHEN** 1 browser page becomes visible, and later 0
- **THEN** the stack is top-right, then top-left, then top-right

#### Scenario: An unknown corner value falls back to the default

- **GIVEN** `notice_corner` is `middle` and `notice_corner_browser` is empty
- **WHEN** 0 pages are visible, and then 1
- **THEN** the stack is bottom-right, then bottom-left

#### Scenario: Settings shows the default for an unknown corner value

- **GIVEN** `notice_corner` is `middle` and `notice_corner_browser` is empty
- **WHEN** Settings shows the Notifications section
- **THEN** the two corner fields show `Bottom right` and `Bottom left`

#### Scenario: Settings changes a corner

- **GIVEN** Settings shows the Notifications section with both corner fields at their defaults
- **WHEN** the user chooses `Top left` for the first field
- **THEN** `notice_corner` is `top-left` and `notice_corner_browser` stays at its default

#### Scenario: An agent sets a corner

- **GIVEN** agent control is on
- **WHEN** `settings.set` runs with `notice_corner` = `top-right`, and then with `middle`
- **THEN** the first call stores `top-right` without a dialog, and the second returns `invalid_args` and stores nothing

### Requirement: Toasts and the request card never cover each other

Toasts and the request card SHALL share one stack in the chosen corner. The card SHALL sit at the window edge of the corner and the toasts on its inner side. In every corner the stack SHALL end at least 44 px below the top of the window and 12 px above its bottom. When both do not fit, the toasts SHALL scroll with the newest in view; a toast taller than the space left scrolls too, and the card SHALL stay whole. A change of corner SHALL keep the showing toasts and the state of the card.

#### Scenario: The card sits at the edge and the toasts beside it

- **GIVEN** 1 toast and 1 agent request show
- **WHEN** the corner is `bottom-right`, and then `top-right`
- **THEN** the card is below the toast, then above it, and neither is positioned over the other

#### Scenario: A full stack stays inside the window

- **GIVEN** the window is 600 px high, 1 agent request with a card of 300 px and 5 toasts of 60 px show
- **WHEN** the corner is `bottom-right`, and then `top-right`
- **THEN** in both the stack is at most 544 px high, the card keeps its height and only the toasts scroll
- **AND** the newest toast is fully visible

#### Scenario: A change of corner keeps toasts and the card draft

- **GIVEN** 1 toast shows and the user edits a request, with the prompt changed to `abc`
- **WHEN** `notice_corner` changes from `bottom-right` to `top-left`
- **THEN** the same toast shows and the prompt field still holds `abc`

### Requirement: Toasts show above dialogs

The toast region SHALL show above dialogs and their backdrops. A click on a toast or on its buttons SHALL NOT close the dialog under it, and SHALL NOT move the focus out of that dialog.

#### Scenario: A click on a toast keeps the dialog open

- **GIVEN** a modal dialog is open with focus inside it, and a toast with action `Undo` shows
- **WHEN** the user clicks the title of the toast, and then `Undo`
- **THEN** the stack level is above the dialog level, the dialog stays open, the focus stays in the dialog and the action runs exactly 1 time

### Requirement: The request card stays visible behind an open dialog

While a dialog or the command palette is open, it SHALL show in front of the request card. The card SHALL stay visible in its place and SHALL NOT hide or show again because of a dialog. With no dialog open, the card SHALL show in front of the floating panels and SHALL answer to the mouse and the keyboard.

#### Scenario: An open dialog shows in front of the request card

- **GIVEN** 1 agent request shows
- **WHEN** the user opens Settings
- **THEN** the dialog level is above the card level and below the toast level, and the same card is still shown

#### Scenario: The request card works again after the dialog closes

- **GIVEN** 1 agent request shows and a dialog is open
- **WHEN** the dialog closes and the user clicks the card and presses `D`, or clicks `Approve`
- **THEN** the request is denied, or approved
