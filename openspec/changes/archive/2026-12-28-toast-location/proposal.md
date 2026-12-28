Linear: FRI-772

## Why

Toasts and agent requests appear in a fixed corner. The request card covers toasts, and a dialog covers them too (FRI-715).

## Scope

- One setting chooses the corner for toasts and the request card. The default is bottom right.
- A second setting chooses the corner while a browser page is visible. The default is bottom left.
- Toasts and the card share the corner in one stack and never cover each other.
- Toasts show above dialogs. A click on a toast does not close the dialog under it.
- Both settings are in Settings, Notifications, and in agent control.

## Non-goals

- Keyboard access to toasts while a modal dialog is open. F6 stays blocked there.
- Moving the notices automatically away from a docked or floating browser page.
- Separate corners for toasts and the card.

## Decisions

- One setting covers toasts and the request card, with the four window corners; default bottom right (user).
- A second setting applies while a browser page is visible; default bottom left, because a native page covers anything over it (user).
- Both share the corner, stacked, and never cover each other (user).
- Toasts go above dialogs, and a click on a toast does not close the dialog (user).

## Capabilities

- Modified: `toast-notifications`. New requirements for the corner settings, the shared stack and dialogs. The browser-page requirement follows the setting.
- Modified: `live-preview-browser`. "React overlays hide the page" names the fixed corners.

## Risk

risk_tier: medium — An agent can change the corner without confirmation, and a bad choice can put the request card under a browser page. Nothing is approved or run by it, and the setting undoes it. No auth, secrets, migration or data loss.
