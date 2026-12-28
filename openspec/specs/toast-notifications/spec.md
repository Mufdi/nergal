# toast-notifications Specification

## Purpose

How the app shows short messages: what a toast contains, how long it stays, where it sits and how the keyboard reaches it.

## Requirements

### Requirement: Every part of a toast is visible

A toast SHALL show its title, its description, its action button and a close button labelled `Close notification` without hover or focus. The title SHALL show as written. An error toast SHALL also say `Error` to assistive technology, because its icon is the only visible sign. Toasts SHALL list vertically, newest at the bottom. Each toast SHALL use the theme popover and border colors and an icon colored by type (success, error, info). The entry animation SHALL be at most 200 ms, and SHALL NOT play when the user prefers reduced motion.

#### Scenario: A toast shows title, description, action and close button

- **GIVEN** no toast is showing
- **WHEN** a toast is raised with title `Update available`, description `Nergal v9.9.9 is out.` and action `Open About`
- **THEN** the title, the description, a button `Open About` and a button named `Close notification` are shown, and both buttons are exposed to assistive technology

#### Scenario: A title is shown as written

- **GIVEN** no toast is showing
- **WHEN** toasts with the titles `git init failed` and `agent-control.set` are raised
- **THEN** the shown texts are exactly `git init failed` and `agent-control.set`

#### Scenario: An error toast says so to assistive technology

- **GIVEN** no toast is showing
- **WHEN** an error toast and then an info toast are raised, both with the title `Agent: tab.focus`
- **THEN** the text exposed by the first starts with `Error: ` and the text exposed by the second does not, and both titles are exactly `Agent: tab.focus`

#### Scenario: The action button acts once and closes

- **GIVEN** a toast with action `Open About`
- **WHEN** the user presses `Open About`
- **THEN** the action runs exactly 1 time and the toast is gone

#### Scenario: The close button closes without the action

- **GIVEN** a toast with action `Open About`
- **WHEN** the user presses `Close notification`
- **THEN** the action runs 0 times and the toast is gone

### Requirement: A toast closes on its own duration

A toast without a stated duration SHALL close after 6000 ms. A toast declared "until closed" SHALL stay until the user or the app closes it. A countdown SHALL pause while the pointer is in the toast region, and continue with the remaining time. A countdown SHALL stop while focus is inside the region, also when the engine shows no focus ring, and SHALL start again with its full duration when focus leaves. Countdowns SHALL pause while Nergal's own interface does not have the focus, also while a native browser page holds it, and continue when the focus returns. The app SHALL be able to close one toast by its id. Dragging the pointer across a toast SHALL NOT close it.

#### Scenario: A toast without a duration closes after 6 seconds

- **GIVEN** a `Copied` toast raised at 0 ms
- **WHEN** 5999 ms pass, and then 1 ms more
- **THEN** the toast shows at 5999 ms and is gone at 6000 ms

#### Scenario: An until-closed toast stays

- **GIVEN** an until-closed toast `Unsaved text recovered`
- **WHEN** 600000 ms pass
- **THEN** the toast still shows

#### Scenario: A drag across a toast does not close it

- **GIVEN** an until-closed toast with an action
- **WHEN** the user presses the pointer on its text and drags 60 px to the right, and later 60 px down
- **THEN** the toast still shows and the action ran 0 times

#### Scenario: Pointer over the region pauses the countdown

- **GIVEN** a toast with 6000 ms, and the pointer enters the region at 5000 ms
- **WHEN** 10000 ms pass, the pointer leaves, and 1000 ms more pass
- **THEN** the toast shows until the pointer leaves and is gone 1000 ms after that

#### Scenario: Keyboard focus stops the countdown without a focus ring

- **GIVEN** a toast with 6000 ms, an engine where no element matches the focus-ring selector, and focus moves into the region at 5000 ms
- **WHEN** 10000 ms pass, focus leaves, and 5999 ms and then 1 ms more pass
- **THEN** the toast shows while focus is inside and 5999 ms after it leaves, and is gone at 6000 ms after it leaves

#### Scenario: An unfocused window pauses the countdown

- **GIVEN** a toast with 6000 ms, and Nergal's interface loses the focus at 1000 ms
- **WHEN** 60000 ms pass, the focus returns, and 5000 ms more pass
- **THEN** the toast shows until the focus returns and is gone 5000 ms after that

### Requirement: A toast with an id is replaced in place

Raising a toast with the id of a showing toast SHALL replace it: one toast remains, with only the new title, description, action and duration.

#### Scenario: The same id replaces the toast in place

- **GIVEN** a toast with id `x`, title `First`, description `d1` and action `Undo`
- **WHEN** a toast with id `x` and title `Second`, without description or action, is raised
- **THEN** exactly 1 toast shows, with title `Second`, no `d1` and no `Undo` button

#### Scenario: Dismissing by id closes only that toast

- **GIVEN** the toasts `A` with id `a` and `B` with id `b`
- **WHEN** the app dismisses id `a`
- **THEN** only `B` shows

#### Scenario: A toast raised before the region exists still shows

- **GIVEN** the toast region is not yet on screen
- **WHEN** a toast `Early` is raised and the region then appears
- **THEN** `Early` shows exactly 1 time

### Requirement: The limit never removes a toast that needs the user

A toast is transient when it has no action and is not until-closed. At most 3 transient toasts SHALL show; a new one closes the oldest. A toast that is not transient SHALL NOT be closed or disabled by this limit, and SHALL NOT count toward it. When the toasts exceed the window height, the region SHALL scroll. A long description SHALL scroll inside its toast, so the title and the buttons stay in view. A repeated notice about the same pinned note of the same session SHALL replace the earlier one, so a note that keeps changing never fills the region.

#### Scenario: A burst keeps the newest three

- **GIVEN** no toast is showing
- **WHEN** the plain toasts `T1`, `T2`, `T3`, `T4` and `T5` are raised in that order
- **THEN** exactly `T3`, `T4` and `T5` show

#### Scenario: Toasts that need the user are never pushed out

- **GIVEN** a toast `A` with an action and an until-closed toast `P`
- **WHEN** the plain toasts `T1` to `T5` are raised
- **THEN** exactly `A`, `P`, `T3`, `T4` and `T5` show, and the action of `A` can be pressed

#### Scenario: A note that keeps changing shows one toast

- **GIVEN** the toast `Could not save a recovery copy` shows, and session `s1` has the pinned notes `a.md` and `b.md`
- **WHEN** `a.md` changes 40 times and `b.md` changes 1 time
- **THEN** exactly 3 toasts show: the recovery toast and one `Pinned note updated` for each note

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

### Requirement: An Undo toast lasts exactly as long as its action

The toasts `Session closed`, `Session deleted` and `Workspace removed` SHALL have no countdown of their own. The app SHALL close them when it destroys the session or workspace, or when the user undoes. Closing one with its close button SHALL NOT cancel or speed up the pending action. Deleting a session or workspace, or cleaning a session up after its merge, SHALL end the pending close of each affected session, so no toast offers to undo the close of a session that is gone.

#### Scenario: The Undo toast lives as long as the delete

- **GIVEN** session `alpha` is deleted at 0 ms
- **WHEN** 6999 ms pass, and then 1 ms more
- **THEN** `Session deleted` with `Undo` shows at 6999 ms, and at 7000 ms it is gone and the session is deleted 1 time

#### Scenario: Hover does not keep an Undo alive

- **GIVEN** session `alpha` is closed at 0 ms and the pointer rests on its toast
- **WHEN** 5000 ms pass
- **THEN** the session is destroyed and no `Undo` button shows

#### Scenario: Closing an Undo toast keeps the pending action

- **GIVEN** session `alpha` is deleted at 0 ms
- **WHEN** the user presses `Close notification` at 1000 ms and 6000 ms more pass
- **THEN** the session is deleted exactly 1 time at 7000 ms

#### Scenario: Deleting a closed session leaves one Undo

- **GIVEN** the tab of session `alpha` is closed at 0 ms
- **WHEN** `alpha`, or its workspace, is deleted at 1000 ms, 6000 ms pass, and the user presses `Undo` on the delete toast
- **THEN** `Session closed` is gone from 1000 ms on, the terminal of `alpha` is destroyed 0 times, and `alpha` is back in its workspace

#### Scenario: Cleaning up a closed session ends its close

- **GIVEN** the tab of session `alpha` is closed at 0 ms
- **WHEN** `alpha` is cleaned up after its merge at 1000 ms, and 5000 ms pass
- **THEN** no toast offers an `Undo` from 1000 ms on, the terminal of `alpha` is destroyed exactly 1 time, and `alpha` is in no tab

### Requirement: The countdown is not announced each second

The ticking number SHALL be hidden from assistive technology. The accessible text SHALL state the whole grace time once and SHALL NOT change while it counts.

#### Scenario: The countdown is hidden from assistive technology

- **GIVEN** session `alpha` is closed at 0 ms
- **WHEN** 2000 ms pass, and then 2000 ms more
- **THEN** the visible text reads `"alpha" — undo within 3s` and then `"alpha" — undo within 1s`, and the accessible text stays `"alpha" — undo within 5 seconds`

### Requirement: Toasts never take the keyboard focus

Raising, replacing or removing a toast SHALL NOT move keyboard focus, also when an agent caused it, with two exceptions: the focused toast closes, or a replacement removes the focused action button.

#### Scenario: Toasts never take the focus

- **GIVEN** the keyboard focus is in the terminal
- **WHEN** an agent action raises a toast with an action, and it is then replaced and dismissed
- **THEN** the focus stays in the terminal at each step

### Requirement: The keyboard reaches the toasts

While a toast exists and no modal dialog is open, F6 without modifiers SHALL move focus to the toast region and SHALL NOT be sent to the terminal. The full views of zen mode are not modal dialogs, so F6 works in them. Forward Tab from the region SHALL reach every button of every showing toast, newest toast first. The newest toast SHALL be visible when the toasts exceed the window height. Escape on a focused toast SHALL close it. With no toast, or with a modifier, F6 SHALL go to the terminal. F6 with a modifier SHALL NOT move the focus from any place. While a modal dialog or the command palette is open, or when the last toast is already leaving, F6 SHALL do nothing to the toasts. F6 pressed inside a native browser page SHALL NOT reach the toasts.

While focus is on a toast whose description is longer than its visible part, the up and down arrows, Page Up and Page Down SHALL scroll that description. A key pressed while focus is inside the region SHALL act only on the toasts, whichever zone was active before. No panel, chip, dialog or global shortcut SHALL react to it.

#### Scenario: F6 from the terminal reaches the toasts

- **GIVEN** the focus is in the terminal and 1 toast shows
- **WHEN** the user presses F6, and then F6 again
- **THEN** the terminal receives 0 bytes, the focus moves to the toast region, and then returns to the terminal

#### Scenario: F6 without a toast goes to the terminal

- **GIVEN** the focus is in the terminal
- **WHEN** the user presses F6 with 0 toasts, or Shift+F6 with 1 toast
- **THEN** the terminal receives the key and the focus does not move

#### Scenario: Tab and Escape work inside the region

- **GIVEN** the focus is on the toast region with 1 toast that has an action
- **WHEN** the user presses Tab until the action button has focus, and then Escape
- **THEN** the Tab key is not sent to the terminal and not swallowed, and Escape closes the toast without running the action

#### Scenario: The arrows scroll a long description

- **GIVEN** the focus is on a toast, or on its close button, whose description is 400 px tall with 120 px visible
- **WHEN** the user presses the down arrow, then Page Down, then the up arrow
- **THEN** the description moves down, further down, and then up, and with a description that fits, the keys move nothing in it and keep their default

#### Scenario: Keys on a toast button do not reach the panel

- **GIVEN** the right panel is the active zone with a key handler for Enter, Space, Escape and `j`, and focus is on the `Undo` button of a toast
- **WHEN** the user presses `j`, then Enter, and on a second identical toast Space
- **THEN** each `Undo` action runs exactly 1 time and the panel handler runs 0 times
- **AND** when Escape is pressed on a third toast, that toast closes and the panel handler runs 0 times

#### Scenario: Tab reaches every toast, newest first

- **GIVEN** the toast `Older` with action `Undo` and then the toast `Newer` with action `Copy text`, and focus on the region
- **WHEN** the user presses Tab through the region
- **THEN** focus visits `Newer` and its two buttons, then `Older` and its two buttons, and `Older` comes after `Newer` in the reading order

#### Scenario: F6 is ignored while a dialog is open

- **GIVEN** a modal dialog is open with focus inside it, and 1 toast shows
- **WHEN** the user presses F6
- **THEN** the focus stays in the dialog

#### Scenario: F6 is ignored while the command palette is open

- **GIVEN** the command palette is open with focus in its search field, and 1 toast shows
- **WHEN** the user presses F6
- **THEN** the focus stays in the search field

#### Scenario: F6 while the last toast is leaving does nothing

- **GIVEN** the focus is on a panel row and the last toast has closed but its exit animation still runs
- **WHEN** the user presses F6, the animation ends, and the user presses `j`
- **THEN** the focus stays on the row each time and the panel receives `j`

#### Scenario: F6 reaches the toasts in a zen view

- **GIVEN** the git, conflicts or pull request full view of zen mode is open, and 1 toast shows
- **WHEN** the user presses F6 in each view
- **THEN** the focus moves to the toast region in all 3 views

#### Scenario: F6 with a modifier never moves the focus

- **GIVEN** the focus is on a row of the right panel and 1 toast shows
- **WHEN** the user presses Shift+F6, Ctrl+F6 and Alt+F6
- **THEN** the focus stays on the row each time

### Requirement: The region holds the keyboard only on request and always gives it back

The toast region holds the keyboard only after F6 or Tab inside it, and every way out of it gives the keyboard back. A pointer press anywhere in the region (a toast, a gap, the padding or the scrollbar) SHALL NOT move the focus, so it stops no countdown and blocks no shortcut. The ways out are F6, Shift+Tab from the region or its first toast, Tab from the last button, Escape on the region, and the close of the focused toast (Escape, a button or the app) with no other toast taking the focus. Each SHALL move the focus to the element that had it before the region took it, whatever an earlier pointer press touched, when that element still exists and can take focus. Otherwise the focus SHALL go to the terminal when the focused pane has a terminal on screen, and else to nothing. When a replacement under the same id removes the focused action button, the focus SHALL move to that toast; otherwise the focus SHALL stay on the same control.

#### Scenario: A pointer press on a toast does not take the focus

- **GIVEN** the focus is in the terminal and a toast with 6000 ms shows
- **WHEN** the user presses the pointer on its title at 1000 ms, and the pointer leaves at once
- **THEN** the focus stays in the terminal, the next key reaches the terminal, and the toast is gone at 6000 ms

#### Scenario: A pointer press on the region outside a toast does not take the focus

- **GIVEN** the focus is in the terminal and 8 persistent toasts show
- **WHEN** the user presses the pointer on a gap between toasts, on the region padding and on its scrollbar track
- **THEN** the focus stays in the terminal after each press

#### Scenario: An earlier pointer press does not decide where a closed toast returns the focus

- **GIVEN** the user pressed the pointer on a toast with the focus in the terminal, then focused a panel row, pressed F6 and moved to a toast with no visible focus ring
- **WHEN** the user presses Escape and no other toast takes the focus
- **THEN** the focus is on the panel row

#### Scenario: Closing the focused toast after starting on nothing goes to the terminal

- **GIVEN** nothing has the focus, a terminal is on screen, and the user pressed F6 and moved to the only toast with no visible focus ring
- **WHEN** the toast closes by Escape, its close button, or the app
- **THEN** the focus is in the terminal after each of the 3 ways

#### Scenario: A replacement keeps the focus on its toast

- **GIVEN** the focus is on the action button of a toast
- **WHEN** a toast without an action replaces it under the same id
- **THEN** the focus is on that toast

#### Scenario: A replacement that keeps the action keeps the focus on the button

- **GIVEN** the toast `Agent: tabs.open` with action `View` shows, and the focus is on `View`, or on its close button
- **WHEN** the toast `Agent: tabs.close` with action `View` replaces it under the same id
- **THEN** the title is `Agent: tabs.close` and the focus is on the same button as before, in both cases

#### Scenario: Leaving returns the keyboard when the focus started on nothing

- **GIVEN** nothing has the focus, a terminal is on screen, and 1 toast shows
- **WHEN** the user presses F6, and then F6, Shift+Tab or Escape on the region
- **THEN** the focus is in the terminal after each of the 3 ways

#### Scenario: Leaving returns the keyboard when the previous element is gone

- **GIVEN** the user pressed F6 from a panel row, the row was then removed, and no terminal is on screen
- **WHEN** the user presses F6
- **THEN** nothing inside the toast region has the focus, and the next key reaches the app shortcuts

#### Scenario: Tab past the last button leaves the region

- **GIVEN** the user pressed F6 from the terminal, and 1 toast has an action
- **WHEN** the user presses Tab on the last button of the toast
- **THEN** the focus is in the terminal

### Requirement: Toasts reach the notification history

Every toast SHALL add one history entry with its title and plain-text description, unless it opts out.

#### Scenario: Delete toasts are recorded and Copied is not

- **GIVEN** an empty history
- **WHEN** session `alpha` is deleted and then a `Copied` toast that opts out is raised
- **THEN** the history holds exactly 1 entry, `Session deleted` with description `alpha`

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
