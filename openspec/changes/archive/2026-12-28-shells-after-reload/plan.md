# Plan: shells-after-reload

## Decisions

- **The backend list is the source of free shells.** Saving shell ids in the saved layout lost: a restart would need a flag to skip them.
- **The crash marker is a query parameter of the reload address.** A managed flag plus a command lost: it adds a command, a coverage row and state to clear. Its cost: each crash adds a history entry, so the interface stops the history buttons of the mouse.
- **Waiting shells live in a frontend atom.** A `list_aux_shells` call inside Open Shell Pane lost: it makes a synchronous action asynchronous.
- **Quake ids are saved with the tab definitions.** Listing live quake ids lost: a live id alone does not say which label it belongs to.
- **Ended shells are detected with `try_wait` on demand.** A flag set at PTY end-of-file lost: a background child can hold the PTY open.
- **Only the list retires ended shells.** Retiring also inside `spawn_aux_shell` lost: it can race a reservation that has no instance yet. A load-time list of every owner covers the quake ids.
- **Adopted panes go at the end, without focus.** Reusing `openShellPaneBeside` lost: it moves focus and reverses the order.

```mermaid
flowchart LR
  C[web process crash] --> L[load address with marker] --> R[session layout restore]
  R --> Q[list each session: retire ended quake shells] --> F[wait for config and pane row] --> S[list live free shells] --> P[panes up to capacity] --> W[rest waits] --> N[notice if marker]
  W -->|Open Shell Pane| P
```

## Verified codebase facts

- The crash hook calls `wv.reload()` and is Linux only (`src-tauri/src/lib.rs:899-915`). `url = "2"` is a dependency (`src-tauri/Cargo.toml:49`).
- Free shell ids come from `crypto.randomUUID()` (`src/stores/shortcuts.ts:499`, `src/lib/ctl/layoutHandlers.ts:238`), so a new pane cannot take a live id.
- `list_aux_shells` returns the ids in creation order and never checks the process (`src-tauri/src/pty.rs:2405-2417`, push at `:2324-2330`). Full ids are `free::<shellId>` (`src/lib/shellPane.ts:10-31`).
- `spawn_aux_shell` returns the id of a registered shell without any check (`src-tauri/src/pty.rs:2291-2301`). The reservation exists before the instance (`:2300`, `:1523-1527`), and `aux_shells` gets the id only after the spawn (`:2324-2330`).
- An ended shell stays registered until the interface kills it, and end-of-file checks only the term id (`src-tauri/src/pty.rs:1488-1508`).
- `kill_aux_shell` removes every entry of a shell (`src-tauri/src/pty.rs:2373-2402`). Lock order is `session_ptys` then `instances` (`:2038-2041`).
- `PtyInstance` owns the child (`src-tauri/src/pty.rs:54-70`). `terminal_attach` sends the full grid (`:3780-3809`).
- A pane with a known `shellId` attaches through `showShellInPane` (`src/components/terminal/terminalService.ts:548-572`).
- A removed shell pane kills its shell (`src/stores/panes.ts:37-48`). Adding panes kills nothing.
- A second `restoreLayoutOnce` call returns at once, while the first still reads (`src/stores/layoutPersistence.ts:169-182`). `StrictMode` runs effects twice in dev (`src/main.tsx:23`).
- Capacity follows `TERM_FONT.size`, which the config sets (`src/components/terminal/terminalService.ts:365-367`, `:599-605`). `configLoadedAtom` says it arrived (`src/stores/config.ts:56`).
- An exit in a session without seeded tabs saves an empty tab set today (`src/stores/quake.ts:64-82`, `:166-170`), and the seed then refuses (`:123-126`).
- The restore runs once, returns early in several cases and keeps shell panes (`src/stores/layoutPersistence.ts:128-195`, `src/lib/layoutPersistence.ts:70-85`). It is called at `src/components/layout/useSidebarController.ts:162`.
- `measurePaneCapacity` returns 1 while the pane row is absent (`src/components/terminal/paneRoom.ts:4-13`).
- The exit handler closes a pane only; a shell without a pane gets no kill (`src/stores/shellPanes.ts:12-18`).
- A toast with `duration: null` stays, and early toasts wait for the provider (`src/stores/toast.ts:15`, `:100-105`, `:130-139`).
- Quake tabs are saved without ids (`src/stores/quake.ts:39-49`) and seeded as `env-<i>` (`:128-133`). Ad hoc ids are `shell-<time>-<n>` (`:35-37`, `src/lib/tauri.ts:27-30`). So quake shells have the same problem today.
- A quake start of a live id types nothing (`src-tauri/src/pty.rs:2289-2295`). Seeding after a reload does not autorun (`src/components/terminal/TerminalPane.tsx:109-116`).
- `EnvShellDef` is stored as JSON in one column (`src-tauri/src/models.rs:114-123`, `src-tauri/src/db/sessions.rs:178-192`): no migration.
- Test literals of `EnvShellDef` exist in `src-tauri/src/db/mod.rs:1002`, `:1007`, `:1089` and `src-tauri/src/commands/workspaces_sessions_core_tests.rs:284`, `:289`. No open change locks them. An archived lock lists the second file (`openspec/changes/archive/2026-12-22-agent-control-sessions-layout/handoff/.red-tests:4`); it is inactive.
- The command list and `ctl/coverage.rs` do not change: no command is added (`src-tauri/src/ctl/coverage.rs:51-53`).

## Execution order

1. `src-tauri/src/models.rs`: `EnvShellDef.shell_id`, optional, default, not serialized when absent. Add `shell_id: None` to the test literals.
2. `src-tauri/src/pty.rs`: add `live_aux_shells(manager, session_id)`; `list_aux_shells` becomes `async` and calls it, because `instances` can be held during a blocking write. It copies the owner's ids, then locks `session_ptys` and `instances` once. An id with a PTY id but no instance is starting: keep it. An exited child: remove both entries in that same critical section. After the guards drop, remove its tracker, remove one occurrence of the id from `aux_shells` (a newer one stays), and drop the instance off the thread, with its `child_pid` cleared first: `try_wait` already released that PID, so the drop must not signal it. `spawn_aux_shell` and `kill_aux_shell` do not change.
3. Same file, reader end-of-file: `shell_exit_is_current(registered, eof_pty_id)` decides whether to emit `shell:exited`. A retired shell's id can start again while the old reader still runs.
4. New `src-tauri/src/ui_reload.rs`: `crash_reload_address(current) -> Option<String>` sets the query to `nergal-reload=crash`. `lib.rs` loads it with `load_uri`; without an address it keeps `reload()`. Gate it `cfg(any(target_os = "linux", test))`. Risk: the address with a query must still load the app and its IPC; the walk proves it.
5. `src/lib/paneLayout.ts`: `appendShellPanes(layout, shellIds, capacity)` returns the layout and the ids left over.
6. New `src/stores/shellReattach.ts`: `unplacedShellIdsAtom`; `reattachFreeShells(clock)`, once per load, with a test reset. Order: take the marker and clear it with `history.replaceState`; call `list_aux_shells` for each session of `workspacesAtom`; wait, at most 5 s, until `configLoadedAtom` is true and the pane row exists; list the free shells; with no further await, measure, append through `replaceLayoutAction` and set the atom; raise the toast (`id` `ui-reloaded`, type `info`, `duration` null). A failed or non-array list counts as empty. Reuse `waitUntil` as `waitForConfig` does (`src/components/terminal/terminalService.ts:1879-1884`).
7. `src/stores/layoutPersistence.ts` `restoreLayoutOnce`: keep the promise of the first call and return it to later calls; the test reset clears it. `useSidebarController.ts`: call the reattach after it, without delaying `workspacesHydratedAtom` (a hidden window throttles frames).
8. `src/stores/shortcuts.ts` `openShellPane`: use the first waiting id, remove it only when the pane opens. `src/stores/shellPanes.ts`: on exit of a waiting id, remove it and call `disposeShells`.
9. `src/stores/quake.ts` and the `EnvShellDef` type in `src/stores/workspace.ts`: save `shell_id` in `persistShells`; seed with `d.shell_id ?? env-<i>`. The `shell:exited` handler has two branches. A session without a key in `quakeShellsAtom`: call `kill_aux_shell` and change nothing else. A session with a key: keep the current `removeShell(..., true)` path.

Accepted edges:
- A reload during a shell start can miss that shell until the next reload. A crash loop repeats as today. The archive question lists the shells too, so it retires a quake shell that ended while a background job keeps its terminal open, also when the user cancels.
- A background child of an ended shell can survive the retire, as after a shell exit today.
- A retired shell reports no exit. A pane that still showed it stays until the user closes it.
- `session.set-env-shells` saves tabs without ids (`src-tauri/src/ctl/commands/session_ops.rs:402-410`). After a reload, `env-<position>` can then attach a tab to another tab's shell, or leave a live quake shell without a tab.
