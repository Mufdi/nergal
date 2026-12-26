Linear: FRI-756

## Why

The user cannot change the size of the text in the terminal or in the right panel. Both sizes are fixed in the app.

## Scope

- Ctrl and `+`, Ctrl and `-`, and Ctrl and `0` grow, shrink and reset the text of the focused surface.
- The terminal size applies to every terminal: sessions, shell panes and quake.
- The right panel size applies to every panel view, its floating detail cards and its full views.
- Settings > Appearance shows both sizes. Both are saved and survive a restart.
- The terminal measures its cells again and resizes the PTY.
- `docs/shortcuts.md` records that Ctrl+`-` now shadows the agent, and why that is accepted.

## Non-goals

- The content of a native browser page or of an iframe page. It is a website, with its own layout and zoom. A separate page zoom is a different feature.
- The sidebar, top bar, status bar, Settings, command palette, scratchpad, quick capture and activity drawer.
- Dialogs, menus, tooltips and suggestion lists that float over the window.
- Icons, spacing and control heights. Only text changes size.
- Mouse wheel zoom.

## Decisions

- Ctrl+`+`, Ctrl+`-` and Ctrl+`0` act on the focused panel. The terminal size and the right panel size are independent. (user)
- Both sizes are also in Settings > Appearance, are saved and survive a restart. (user)
- Shadowing Ctrl+`-` in the terminal is accepted. Ctrl+Shift+`-` must keep reaching the agent, where it is undo. `leader .` then Ctrl+`-` must still send Ctrl+`-` to the agent. (user)

## Capabilities

### New Capabilities

- `text-size`: the two text sizes, their limits, their persistence and what they apply to.

### Modified Capabilities

- `keyboard-shortcuts`: adds the three text size actions and their key matching. Modifies "Keymap overrides migration" so an existing Ctrl+`0` binding stays.

`reading-mode`, `terminal-wezterm`, `config-persistence` and `agent-control` keep their requirements. The new scenarios that touch them live in `text-size`.

## Risk

risk_tier: low — The change adds two display numbers to the frontend config, with defaults. It adds no schema migration, no new lock, no new process or file access, and no untrusted input. An agent can set the two numbers only inside fixed limits.
