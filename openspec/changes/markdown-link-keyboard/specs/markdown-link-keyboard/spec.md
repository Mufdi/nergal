## ADDED Requirements

### Requirement: Tab moves between the links of a view

In a markdown view, `Tab` and `Shift+Tab` SHALL move the focus along its links and image placeholders, in document order, across all its blocks. `Tab` from the view itself SHALL go to the first one. At either end, and in a view with none, the key SHALL do what it does without this capability. Text fields and dialogs SHALL keep their own `Tab`. The focused one SHALL show a 2 px inset ring in the theme's ring color; the number and the return arrow of a footnote SHALL show it outside the glyph, which stays readable.

#### Scenario: Tab enters the links from the view

- **GIVEN** a plan `[a](https://a.example) and [b](https://b.example)` in the right panel, with the focus on the panel
- **WHEN** the user presses `Tab`, `Tab` and `Shift+Tab`
- **THEN** the focus is on `a`, then on `b`, then on `a`

#### Scenario: Tab at either end does what the panel did before

- **GIVEN** the same plan
- **WHEN** the user presses `Tab` with the focus on `b`, and `Shift+Tab` with the focus on `a`
- **THEN** each time the focus does not move, the key is cancelled and the terminal receives nothing
- **AND** `Shift+Tab` with the focus on the panel leaves the focus on the panel

#### Scenario: All blocks of one view form one sequence

- **GIVEN** a Linear issue tab with the description `[d](https://d.example)` and one comment `[c](https://c.example)`, with the focus on `d`
- **WHEN** the user presses `Tab`
- **THEN** the focus is on `c`

#### Scenario: Placeholders and note links are stops

- **GIVEN** a file preview of `![logo](https://e.example/a.png) [[Note]]` with note links enabled, with the focus on the preview
- **WHEN** the user presses `Tab` and `Tab`
- **THEN** the focus is on the button `[image: logo — click to load]`, then on the link `Note`

#### Scenario: A view with no links behaves as before

- **GIVEN** a plan `# Title` with the focus on the panel
- **WHEN** the user presses `Tab`
- **THEN** the focus stays on the panel and the key is cancelled

#### Scenario: A text field keeps its Tab

- **GIVEN** a Linear issue tab with a description link, with the focus in the comment field
- **WHEN** the user presses `Tab`
- **THEN** the key is not cancelled and the focus does not go to the description link

### Requirement: Enter activates the focused link or placeholder

`Enter` or numpad `Enter` without modifiers on a focused link or placeholder SHALL do what a click on it does, once per key press. No other key handler of the view SHALL act on that press or on its repeats, wherever the focus went. The focus SHALL stay on the link. An activation on a link SHALL NOT start an annotation. It SHALL open through the same checks as a click and through no other path.

#### Scenario: Enter opens the focused link once

- **GIVEN** the plan `[a](https://a.example)` with the focus on `a`
- **WHEN** the user presses `Enter` and holds it until it repeats twice
- **THEN** `https://a.example` opens exactly 1 time and the focus is on `a`

#### Scenario: Enter on a refused link behaves as a click

- **GIVEN** the plan `[x](irc://example.com/a)` with the focus on `x`
- **WHEN** the user presses `Enter`
- **THEN** nothing opens and the link-not-opened notice that a click shows appears 1 time

#### Scenario: Enter loads an image and the next Tab goes on

- **GIVEN** a file preview of `![logo](https://e.example/a.png) [b](https://b.example)` with the focus on the placeholder of `logo`
- **WHEN** the user presses `Enter`
- **THEN** the image `logo` shows, nothing opens and the focus is on the image
- **WHEN** the user presses `Tab`
- **THEN** the focus is on `b`

#### Scenario: Enter keeps the link focused in a Linear issue

- **GIVEN** a Linear issue tab with the description `[d](https://d.example)`, the cursor on `Open in Linear` and the focus on `d`
- **WHEN** the user presses `Enter`
- **THEN** only `https://d.example` opens and the focus is on `d`

#### Scenario: Enter on a link in annotation mode only follows the link

- **GIVEN** a plan with `[a](https://a.example)` in annotation mode, with the focus on `a`
- **WHEN** the user presses `Enter`
- **THEN** `https://a.example` opens 1 time and no annotation toolbar shows
- **WHEN** the key repeats twice before the release
- **THEN** both repeats are cancelled, nothing else opens and no annotation toolbar shows

#### Scenario: A held Enter on a placeholder does nothing more in a vault issue

- **GIVEN** an editable vault issue tab with the description `![logo](https://e.example/a.png) [b](https://b.example)`, the cursor on `Edit body` and the focus on the placeholder
- **WHEN** the user presses `Enter` and holds it until it repeats twice
- **THEN** the image `logo` shows with the focus on it, the note stays in view mode and nothing opens
- **AND** both repeats are cancelled
- **WHEN** the user releases the key and presses `Tab`
- **THEN** the focus is on `b`

#### Scenario: Enter on a footnote link keeps the focus on the link

- **GIVEN** the plan `text[^1] [b](https://b.example)` with its footnote and the focus on the footnote link
- **WHEN** the user presses `Enter`
- **THEN** the footnote scrolls into view, nothing opens and the browser does not navigate
- **AND** the focus is on the footnote link, and the next `Tab` moves it to `b`

### Requirement: A popup of the view owns its keys

While a picker or dropdown of the view is open, `Tab`, `Enter` and `Escape` SHALL act as without this capability, so they belong to it. The annotation toolbar is not one: the first `Escape` returns to the view and the second closes the toolbar.

#### Scenario: A popup of the view takes Enter and Escape

- **GIVEN** a Linear issue tab with a description link `d` focused and the status picker open on the option `In Progress`
- **WHEN** the user presses `Enter`
- **THEN** the issue takes the state `In Progress`, no link opens and the focus is on the issue body
- **WHEN** the user focuses `d`, opens the picker again and presses `Escape`
- **THEN** the picker closes, no link opens and the focus is on the issue body

### Requirement: An open popup outside the view owns its keys

While the notification history, the ports list, the provider status detail or the command palette is open, `Tab`, `Enter` and `Escape` SHALL act as without this capability, also when a link still has the focus.

#### Scenario: The notification history takes Enter and Escape

- **GIVEN** a plan with `[a](https://a.example)` focused and the notification history open with 1 notification
- **WHEN** the user presses `Enter`
- **THEN** the text of the notification is copied 1 time and no link opens
- **WHEN** the user presses `Escape` 1 time
- **THEN** the history closes

#### Scenario: The ports list takes Enter

- **GIVEN** a plan with `[a](https://a.example)` focused and the ports list open with 1 port selected
- **WHEN** the user presses `Enter`
- **THEN** the list asks to confirm freeing the port and no link opens

#### Scenario: A palette opened by an agent closes with one Escape

- **GIVEN** a plan with `[a](https://a.example)` focused and the command palette opened by an agent
- **WHEN** the user presses `Escape` 1 time
- **THEN** the palette closes and no link opens

### Requirement: Escape gives the focus back to the view

`Escape` inside a markdown view SHALL move the focus to the view itself and SHALL do nothing else. The next `Escape` SHALL act as without this capability.

#### Scenario: Escape returns to the view

- **GIVEN** the plan `[a](https://a.example) [b](https://b.example)` with the focus on `b`
- **WHEN** the user presses `Escape`
- **THEN** the focus is on the panel
- **WHEN** the user presses `Tab`
- **THEN** the focus is on `a`

#### Scenario: Escape in a floating detail closes it on the second press

- **GIVEN** a floating Linear issue detail with a description link that has the focus
- **WHEN** the user presses `Escape`
- **THEN** the detail stays open and its body has the focus
- **WHEN** the user presses `Escape` again
- **THEN** the detail closes

### Requirement: The keys of the view keep working

While a link or placeholder has the focus, the keys of its view SHALL act as with the focus on the view, except `Enter` and `Escape`. A key that moves the cursor of the view, and a render of the surrounding panel that does not reload the content, SHALL keep the same link focused.

#### Scenario: A review letter works from a link

- **GIVEN** a plan that waits for review, with `[a](https://a.example)` focused
- **WHEN** the user presses `a`
- **THEN** the plan is approved exactly 1 time

#### Scenario: Arrows move the issue cursor and the link keeps the focus

- **GIVEN** a Linear issue tab with a description link `d` that has the focus
- **WHEN** the user presses `ArrowDown`
- **THEN** the issue cursor moves to the next action and the focus is still on `d`

#### Scenario: Arrows leave an empty comment field and stay in one with text

- **GIVEN** a Linear issue with an empty comment field that has the focus, as after `Tab` from the last link
- **WHEN** the user presses `ArrowUp`
- **THEN** the issue cursor moves to the action before the field and the focus is on the issue
- **WHEN** the field holds `draft`, has the focus, and the user presses `ArrowUp`
- **THEN** the focus stays in the field

#### Scenario: A panel refresh keeps the transcript link focused

- **GIVEN** a transcript with an assistant message `[t](https://t.example)` and the focus on `t`
- **WHEN** the panel renders again with the same messages
- **THEN** `t` is the same element and keeps the focus

### Requirement: The arrows read the text of an issue

In the detail and the tab of a Linear issue, and of an issue note of the vault, `ArrowDown` and `ArrowUp` SHALL move the cursor to the next action when it is in view. When the next action is below the visible text, or none is left, `ArrowDown` SHALL scroll the text by 48 px and the cursor SHALL stay. `ArrowUp` SHALL do the same upwards, and SHALL reach the start of the text before the cursor leaves it. In the floating detail of a Linear issue, whose properties are beside the text, and while that text is longer than its view, `ArrowDown` and `ArrowUp` SHALL start in the text and stay in the column of the cursor. When the text fits, they SHALL walk every action, properties first. These keys SHALL work wherever the focus is inside the floating detail. There `ArrowRight` SHALL move the cursor to the first property, and `ArrowLeft` SHALL bring it back to its place in the text, without a scroll of the text. With `Ctrl`, `Alt`, `Shift` or `Meta`, and in a text field, these two keys SHALL keep their other use.

#### Scenario: The first Down reads the text of a floating issue

- **GIVEN** the floating detail of a Linear issue, just opened, with a text 1,000 px longer than its view
- **WHEN** the user presses `ArrowDown` and `ArrowDown`
- **THEN** the text scrolls 48 px each time, to 96 px, and no property gets the cursor
- **WHEN** the user presses `ArrowUp` 3 times
- **THEN** the text is at 0 px and no action has the cursor

#### Scenario: Right and Left move between the text and the properties

- **GIVEN** the same detail with the text at 48 px
- **WHEN** the user presses `ArrowRight`
- **THEN** the cursor is on the state and the text is still at 48 px
- **WHEN** the user presses `ArrowDown`, and then `ArrowLeft` and `ArrowDown`
- **THEN** the cursor moves to the next property, then leaves the properties, and the text is at 96 px

#### Scenario: The arrows work from the frame of the window and from its header

- **GIVEN** the same detail with the text at 0 px and the focus on the window itself, not on its content
- **WHEN** the user presses `ArrowDown`
- **THEN** the text is at 48 px
- **WHEN** a button of the header has the focus and the user presses `ArrowDown`
- **THEN** the text is at 96 px and the content has the focus

#### Scenario: The arrows work when a slow first frame leaves the focus on the window frame

- **GIVEN** a floating detail whose first frame takes 90 ms
- **WHEN** the user presses `ArrowDown`
- **THEN** the text is at 48 px

#### Scenario: The arrows walk every action when the text fits in the window

- **GIVEN** the floating detail of an issue whose text fits in its view, just opened
- **WHEN** the user presses `ArrowDown` and `ArrowDown`
- **THEN** the cursor is on the state, and then on the cycle

#### Scenario: Down scrolls the text before the comment field

- **GIVEN** an issue whose text is 1,000 px longer than its view, with the cursor on the last action before the comment field
- **WHEN** the user presses `ArrowDown`
- **THEN** the text scrolls 48 px and the cursor stays

#### Scenario: Down scrolls a vault note after its last action

- **GIVEN** a vault issue note longer than its view, with the cursor on its last action
- **WHEN** the user presses `ArrowDown` and `ArrowUp`
- **THEN** the text scrolls 48 px down and then 48 px up, and the cursor stays

#### Scenario: A text that fits only moves the cursor

- **GIVEN** an issue whose text fits in its view
- **WHEN** the user presses `ArrowDown`
- **THEN** the cursor moves to the next action

### Requirement: A note link that opens another note keeps the focus in the panel

When a link with the focus opens another note in the same tab, the focus SHALL go to the panel. When the link points to the note that is already open, the focus SHALL stay on the link.

#### Scenario: A note link that opens another note

- **GIVEN** a vault note tab with `[[Other]]` focused, where `Other` exists
- **WHEN** the user presses `Enter`
- **THEN** the tab shows `Other` and the focus is on the panel

#### Scenario: A note link to the note already open keeps its focus

- **GIVEN** the vault note `This` open in a tab, with its link `[[This#Heading]]` focused
- **WHEN** the user presses `Enter`
- **THEN** the tab still shows `This` and the focus is on the same link
