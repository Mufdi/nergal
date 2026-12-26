## 1. Guide skill and agent control

- [x] 1.1 Test (Red): "The guide installs while agent control is off", "A user file is left alone", "Settings opens on Getting started"
- [x] 1.2 Generalize the skill sync, add the guide text, the command with its ledger entry and the section id (plan, steps 1 to 3)

## 2. Checklist

- [x] 2.1 Test (Red): "The section lists every feature with its shortcut", "A remap shows in the checklist", "Free mode states what runs without asking"
- [x] 2.2 Add the catalog, the key renderer and the Settings section (plan, steps 4 and 8)

## 3. Stored progress and switches

- [x] 3.1 Test (Red): "A manual mark is kept after a restart", "Damaged progress reads as empty"
- [x] 3.2 Test (Red): "A switch that is on marks its item and locks the checkbox", "Free mode does not count while agent control is off"
- [x] 3.3 Add the progress store and the checkboxes (plan, steps 4 and 8)

## 4. Marked by use

- [x] 4.1 Test (Red): "A used shortcut marks the item", "A top bar button marks the item", "An agent action marks nothing" (include `ui.action id=ship-session`)
- [x] 4.2 Test (Red): "A shortcut that cannot reach its feature marks nothing", "Only the leader press marks the leader key", "Shipping from the Git panel marks Ship"
- [x] 4.3 Make the handlers report a miss and record use at each site (plan, steps 5 and 6)

## 5. Try it

- [x] 5.1 Test (Red): "Try opens the panel", "Try on agent control goes to the setting"
- [x] 5.2 Test (Red): "Try on an unconfigured integration goes to its setting", "Try without a session is disabled"
- [x] 5.3 Test (Red): "Try keeps an open Quake terminal open", "Try focuses an open Scratchpad", "A key pressed right after Try on the leader key is kept"
- [x] 5.4 Add the after-close runner and the Try targets (plan, steps 9 and 10)

## 6. How it opens

- [x] 6.1 Test (Red): "Offered after the setup wizard", "Offered only once", "The palette opens it"
- [x] 6.2 Add the registry entry with its two ledger rows, and the offer in the wizard (plan, steps 7 and 12)

## 7. Ask the agent

- [x] 7.1 Test (Red): "Asking the agent fills the prompt and does not send", "A Codex session gets the Codex skill path", "No session disables the ask button"
- [x] 7.2 Test (Red): "A binding with unknown text shows as unbound", "A leader with unknown text makes its shortcuts unbound", "The pasted line holds no control character"
- [x] 7.3 Test (Red): "A failed install pastes nothing", "Asking from the palette leaves the keyboard in the session terminal", "Asking from a Zen view shows the terminal"
- [x] 7.4 Add the button, the pasted line and the focus return (plan, step 11)

## 8. Unchanged behaviour in the modified requirement

- [x] 8.1 Test (Red): "Layout snapshot", "Idempotent layout set", "Sidebar opens", "Split needs room", "Close refuses a shell pane", "Close a shell pane asks", "Focus a pane by direction", "Panel open does not toggle", "Panel open expands a collapsed panel", "Unknown view", "Dirty tab is protected", "Discarding a dirty tab asks", "Open and reopen a tab", "Quake shell lifecycle", "Closing a quake shell asks", "Zen without a target", "Settings opens on a section", "Unknown Settings section", "Palette", "Window not ready". Copied unchanged with the requirement; no new test, the existing suite stays green

## 9. Review fixes

- [x] 9.1 Test (Red): "Escape after Try on the leader key leaves the keyboard in the terminal", "A double click asks once", "A failed paste says what is missing"
- [x] 9.2 Test (Red): "Items name every setting they need", "Opening a tab beside the current one marks Split panes"
- [x] 9.3 Fix the review findings (plan, step 13)

## 10. Verification

- [x] 10.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check` (in this batch, through the worktree cargo wrapper)
- [x] 10.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 10.3 Walk W1: with the isolated profile, skip the wizard: Getting started opens, has focus, Esc closes it, a relaunch does not reopen it. After a later Esc from Settings the focus returns to where it was
- [ ] 10.4 Walk W2: keyboard only, reach every row, "Try it" and `Done`; the list scrolls in a short window
- [ ] 10.5 Walk W3: "Try it" on Command palette, Leader key (press a letter at once), Git, Scratchpad and Quake shows each one with the keyboard on it
- [ ] 10.6 Walk W4: open Getting started from the command palette and ask a Claude Code session: the line waits in the prompt, Enter sends it without a click, and the agent reads the file and teaches
