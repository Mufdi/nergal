## Context

This change keeps its design in `proposal.md` and `implementation.md`. This file only records the checks accepted without a walk.

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- Clicking a workspace header to expand or collapse it keeps the strip and does not move the list: edge case outside daily use.
- Pressing `←` or `→` on a workspace row keeps the strip showing: edge case outside daily use.
- Narrowing the sidebar below 240 px hides the Tasks header chips while the buttons stay: the rule is a CSS container query with no test, and the user asked not to walk edge cases.
