## ADDED Requirements

### Requirement: Text size shortcuts

The registry SHALL hold `text-size-increase`, `text-size-decrease` and `text-size-reset`, labelled `Increase Text Size`, `Decrease Text Size` and `Reset Text Size`, shown as Ctrl `+`, Ctrl `-` and Ctrl `0`. Grow SHALL match Ctrl with a key that types `+` (with or without Shift), with the unshifted `=` key of a US layout, or with the numpad `+`. Shrink SHALL match Ctrl without Shift with a key that types `-`, or with the numpad `-`. Reset SHALL match Ctrl without Shift with the `0` digit key or the numpad `0`. No chord SHALL match with Alt or Meta held. Ctrl+Shift+`-` SHALL reach the agent. A binding of another action that matches the same physical press SHALL win over these defaults, including a Ctrl+`0` binding saved before these actions existed. The three actions SHALL act also while keyboard ownership is `agent`. The `leader .` passthrough SHALL send these chords to the agent. Each action SHALL be rebindable and runnable from the command palette, and a palette or agent run SHALL pick its surface by the rules of the `text-size` capability, with the last focused zone in place of keyboard focus. A rebound action SHALL drop its default chords.

#### Scenario: US layout chords

- **GIVEN** a US layout, a focused terminal and size 13
- **WHEN** the user presses Ctrl+`=` and then Ctrl+Shift+`=`
- **THEN** the size SHALL be 15
- **AND** Ctrl+`-` SHALL then make it 14

#### Scenario: Latin American layout chords

- **GIVEN** a Latin American layout, a focused terminal and size 13
- **WHEN** the user presses Ctrl with the `+` key (physical right bracket key) twice and Ctrl with the `-` key (physical slash key) once
- **THEN** the size SHALL be 14

#### Scenario: Numpad chords

- **GIVEN** a focused terminal and size 13
- **WHEN** the user presses Ctrl+numpad `+`, Ctrl+numpad `+`, Ctrl+numpad `-` and Ctrl+numpad `0`
- **THEN** the size SHALL go 14, 15, 14, 13

#### Scenario: Undo still reaches the agent

- **GIVEN** a focused terminal running the agent
- **WHEN** the user presses Ctrl+Shift+`-` on a US layout or on a Latin American layout
- **THEN** the agent SHALL receive the key and no size SHALL change

#### Scenario: Passthrough sends Ctrl minus to the agent

- **GIVEN** a focused terminal
- **WHEN** the user presses `leader .` and then Ctrl+`-`
- **THEN** the agent SHALL receive Ctrl+`-` and no size SHALL change

#### Scenario: Browser toggle chord is not taken

- **GIVEN** a Latin American layout, where Shift+`0` types `=`
- **WHEN** the user presses Ctrl+Shift+`0`
- **THEN** no size SHALL change

#### Scenario: Meta chords are not taken

- **GIVEN** a focused terminal and size 18
- **WHEN** the user presses Ctrl+Meta+`0` and Ctrl+Meta+`-`
- **THEN** the size SHALL stay 18

#### Scenario: Rebinding drops the default

- **GIVEN** `text-size-decrease` is rebound to Ctrl+Alt+J
- **WHEN** the user presses Ctrl+`-` in the terminal and then Ctrl+Alt+J
- **THEN** the first press SHALL reach the agent and the second SHALL shrink the text to 12

#### Scenario: Another binding wins on the same key

- **GIVEN** the user bound `toggle-sidebar` to Ctrl+`/`, on a Latin American layout
- **WHEN** the user presses Ctrl with the `-` key, which is that physical key
- **THEN** the bound action SHALL run and no size SHALL change

#### Scenario: Palette run uses the last zone

- **GIVEN** no full view or fullscreen terminal, the right panel had focus and the user opens the command palette
- **WHEN** the user runs `Increase Text Size`
- **THEN** the right panel text scale SHALL be 110

## MODIFIED Requirements

### Requirement: Keymap overrides migration
On startup after the restructure, `keymap_overrides` SHALL be cleaned in one pass:
- entries referencing removed shortcut ids (e.g. `focused-session-*`) SHALL be dropped;
- surviving overrides whose combo now collides (same signature, same namespace) with a NEW default binding SHALL also be dropped — under first-match-wins dispatch a pre-restructure override to e.g. `ctrl+shift+enter` or `ctrl+shift+o` (both free when it was validated) would otherwise silently shadow Ship / the Obsidian panel.

The user SHALL see a one-time notice in Settings → Keymap listing every dropped entry and why. Non-colliding overrides for surviving ids remain in effect over the new defaults. The default Ctrl+`0` of `text-size-reset` SHALL NOT drop an override: an override on that combo SHALL stay and SHALL win over the default.

#### Scenario: Stale override cleaned
- **WHEN** config contains an override for `focused-session-3` and the app starts after the restructure
- **THEN** the override is removed from config and the one-time notice mentions it

#### Scenario: Colliding override cleaned
- **WHEN** config contains `{"open-ide": "ctrl+shift+enter"}` (valid pre-restructure) and the app starts after the restructure
- **THEN** the override is dropped (it collides with the new Ship default), `open-ide` falls back to `leader e`, and the notice explains the collision

#### Scenario: An existing Ctrl+0 binding survives
- **GIVEN** config contains `{"toggle-sidebar": "ctrl+0"}`, saved before the text size actions existed
- **WHEN** the app starts and the user presses Ctrl+`0`
- **THEN** the override SHALL stay in config, no notice SHALL show, the sidebar SHALL toggle and no size SHALL change
