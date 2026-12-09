## RENAMED Requirements

- FROM: `### Requirement: Kitty keyboard protocol not advertised`
- TO: `### Requirement: Kitty keyboard protocol is advertised and tracked`

## MODIFIED Requirements

### Requirement: Kitty keyboard protocol is advertised and tracked
The terminal SHALL answer the kitty keyboard query `ESC [ ? u` with `ESC [ ? <flags> u`, where `<flags>` is the current flag value of the screen in use (0 when nothing was pushed). It SHALL track `ESC [ > <flags> u` (push), `ESC [ < <n> u` (pop `n` entries, default 1) and `ESC [ = <flags> ; <mode> u` (set) per screen, so the main screen and the alternate screen keep separate stacks. A full reset (`ESC c`) SHALL clear the stacks. Setting the environment variable `NERGAL_DISABLE_KITTY_KEYBOARD` to `1` for the Nergal process SHALL restore the previous behavior for sessions created afterwards: no answer to the query, pushes ignored and every key encoded by the legacy path. There SHALL be no user-facing setting: a config file that still carries the removed `terminal_kitty_keyboard` key SHALL be loaded with that key ignored.

#### Scenario: Session answers the Kitty query with zero flags
- **WHEN** a session created through the normal app path receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u` to the PTY

#### Scenario: Push is reported by the query
- **GIVEN** the app wrote `ESC[>5u`
- **WHEN** the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?5u`

#### Scenario: Pop restores the previous flags
- **GIVEN** the app wrote `ESC[>1u` then `ESC[>5u`
- **WHEN** the app writes `ESC[<u` and the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?1u`

#### Scenario: The alternate screen has its own stack
- **GIVEN** the app wrote `ESC[?1049h` then `ESC[>1u`
- **WHEN** the app writes `ESC[?1049l` and the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u`

#### Scenario: Legacy config key is ignored
- **GIVEN** a saved config containing `"terminal_kitty_keyboard": true`
- **WHEN** the config is loaded and a session is created through the normal app path
- **THEN** the load SHALL succeed
- **AND** the session SHALL answer `ESC[?u` with `ESC[?0u`

#### Scenario: Session does not answer the Kitty query
- **GIVEN** `NERGAL_DISABLE_KITTY_KEYBOARD=1` when the session is created (the kill switch)
- **WHEN** the session receives `ESC[>5u` and then `ESC[?u`
- **THEN** the terminal SHALL write nothing to the PTY
- **AND** Ctrl+Enter SHALL encode as it did before this change

#### Scenario: Full reset clears the stack
- **GIVEN** the app wrote `ESC[>5u`
- **WHEN** the session receives `ESC c` and then `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u`

### Requirement: Input encoding via wezterm
User key events SHALL be encoded to terminal bytes in the backend. The frontend SHALL NOT encode key events locally. With no kitty flags active, the backend SHALL use `wezterm-term`'s input encoder. With kitty flags active, the backend SHALL use the kitty encoder for the keys the requirement "Kitty key encoding while flags are active" lists and `wezterm-term`'s encoder for the rest.

#### Scenario: Key event sent to backend
- **WHEN** the user presses a key while the terminal has focus
- **THEN** the frontend SHALL build a `TerminalKeyEvent` from the `KeyboardEvent` and invoke `terminal_input(session_id, event)`
- **AND** the frontend SHALL NOT attempt to compute the terminal byte representation locally

#### Scenario: Backend encodes and writes to PTY
- **WHEN** `terminal_input` is invoked with no kitty flags active
- **THEN** the backend SHALL map the event to `wezterm_term::KeyCode` + `Modifiers`
- **AND** SHALL call `Terminal::key_down`, which SHALL encode and write bytes to the PTY writer

#### Scenario: Ctrl+Backspace encodes distinctly from Backspace
- **GIVEN** the app pushed kitty flags 1
- **WHEN** the user presses Ctrl+Backspace
- **THEN** the PTY SHALL receive exactly `ESC[127;5u`
- **AND** plain Backspace SHALL send `0x7f`

## ADDED Requirements

### Requirement: Kitty key encoding while flags are active
While the active kitty flags of the screen are non-zero, the terminal SHALL encode a key with the kitty encoder when it is one of: Escape; Enter, Tab or Backspace with at least one of Shift, Ctrl, Alt or Super; a text key with Ctrl, Alt or Super; F13 to F24; and, when flag 8 is set, Enter, Tab, Backspace, Escape, text and keypad keys. Every other key, including unmodified text, Shift-only text, arrows, Home, End, Insert, Delete, Page keys and F1 to F12 with or without modifiers, SHALL use the legacy encoder. Shift-only text SHALL be sent as the typed text, whatever flags are active. Escape with flag 1 set SHALL encode as `ESC[27u`. Text produced by an IME (event code `IME`) SHALL be sent as plain text.

#### Scenario: Ctrl+Enter, Shift+Enter, Alt+Enter with flags 5
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Ctrl+Enter, Shift+Enter and Alt+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u`, `ESC[13;2u` and `ESC[13;3u`

#### Scenario: Alt+a and Ctrl+c with flags 1
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Alt+a and Ctrl+c
- **THEN** the PTY SHALL receive `ESC[97;3u` and `ESC[99;5u`

#### Scenario: Plain Delete keeps its legacy form
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Delete with no modifier
- **THEN** the PTY SHALL receive `ESC[3~`

#### Scenario: Escape is disambiguated
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Escape
- **THEN** the PTY SHALL receive `ESC[27u`

#### Scenario: Shifted text stays text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Shift+a
- **THEN** the PTY SHALL receive `A`

#### Scenario: Shift+Tab with flags 1
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Shift+Tab
- **THEN** the PTY SHALL receive `ESC[9;2u`

#### Scenario: Arrows and function keys stay legacy
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Up, Ctrl+Up and F1
- **THEN** the PTY SHALL receive `ESC[A`, `ESC[1;5A` and `ESC O P`

#### Scenario: F13 uses the kitty code
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses F13
- **THEN** the PTY SHALL receive `ESC[57376;1u`

#### Scenario: Report all keys encodes the basic keys
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses Enter, Escape, Tab, Backspace and Space
- **THEN** the PTY SHALL receive `ESC[13;1u`, `ESC[27;1u`, `ESC[9;1u`, `ESC[127;1u` and `ESC[32;1u`

#### Scenario: Keypad with flag 8
- **GIVEN** the app pushed flags 9 and NumLock is on
- **WHEN** the user presses Numpad1 and NumpadEnter
- **THEN** the PTY SHALL receive `ESC[57400;129u` and `ESC[57414;1u`

#### Scenario: Keypad without flag 8 is text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Numpad1 with NumLock on
- **THEN** the PTY SHALL receive `1`

#### Scenario: IME text is not escaped
- **GIVEN** the app pushed flags 9
- **WHEN** the frontend sends the composed text `é` with event code `IME`
- **THEN** the PTY SHALL receive the UTF-8 bytes of `é`

### Requirement: Keys use the legacy encoding when no kitty flags are active
While the active kitty flags are 0, or when `NERGAL_DISABLE_KITTY_KEYBOARD=1`, every key SHALL encode as it did before kitty support: the wezterm-term encoder, the modifyOtherKeys form after `ESC[>4;2m`, Ctrl+Backspace as `0x17`, and the two key hacks of the requirement "Kitty encoding takes precedence over the legacy key hacks".

#### Scenario: Plain shell chords
- **GIVEN** no kitty flags are active
- **WHEN** the user presses Enter, Shift+Enter, Ctrl+Enter, Escape, Ctrl+Backspace, Alt+a and Ctrl+c
- **THEN** the PTY SHALL receive `0x0d`, `0x0a`, `0x0d`, `0x1b`, `0x17`, `ESC a` and `0x03`

#### Scenario: Flags return to zero
- **GIVEN** the app pushed flags 5 and then popped them
- **WHEN** the user presses Ctrl+Backspace
- **THEN** the PTY SHALL receive `0x17`

#### Scenario: modifyOtherKeys still works
- **GIVEN** no kitty flags are active and the app wrote `ESC[>4;2m`
- **WHEN** the user presses Ctrl+Enter in a non-Claude-Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~`

### Requirement: Kitty encoding takes precedence over the legacy key hacks
Nergal keeps three key hacks for programs that do not use kitty keys: the Claude Code Ctrl+Enter override (`ESC[27;5;13~`), the Shift+Enter line feed (`0x0a`) and the Ctrl+Backspace to Ctrl+W remap. They SHALL apply only while the active kitty flags are 0. While the flags are non-zero, the kitty rules decide every key and none of the three hacks SHALL fire.

#### Scenario: Claude Code before it pushes flags
- **GIVEN** a Claude Code session with kitty flags 0
- **WHEN** the user presses Ctrl+Enter
- **THEN** the PTY SHALL receive `ESC[27;5;13~` once

#### Scenario: Claude Code after it pushes flags 5
- **GIVEN** a Claude Code session whose app wrote `ESC[>5u`
- **WHEN** the user presses Ctrl+Enter, then Shift+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u`, then `ESC[13;2u`
- **AND** no `ESC[27;5;13~` and no `0x0a` SHALL be written

#### Scenario: Shift+Enter in a plain shell
- **GIVEN** a session with kitty flags 0
- **WHEN** the user presses Shift+Enter
- **THEN** the PTY SHALL receive exactly `0x0a`

### Requirement: The first kitty keyboard version reports key presses only
The terminal SHALL send no key release or repeat event, whatever the flags say. It SHALL send nothing for a modifier key pressed alone. It SHALL set the Caps Lock and Num Lock bits of the modifier field only for keypad digit keys, derived from the typed key. These limits SHALL hold whether or not flag 2 or flag 8 is active.

#### Scenario: Flag 2 gives presses only
- **GIVEN** the app pushed flags 3
- **WHEN** the user presses and releases Ctrl+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u` once and nothing on release

#### Scenario: A lone modifier sends nothing
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses and releases Shift alone
- **THEN** the PTY SHALL receive nothing

#### Scenario: Caps Lock does not change an ordinary chord
- **GIVEN** the app pushed flags 5 and Caps Lock is on
- **WHEN** the user presses Ctrl+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u`
