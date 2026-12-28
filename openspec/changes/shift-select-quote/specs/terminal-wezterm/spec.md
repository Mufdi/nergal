## ADDED Requirements

### Requirement: Shift drag quotes the selection into the prompt

In an agent terminal, a left drag that starts with Shift held and no Ctrl, Alt or Meta, on the first press of a click series, SHALL paste the selection into that terminal as a quote on release. A successful quote SHALL leave the clipboard unchanged and SHALL show no toast. A plain drag, a click, a double click and a triple click SHALL behave as before.

#### Scenario: Shift drag pastes two rows as a quote

- **GIVEN** agent terminal `s1` with rows `error: boom   ` and `  at main.rs:3`, and bracketed paste on
- **WHEN** the user presses with Shift on row 1 column 1, drags to the last character of row 2, releases Shift, then releases the button
- **THEN** `s1` receives one paste with the text `> error: boom` LF `>   at main.rs:3` and one space
- **AND** the clipboard is not written, no toast shows and nothing is submitted

#### Scenario: Drag without Shift alone still copies

- **GIVEN** the rows `error: boom` and `  at main.rs:3`
- **WHEN** the user drags over both rows with no modifier, then again with Shift and Ctrl, then again with Shift and Alt
- **THEN** each drag writes `error: boom` LF `  at main.rs:3` to the clipboard with the toast "Copied to clipboard"
- **AND** no drag pastes

#### Scenario: Shift click without movement stays a click

- **GIVEN** an agent terminal in the alternate screen
- **WHEN** the user presses and releases the left button with Shift on the same cell
- **THEN** the running app receives one press and one release with Shift set
- **AND** nothing is pasted or copied

#### Scenario: Shift double and triple click only copy

- **GIVEN** the row `cargo test --all`
- **WHEN** the user double clicks `cargo` with Shift held
- **THEN** the clipboard holds `cargo` and nothing is pasted
- **WHEN** the user then triple clicks the row with Shift held
- **THEN** the clipboard holds `cargo test --all` and nothing is pasted

#### Scenario: Second Shift press that moves does not quote

- **GIVEN** the row `cargo test --all`
- **WHEN** the user clicks `cargo` with Shift, then presses again with Shift as the second press of that series, drags one cell and releases
- **THEN** nothing is pasted

#### Scenario: Blank selection does nothing

- **GIVEN** two rows that hold only spaces
- **WHEN** the user drags over them with Shift
- **THEN** nothing is pasted, the clipboard is not written and no toast shows

#### Scenario: Wrapped rows quote as separate lines

- **GIVEN** a 10 column terminal where `0123456789abc` wraps into `0123456789` and `abc`
- **WHEN** the user drags over both rows with Shift
- **THEN** the pasted text is `> 0123456789` LF `> abc` and one space

#### Scenario: Scrolled back rows are quoted as shown

- **GIVEN** a view scrolled back 5 rows that shows `old one` and `old two`
- **WHEN** the user drags over both rows with Shift
- **THEN** the pasted text is `> old one` LF `> old two` and one space

#### Scenario: Split pane receives its own quote

- **GIVEN** panes `s1` and `s2` side by side, with `s1` focused and `s2` showing `from two`
- **WHEN** the user drags over `from two` in `s2` with Shift and releases over `s1`
- **THEN** only `s2` receives the paste `> from two` and one space

#### Scenario: Window blur during the drag cancels the quote

- **GIVEN** a Shift drag in progress over `abc`
- **WHEN** the window loses focus and the button release arrives later
- **THEN** nothing is pasted
- **AND** the clipboard holds `abc` with the toast "Copied to clipboard"

#### Scenario: Another session shown during the drag cancels the quote

- **GIVEN** a Shift drag in progress in the terminal of session `s1`
- **WHEN** the pane shows session `s2` and the user then releases the button
- **THEN** nothing is pasted into `s1` or `s2`
- **WHEN** the pane shows `s1` again and the user clicks elsewhere in the app
- **THEN** nothing is pasted

### Requirement: The quote has a fixed shape

The quote SHALL hold the rows that a plain drag would copy. Characters are removed and replaced first. Then each row loses its trailing spaces, and blank rows at both ends are dropped. Each row SHALL be prefixed with `> `, and rows SHALL be joined by one LF. The quote SHALL end with exactly one space and no LF, so the user types on the last row. That space SHALL be inside the bracketed paste. The PTY SHALL receive no byte after the end of the paste, so the quote SHALL NOT submit.

#### Scenario: The quote ends with a space inside the paste

- **GIVEN** an agent terminal with bracketed paste on and the quote `> a` followed by one space
- **WHEN** the quote is encoded for the PTY
- **THEN** the bytes are `ESC[200~> a`, one space, `ESC[201~`, with no CR and no byte after `ESC[201~`

#### Scenario: Blank rows at both ends are dropped

- **GIVEN** the five rows empty, `a`, empty, `b  ` and empty
- **WHEN** the user drags over all five with Shift
- **THEN** the pasted text is `> a` LF `> ` LF `> b` and one space

### Requirement: An unsafe quote becomes a copy

A quote SHALL reach a PTY only as a bracketed paste into an agent terminal. It SHALL NOT be pasted while Nergal records that the session waits for an answer, whatever the agent. The records are a pending or undelivered plan review, a pending question, a pending attention notice and a `blocked` root status. A terminal notification text is not such a record. In a shell pane, Shift drag SHALL behave as a plain drag. In every other unsafe case the unquoted selection SHALL go to the clipboard with a toast, and the PTY SHALL receive no byte.

#### Scenario: Shell pane keeps the plain copy

- **GIVEN** shell pane `s1::sh1` with the row `make build`
- **WHEN** the user drags over it with Shift
- **THEN** the clipboard holds `make build` with the toast "Copied to clipboard"
- **AND** the shell receives no byte

#### Scenario: Waiting session copies instead

- **GIVEN** agent terminal `s1` with the row `abc`, in turn with exactly the records of each case
  - a plan awaiting review
  - an undelivered plan decision
  - root status `blocked` with no kind
  - a pending question
  - a permission prompt
  - a background agent that needs input
  - a pending question and root status `idle`
  - a permission prompt and root status `working`
- **WHEN** the user drags over `abc` with Shift in each case
- **THEN** each time the clipboard holds `abc`, nothing is pasted and an info toast reads "Session may be waiting for an answer. Copied to clipboard instead"

#### Scenario: Bracketed paste off copies instead

- **GIVEN** an agent terminal whose running app has bracketed paste off, with rows `echo a` and `echo b`
- **WHEN** the user drags over both rows with Shift
- **THEN** the PTY receives no byte
- **AND** the clipboard holds `echo a` LF `echo b` with an info toast "Could not quote. Copied to clipboard instead"

### Requirement: A quote carries no control or invisible characters

Before the paste, the quote SHALL lose every C0 control except LF, DEL, every C1 control, every bidirectional control (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), every tag character (U+E0000 to U+E007F) and every supplementary variation selector (U+E0100 to U+E01EF). A tab SHALL become one space. CR LF, CR, U+2028 and U+2029 SHALL become LF, and each resulting line SHALL get its own `> `.

#### Scenario: Hostile characters cannot leave the paste

- **GIVEN** a selected row holding `a`, ESC, `[201~b`, BEL, U+009B, `c`, U+202E, `d`, U+E0041, tab, `e`, CR, `rm x`
- **WHEN** the user drags over it with Shift
- **THEN** the pasted text is `> a[201~bcd e` LF `> rm x` and one space

#### Scenario: Supplementary variation selectors are removed

- **GIVEN** a selected row `a`, U+E0100, U+E01EF, `b`
- **WHEN** the user makes the Shift drag over it
- **THEN** the paste is `> ab` and one space
