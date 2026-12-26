## 1. Ended shells and saved ids (Rust)

- [x] 1.1 Test (Red): "The live list drops an ended shell", "A starting shell is left alone", "Only the current terminal reports an exit"
- [x] 1.2 Test (Red): "The stored tab keeps the id"
- [x] 1.3 Add `EnvShellDef.shell_id` (plan step 1)
- [x] 1.4 Add `live_aux_shells` and wire `list_aux_shells` (plan step 2)
- [x] 1.5 Add `shell_exit_is_current` and use it at end-of-file (plan step 3)

## 2. Crash marker

- [x] 2.1 Test (Red): "Each crash marks the address once"
- [x] 2.2 Add `ui_reload.rs` and use it in the crash hook (plan step 4)

## 3. Panes after a reload

- [x] 3.1 Test (Red): "A reload gives each live shell a pane", "Shells come back with no saved session pane", "Shells that do not fit wait"
- [x] 3.2 Test (Red): "A shell already in a pane is not added twice", "A restart restores no shell"
- [x] 3.3 Test (Red): "A late config sets the capacity", "The reattach waits for the restore"
- [x] 3.4 Test (Red): "Alt+} opens a shell pane beside the focused pane", "The shell pane never saves", "Several shell panes coexist", "No room refuses the shell pane" (modified requirement; the existing tests stay green, no new test)
- [x] 3.5 Add `appendShellPanes`, `shellReattach.ts`, the restore promise and the call after the restore (plan steps 5-7)

## 4. Waiting shells

- [x] 4.1 Test (Red): "Alt+} shows the oldest waiting shell", "No room keeps the shell waiting", "A waiting shell that exits is killed"
- [x] 4.2 Use waiting shells in `openShellPane` and in the exit handler (plan step 8)

## 5. Notice

- [x] 5.1 Test (Red): "A crash reload shows the notice", "The notice counts two waiting shells", "The notice counts one waiting shell"
- [x] 5.2 Test (Red): "A load without a crash shows no notice", "The notice shows once"
- [x] 5.3 Raise the notice in `shellReattach.ts` (plan step 6)

## 6. Quake tabs

- [x] 6.1 Test (Red): "A saved tab keeps its shell id", "A reload reuses the saved ids"
- [x] 6.2 Test (Red): "A load retires ended quake shells", "An exit before the seed keeps the saved tabs"
- [x] 6.3 Save and seed `shell_id`, and keep unseeded tabs on exit (plan step 9)

## 7. Verification

- [x] 7.1 `cargo clippy -- -D warnings`, `cargo test` with `GIT_CONFIG_GLOBAL=/dev/null`, `cargo fmt --check` (through the batch cargo wrapper)
- [x] 7.2 `npx tsc --noEmit` and `npx vitest run`
- [x] 7.3 Walk, isolated profile: two free shells with a running counter and one quake ad hoc shell; kill the main window's web process of that instance only; both panes and the quake tab show the same processes, and the notice appears
- [x] 7.4 Walk: narrow the window so one shell does not fit; repeat; the notice counts it and Open Shell Pane shows it after a pane closes
- [x] 7.5 Walk: restart the app; no free shell returns and no notice shows

## 8. Review round 1

- [x] 8.1 Test (Red): "The notice follows the waiting shells"
- [x] 8.2 Raise the open notice again when a waiting shell gets a pane or ends
- [x] 8.3 Read the layout after the capacity in the agent commands that add a pane, and skip the terminal locks for a session without shells
- [x] 8.4 Test (Red): "The mouse Back button never leaves the interface"
- [x] 8.5 Stop the default action of the mouse history buttons: the marked address adds a history entry
