Linear: FRI-759, FRI-758

## Why

`nergal ctl` is silent while its confirmation dialog waits. A shell timeout kills it, and the next call answers `confirmation_cooldown` with no cause. `palette.set` and `quake.set` open a surface without keyboard focus, and their result does not say so.

## Scope

- The CLI prints one stderr line when the daemon reports an open dialog, with the time left.
- The `confirmation_cooldown` message states what happened to the last dialog and the seconds left.
- The result of `palette.set` and `quake.set` carries `note` when the call opens the surface.
- The command help, the `nergal` skill and the docs describe both behaviours.

## Non-goals

- Changing who gets keyboard focus.
- Countdown updates after the first line.
- Any change to stdout, exit codes, reason codes or cooldown lengths.
- A `note` on `settings.open`, `panel.open` or `zen.set`.

## Decisions

- Opening through ctl does not take keyboard focus: an agent must not steal it while the user types. The command says so in its result, and it is documented.

## Capabilities

- Modified: `agent-control` (`openspec/specs/agent-control/spec.md`). The delta only adds requirements.

## Risk

Ceremony: quick-fix.

risk_tier: medium — the change adds a frame to the local socket protocol on the confirmation path. A wrong version check would break `nergal ctl` after an install. It grants nothing new and adds no lock; the cooldown stores one more value under the existing lock.
