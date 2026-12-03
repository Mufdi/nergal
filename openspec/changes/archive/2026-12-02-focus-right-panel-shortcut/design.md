## Context

This change keeps its design in `proposal.md` and `implementation.md`. This file only records the checks accepted without a walk.

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- The hint under the `focus-panel` row in Settings, Keymap: static copy with no test. Accepted because a wrong or missing hint does not affect the binding.
