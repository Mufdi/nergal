## RENAMED Requirements

- FROM: `### Requirement: Kitty keyboard protocol not advertised`
- TO: `### Requirement: Kitty keyboard protocol is advertised and tracked`

## MODIFIED Requirements

### Requirement: Kitty keyboard protocol is advertised and tracked
The terminal SHALL answer the kitty keyboard query `ESC [ ? u` with `ESC [ ? <flags> u`, where `<flags>` is the current flag value of the screen in use (0 when nothing was pushed). It SHALL track `ESC [ > <flags> u` (push), `ESC [ < <n> u` (pop `n` entries, default 1) and `ESC [ = <flags> ; <mode> u` (set) per screen, so the main screen and the alternate screen keep separate stacks, and the alternate screen's stack SHALL be emptied whenever the alternate screen is entered or left. A full reset (`ESC c`) SHALL clear the stacks. Setting the environment variable `NERGAL_DISABLE_KITTY_KEYBOARD` to `1` for the Nergal process SHALL restore the previous behavior for sessions created afterwards: no answer to the query, pushes ignored and every key encoded by the legacy path. There SHALL be no user-facing setting: a config file that still carries the removed `terminal_kitty_keyboard` key SHALL be loaded with that key ignored.

#### Scenario: Session answers the Kitty query with zero flags
- **WHEN** a session built by the app's session builder receives `ESC[?u`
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

#### Scenario: Flags left on the alternate screen do not reach the next program
- **GIVEN** the app wrote `ESC[?1049h` then `ESC[>1u` and the program never popped
- **WHEN** the app writes `ESC[?1049h` again and the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u`

#### Scenario: Legacy config key is ignored
- **GIVEN** a saved config containing `"terminal_kitty_keyboard": true`
- **WHEN** the config is loaded and a session is built by the app's session builder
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
User key events SHALL be encoded to terminal bytes in the backend. The frontend SHALL NOT encode key events locally. With kitty keys not active, the backend SHALL use `wezterm-term`'s input encoder. While kitty keys are active (flag 1 or flag 8 set on the active screen), the backend SHALL use the kitty encoder for the keys the requirement "Kitty key encoding while flags are active" lists, write plain text, Enter, Tab and Backspace directly, and use `wezterm-term`'s encoder only for arrows, Home, End, Insert, Delete, Page keys and F1 to F12.

#### Scenario: Key event sent to backend
- **WHEN** the user presses a key while the terminal has focus
- **THEN** the frontend SHALL build a `TerminalKeyEvent` from the `KeyboardEvent` and invoke `terminal_input(session_id, event)`
- **AND** the frontend SHALL NOT attempt to compute the terminal byte representation locally

#### Scenario: Backend encodes and writes to PTY
- **WHEN** `terminal_input` is invoked while kitty keys are not active
- **THEN** the backend SHALL map the event to `wezterm_term::KeyCode` + `Modifiers`
- **AND** SHALL call `Terminal::key_down`, which SHALL encode and write bytes to the PTY writer

#### Scenario: Keypad navigation key with Num Lock off
- **GIVEN** no kitty flags are active
- **WHEN** the frontend sends code `Numpad1` with typed key `End`, then `Numpad8` with typed key `ArrowUp`
- **THEN** the PTY SHALL receive `ESC[F` and `ESC[A`
- **AND** a keypad key whose typed key is `Clear` SHALL send nothing

#### Scenario: Ctrl+Backspace encodes distinctly from Backspace
- **GIVEN** the app pushed kitty flags 1
- **WHEN** the user presses Ctrl+Backspace
- **THEN** the PTY SHALL receive exactly `ESC[127;5u`
- **AND** plain Backspace SHALL send `0x7f`

## ADDED Requirements

### Requirement: Text and basic keys are written directly while kitty keys are active
Kitty keys are active when the flags of the active screen include bit 1 (disambiguate) or bit 8 (report all keys). Flags that hold neither (for example 2, 4 or 16 alone) SHALL behave as flags 0 for every key. While kitty keys are active, a lone modifier key SHALL send nothing. Text from an IME (event code `IME`) and text typed with no Ctrl, Alt or Super SHALL be written as the typed UTF-8 text, never through the modifyOtherKeys form, so Shift+Space and Shift+É stay text. A text key is a single printable character; control characters are not text. Unmodified Enter, Tab and Backspace SHALL be written as `0x0d`, `0x09` and `0x7f`.

#### Scenario: Shifted text stays text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Shift+a and Shift+Space
- **THEN** the PTY SHALL receive `A` and a space

#### Scenario: IME text is not escaped
- **GIVEN** the app pushed flags 9
- **WHEN** the frontend sends the composed text `é` with event code `IME`
- **THEN** the PTY SHALL receive the UTF-8 bytes of `é`

#### Scenario: Plain Enter, Tab and Backspace under flags 5
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Enter, Tab and Backspace
- **THEN** the PTY SHALL receive `0x0d`, `0x09` and `0x7f`

### Requirement: Kitty key encoding while flags are active
While kitty keys are active, the terminal SHALL decide the remaining keys in this order, first match wins:
1. With flag 8 set, unmodified unshifted text, Enter, Tab and Backspace SHALL use the kitty encoder, which leaves ASCII letters, digits and punctuation as text unless flag 4 is also set (then `a` is `ESC[97;1u`) and escapes the space and other characters (`ESC[32;1u`, `ESC[233;1u`); Shift-only text and IME text stay text.
2. Escape with no modifier, flag 1 set and flag 8 not set SHALL encode as `ESC[27u`.
3. Enter, Tab, Backspace and Escape with at least one of Shift, Ctrl, Alt or Super, and every Escape under flag 8, SHALL use the kitty encoder.
4. Text with Ctrl, Alt or Super, and F13 to F24, SHALL use the kitty encoder.
5. Keypad keys SHALL use the kitty encoder only with flag 8 set; without it, keypad digits are their text and NumpadEnter is Enter, so Ctrl+NumpadEnter encodes exactly like Ctrl+Enter.
6. Everything else, including arrows, Home, End, Insert, Delete, Page keys and F1 to F12 with or without modifiers, SHALL use the legacy encoder, whatever the flags (Delete stays `ESC[3~` under flag 8).

#### Scenario: Ctrl+Enter, Shift+Enter, Alt+Enter with flags 5
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Ctrl+Enter, Shift+Enter and Alt+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u`, `ESC[13;2u` and `ESC[13;3u`

#### Scenario: Ctrl+NumpadEnter matches Ctrl+Enter without flag 8
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Ctrl+NumpadEnter and Shift+NumpadEnter
- **THEN** the PTY SHALL receive `ESC[13;5u` and `ESC[13;2u`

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

#### Scenario: Escape with a modifier keeps the modifier
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Ctrl+Escape, Alt+Escape and Shift+Escape
- **THEN** the PTY SHALL receive `ESC[27;5u`, `ESC[27;3u` and `ESC[27;2u`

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
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses Numpad1 (typed key `1`) and NumpadEnter
- **THEN** the PTY SHALL receive `ESC[57400;129u` and `ESC[57414;1u`

#### Scenario: Keypad without flag 8 is text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Numpad1 (typed key `1`)
- **THEN** the PTY SHALL receive `1`

#### Scenario: Flags without disambiguate behave as flags 0
- **GIVEN** the app pushed flags 2
- **WHEN** the user presses Ctrl+Enter in a Claude Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~` once

### Requirement: Kitty mode takes precedence over modifyOtherKeys
Claude Code writes `ESC[>4;2m` (modifyOtherKeys 2) and `ESC[>5u` together. While kitty keys are active, the modifyOtherKeys level SHALL have no effect on any key: text is written as UTF-8 and chords use the kitty form. The level SHALL apply whenever kitty keys are not active on the current screen (including a level set while they were active, seen from another screen), until it is cleared as the requirement "The shell after an agent exits receives legacy keys" says.

#### Scenario: Shift+Space and Shift+accented text under both modes
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`
- **WHEN** the user presses Shift+Space and Shift+É
- **THEN** the PTY SHALL receive a space and `É`
- **AND** no `ESC[27;2;32~` or `ESC[27;2;201~` SHALL be written

#### Scenario: Chords under both modes
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`
- **WHEN** the user presses Ctrl+Enter and Ctrl+c
- **THEN** the PTY SHALL receive `ESC[13;5u` and `ESC[99;5u`

#### Scenario: Popping the kitty flags also ends modifyOtherKeys
- **GIVEN** the app wrote `ESC[>4;2m`, `ESC[>5u` and `ESC[<u`
- **WHEN** the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

### Requirement: The shell after an agent exits receives legacy keys
The modifyOtherKeys level SHALL end with the kitty lifetime, decided per parsed action and never per read chunk. For each kitty push, pop, set or full reset (`ESC c`) the terminal received, if the active kitty flags go from active to not active across that one action, it SHALL clear the modifyOtherKeys level locally, as if `ESC[>4m` had been received, before the next action runs, and without writing anything to the PTY. Entering or leaving the alternate screen is not such an action and never clears the level. The result is the same however the bytes are split across reads. After an agent exits, the shell prompt SHALL therefore receive Ctrl+C as `0x03`, Ctrl+R as `0x12` and Ctrl+Backspace as `0x17`, whether or not the agent reset modifyOtherKeys itself. Claude Code resets it (it writes `ESC[<u` and `ESC[>4m` on exit), so this is a guarantee for crashes and other programs. A program that is suspended or killed without popping keeps its flags and level until it resumes or `reset`, as before.

#### Scenario: Claude Code exit sequence
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`, and later `ESC[<u` then `ESC[>4m`
- **WHEN** the user presses Ctrl+c, Ctrl+r and Ctrl+Backspace
- **THEN** the PTY SHALL receive `0x03`, `0x12` and `0x17`

#### Scenario: Agent that forgets to reset modifyOtherKeys
- **GIVEN** the app wrote `ESC[>4;2m`, `ESC[>5u` and `ESC[<u` and never `ESC[>4m`
- **WHEN** the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: Push, set and pop in one write
- **WHEN** the app writes `ESC[>5u ESC[>4;2m ESC[<u` in a single write and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: Pushing inactive flags over active ones
- **WHEN** the app writes `ESC[>5u ESC[>4;2m ESC[>2u` in a single write and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: A later set survives an earlier pop
- **GIVEN** the app wrote `ESC[>5u`
- **WHEN** the app writes `ESC[<u ESC[>4;2m` in a single write and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `ESC[27;5;99~`

#### Scenario: Full reset clears it too
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`
- **WHEN** the terminal receives `ESC c` and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: Entering the alternate screen does not clear it
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u` on the main screen
- **WHEN** the app writes `ESC[?1049h` and the user presses Ctrl+Enter in a non-Claude-Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~`

#### Scenario: modifyOtherKeys without kitty is untouched
- **GIVEN** the app wrote `ESC[>4;2m` and never pushed kitty flags
- **WHEN** the user presses Ctrl+c
- **THEN** the PTY SHALL receive `ESC[27;5;99~`

### Requirement: Keys use the legacy encoding when kitty keys are not active
While kitty keys are not active (flags 0, flags without bit 1 or 8, or `NERGAL_DISABLE_KITTY_KEYBOARD=1`), every key SHALL encode as it did before kitty support: the wezterm-term encoder, the modifyOtherKeys form after `ESC[>4;2m`, Ctrl+Backspace as `0x17`, and the key hacks of the requirement "Kitty encoding takes precedence over the legacy key hacks".

#### Scenario: Plain shell chords
- **GIVEN** no kitty flags are active
- **WHEN** the user presses Enter, Ctrl+Enter, Escape, Ctrl+Backspace, Alt+a and Ctrl+c
- **THEN** the PTY SHALL receive `0x0d`, `0x0d`, `0x1b`, `0x17`, `ESC a` and `0x03`

#### Scenario: Flags return to zero
- **GIVEN** the app pushed flags 5 and then popped them
- **WHEN** the user presses Ctrl+Backspace
- **THEN** the PTY SHALL receive `0x17`

#### Scenario: modifyOtherKeys still works
- **GIVEN** no kitty flags are active and the app wrote `ESC[>4;2m`
- **WHEN** the user presses Ctrl+Enter in a non-Claude-Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~`

#### Scenario: Kill switch keeps Ctrl+Enter as before
- **GIVEN** `NERGAL_DISABLE_KITTY_KEYBOARD=1` when the session is created
- **WHEN** the app writes `ESC[>5u` and the user presses Ctrl+Enter
- **THEN** the PTY SHALL receive `0x0d` in a plain session and `ESC[27;5;13~` in a Claude Code session

### Requirement: Kitty encoding takes precedence over the legacy key hacks
Nergal keeps three key hacks for programs that do not use kitty keys: the Claude Code Ctrl+Enter override (`ESC[27;5;13~`), the Shift+Enter line feed (`0x0a`) and the Ctrl+Backspace to Ctrl+W remap. They SHALL apply only while kitty keys are not active. While kitty keys are active, the kitty rules decide every key and none of the three hacks SHALL fire.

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

### Requirement: Keys written in kitty mode keep their typed order
While kitty keys are active, text, unmodified Enter, Tab and Backspace, and every kitty-encoded key SHALL reach the PTY in the order the user pressed them. Arrows, Home, End, Insert, Delete, Page keys and F1 to F12 go through the wezterm-term writer and MAY overtake or trail a key pressed within the same few milliseconds.

#### Scenario: Text then Shift+Enter then text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses `h`, `i`, Shift+Enter and `x` in quick succession
- **THEN** the PTY SHALL receive `h`, `i`, `ESC[13;2u` and `x` in that order

### Requirement: The first kitty keyboard version reports key presses only
The terminal SHALL send no key release or repeat event, whatever the flags say. It SHALL send nothing for a modifier key pressed alone. It SHALL set the Num Lock bit of the modifier field only for keypad digit keys under flag 8, derived from the typed key (a single digit means Num Lock on; a navigation name such as `End` means off and the key uses the legacy encoder), and it SHALL never set the Caps Lock bit. Under flag 8 the terminal deviates from the protocol in two ways: unmodified ASCII letters, digits and punctuation (without flag 4), and Shift-only text, stay text instead of becoming escape codes. These limits SHALL hold whether or not flag 2 or flag 8 is active.

#### Scenario: Flag 2 gives presses only
- **GIVEN** the app pushed flags 3
- **WHEN** the user presses and releases Ctrl+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u` once and nothing on release

#### Scenario: A lone modifier sends nothing
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses and releases Shift alone
- **THEN** the PTY SHALL receive nothing

#### Scenario: Keypad with Num Lock off uses the legacy form
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses Numpad1 with typed key `End`
- **THEN** the PTY SHALL receive `ESC[F`
