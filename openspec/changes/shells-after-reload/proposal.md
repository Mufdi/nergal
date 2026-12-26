Linear: FRI-783

## Why

The app reloads its interface after the main window's web process crashes. Free shells then keep running without a pane, out of the user's reach.

## Scope

- After a reload, each live free shell gets a pane again, with its content and process.
- Shells that do not fit wait. Open Shell Pane shows them before it starts a new shell.
- A shell whose process ended never comes back. Listing shells retires it.
- After a crash reload, a notice tells the user.
- Quake shells reattach to their own tabs after a reload.

## Non-goals

- The cause of the WebKit crash.
- Restore of shells after a full app restart.
- Pane order, pane widths, quake open state and the active quake tab after a reload.
- Agent control: `pane.open-shell` still starts a new shell, and `layout.get` does not list the waiting shells.

## Decisions

- Every live free shell must be reachable after a reload: no shell stays alive out of reach.
- A full restart restores no free shell.
- The user learns that the interface reloaded because of a failure.
- Quake shells with the same problem are fixed in this change.

## Capabilities

- Modified: `session-panes` (adds requirements and modifies "Plain shell pane").
- Modified: `quake-terminal` (adds one requirement, with an exception to "Shell exit retires its tab").

## Risk

risk_tier: critical — listing shells now removes ended shells from PTY state that threads share. It drops their PTY without a signal, because their process already ended. Only an exited shell with the same registered PTY is removed. No new lock, command or schema migration. The crash marker only triggers a notice.
