Linear: FRI-775

## Why

A `nergal ctl` read that passes its deadline leaves its `git` or `gh` process running. The process holds a slot of the read pool until it ends by itself (FRI-775, was FRI-703).

## Scope

- Each `git` or `gh` process of the ctl read pool runs in its own process group. This includes the read steps of write commands.
- The read kills that group when its deadline passes, and the slot is free again.
- A read starts no further `git` or `gh` process after its deadline.
- A `git status` of a read takes no optional lock.

## Non-goals

- The `git` and `gh` calls of the window keep their behaviour.
- The effect of a command that changes state is not killed.
- Other work of a read (files, database, `rg`, port listing, keyring) gets no deadline of its own.
- Windows keeps the current behaviour.

## Decisions

- Each ctl read process has its own process group, so the kill reaches its children.
- The change applies to agent control only, because the window shares the same spawn code.
- The code is `cfg(unix)` with a stub, so the Windows and macOS checks compile.
- `ctl/commands/blocking_tests.rs` may change. The plan needs no change to it.

## Capabilities

- Modified: `agent-control` (three added requirements).

## Risk

risk_tier: critical — the change sends signals to process groups. A wrong target or a killed write loses the user's data or work.
