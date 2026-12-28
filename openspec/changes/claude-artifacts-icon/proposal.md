Linear: FRI-800

## Why

The user did not find the button of the Claude artifacts panel. It uses the generic icon of a window, and its tooltip says only "Artifacts".

## Scope

- The panel uses the Claude mark in the top bar, the panel tab and the empty state.
- The button and its tooltip say "Claude Artifacts".

## Non-goals

- The palette action, the panel title and the onboarding item keep their names.
- No other panel changes its icon.

## Decisions

- The icon is the Claude mark in the text colour, like the Linear, ClickUp and Obsidian buttons. A window with a small mark inside was discarded: at 14 px it reads as the old window.
- Audit of the right panels: every panel type has a button and a different icon, except four types that are not panels of their own. `transcript` opens from an ended session. `clickup-task`, `linear-issue` and `linear-vault-issue` are detail tabs that open from their panel.

## Capabilities

Modified: `claude-artifacts-panel` (requirement "The panel is reachable and keyboard driven").

Ceremony: quick-fix.

## Risk

risk_tier: low — an icon and a label. No behaviour, input or stored field changes. The words `open the link` belong to requirement text that is copied without changes.
