Linear: FRI-839

## Why

Toasts go unnoticed when they appear. Their border has the neutral colour of every other surface.

## Scope

- A toast has a border in the focus colour, as the active panel.
- A switch in Settings turns it off. It sits with the switches of the panel borders.

## Non-goals

- No change to the request card, to the place or to the duration of toasts.
- No colour per toast type.

## Decisions

- The user asked for the border and for the switch (2026-12-29).
- Default taken: the switch is on, because the user wants toasts to stand out.

## Capabilities

Modified: `toast-notifications` (one added requirement).

Ceremony: quick-fix.

## Risk

risk_tier: low — one stored boolean and one border colour.
