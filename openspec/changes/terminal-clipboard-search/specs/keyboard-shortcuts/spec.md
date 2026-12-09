## MODIFIED Requirements

### Requirement: Panel opening shortcuts
Daily surfaces SHALL keep `Ctrl+Shift+letter` (mnemonic = initial): `P` plan, `G` git, `D` diff, `S` spec, `K` file picker, `T` reopen last closed, `H` toggle annotation mode, `R` revise/resolve/apply (contextual), `B` right panel, `O` Obsidian panel (was `Ctrl+Shift+Q`; keeps the `obsidianEnabledAtom` gate). Long-tail surfaces SHALL move to the leader layer: `leader a` activity drawer, `leader b` browser, `leader c` ClickUp, `leader l` Linear, `leader o` ports popover, `leader x` cross-session, `leader s` scratchpad, `leader d` annotations drawer, `leader 0` zen (expand active panel), `leader Shift+F` files panel (moved from `Ctrl+Shift+F`, which now opens the in-terminal find bar). The system MUST NOT bind `Ctrl+Shift+U` (IBus), `Ctrl+Shift+C` (terminal copy), or `Ctrl+Shift+A`/`Ctrl+Shift+E` (OpenCode select-line).

#### Scenario: Integration panel via leader
- **WHEN** the user presses `Ctrl+Space` then `l`
- **THEN** the Linear panel toggles (gated on API key as today)

#### Scenario: Zen via leader 0
- **WHEN** a panel is active and the user presses `Ctrl+Space` then `0`
- **THEN** the active panel expands to Zen (same contextual routing as the old `Ctrl+Shift+0`)

#### Scenario: Files panel via leader
- **WHEN** the user presses `Ctrl+Space` then `Shift+F`
- **THEN** the Files panel toggles, as `Ctrl+Shift+F` did before

#### Scenario: Ctrl+Shift+F no longer opens Files
- **WHEN** the user presses `Ctrl+Shift+F` while the Files panel is closed
- **THEN** the Files panel stays closed and the find bar opens over the focused terminal

## ADDED Requirements

### Requirement: In-terminal search shortcut
The registry entry `terminal-find` SHALL be bound to the global `Ctrl+Shift+F`, matched by `event.code` `KeyF`, in every focus zone and in both ownership modes. The handler SHALL open the find bar over a terminal: the quake shell when the quake zone holds focus, otherwise the terminal of the focused center pane. When focus is outside a terminal, the handler SHALL first move focus to that terminal (zone `terminal`), then open the bar with its input focused. With no live terminal to search, the handler SHALL do nothing. The binding SHALL be rebindable like other global entries. The Files panel entry `open-files` SHALL move to `leader Shift+F`, and no other registry entry SHALL use either combo.

#### Scenario: Open the find bar from the terminal zone
- **GIVEN** the terminal zone holds focus with a live agent terminal
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** a find bar SHALL appear over that terminal with its input focused

#### Scenario: Open the find bar from another zone
- **GIVEN** the right panel holds focus and the focused pane has a live terminal
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** the focus zone SHALL become `terminal`
- **AND** the find bar SHALL open over the focused pane's terminal

#### Scenario: Open the find bar in the quake shell
- **GIVEN** the quake overlay is open with a shell and the quake zone holds focus
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** the find bar SHALL appear over the quake shell, not over the center terminal

#### Scenario: No terminal, no effect
- **GIVEN** the focused pane has no live terminal
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** nothing SHALL open and no error SHALL show

#### Scenario: No collision
- **WHEN** the registry loads
- **THEN** `Ctrl+Shift+F` SHALL map to exactly one entry, `terminal-find`
- **AND** `leader Shift+F` SHALL map to exactly one entry, `open-files`
