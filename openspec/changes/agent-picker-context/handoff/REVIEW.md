---
type: review
feature: agent-picker-context
reviewer: adversarial
reviewed_at: 2026-12-26T08:16:00-03:00
verdict: FAIL
---

# Review — agent-picker-context

## Diff scope

- Files changed: 12 tracked (+252 / -199) and 14 untracked (about 1,400 lines, mostly tests).
- Method: full reading of the source diff and of the paths it feeds, plus a throwaway vitest probe kept outside the repo (6 cases on the real `Sidebar` and picker in happy-dom). No cargo run, no run in WebKitGTK, and the project suites were not run again.

## Pass 1 — Bugs

- [Important] `src/components/linear/LinearIssueChipInput.tsx:36` — The picked issue is removed from the matches after they are ranked, so typing the exact identifier of the issue that is already picked makes `Enter` replace it with a different issue. This breaks "an exact identifier match SHALL be listed first and highlighted". Input, reproduced: with the issues FRI-129, FRI-120 and FRI-12, pick FRI-12, type `fri-12` again and press `Enter`. The list shows only FRI-129 and FRI-120, and the chip changes to FRI-129. The session would then start bound to the wrong issue. → Keep the picked issue in the results (picking it again changes nothing), or let an exact match on the picked issue stop the pick. plan-covered: no
- [Nit] `src/components/session/AgentPickerModal.tsx:725` — The add-shell button does not make its own row current when it takes the focus or a click, so a current context row keeps the keyboard. Reproduced: from an empty "Notes to pin", `Shift+Tab` focuses "Add environment shell" and `Enter` creates the session instead of adding a shell. With "Linear issue" current, a click on that button adds the shell but leaves the focus in the issue search, so the command the user types next goes there. The missing handler is older than this change (the startup input reaches it the same way), but the context rows add a common route to it. → Set the add row as current on focus, and move to the new shell row on click.
- [Nit] `src/components/ui/ChipSearchInput.tsx:55` — `Enter` is not checked for IME composition. Reproduced: with `fri` typed, a composing `Enter` (keyCode 229) picks FRI-129. The project already has this rule in `src/components/terminal/findBarEvent.ts:25`. → Let composing keys through without picking or creating.
- [Nit] `src/components/ui/ChipSearchInput.tsx:115` — After the field loses the focus and gets it back, its text stays but the list never reopens until the text changes, and `Enter` does nothing with no hint. Reproduced: type `fri-12`, click the notes search, click back: there are 0 options and `Enter` is ignored. The window losing focus should take the same path, for example when the user leaves to look up an issue. → Open the list again on focus when there is text.
- [Nit] `src-tauri/src/obsidian/pinned_notes_watcher.rs:177` — Reading the pins, comparing and replacing the watcher are not one step, and the new hook runs this from concurrent agent-control creations. If two sessions with default pins are created in parallel, the call that read the older pin list can install its watcher last. The other session then gets no offers until the next pin, unpin or creation. This comes from reading the code and was not reproduced. → Hold one refresh lock across the database read and the replacement.

## Pass 2 — Security

No finding.

- `pin_vault_note` refuses a path outside the vault when it is stored (`src-tauri/src/commands/obsidian.rs:411`). Default pins are stored without that check, but `assemble_context` checks every path again when it reads it, and injects nothing when no vault is configured (`src-tauri/src/obsidian/pinned_notes.rs:38-51`).
- Note and issue text reaches the agent only through `concat_context_blocks`, which fences each source and neutralizes fence markers. Codex receives it through the existing private prompt file.
- Titles and error texts are rendered as React text, never as HTML.

## Pass 3 — Compliance (vs specs, plan, project conventions)

- [Important] `src/components/settings/SettingsPanel.tsx:781` — The settings copy says default pins are "Auto-pinned into every **new** session in this workspace" and "seeded into the agent's system prompt at spawn". This change makes default pins work, and both statements are wrong for paths the proposal itself names. Input 1: a workspace with one default pin and a new Codex session. The note goes in as the first prompt and starts a turn by itself (`src-tauri/src/agents/codex/adapter.rs:407`), which the user is never told and which uses their quota. Input 2: a session spawned from a Linear issue in that workspace stores no default pins (`src-tauri/src/linear/mod.rs:685`). → State the Codex first turn and limit "every new session" to the paths that apply the pins. plan-covered: no
- [Nit] `src/components/ui/ChipSearchInput.tsx:107` — The combobox has no `aria-activedescendant` and its options have no ids, so a screen reader is not told which result `Enter` will pick. The settings search also has no accessible name: `SettingsPanel.tsx:773` points its label at an id that no element has, and does not pass the new `label` prop. → Add option ids and the active descendant, and pass `label="Default pinned notes"`.

### Requirements without an implementing path

None. Every requirement of both delta specs has one:

- [x] Default pins are stored with the session — `src-tauri/src/db/sessions.rs:7-52`; both creation cores pass them (`workspaces_sessions.rs:252`, `branches.rs:261`).
- [x] The watch follows new sessions and offers go only to running ones — `workspaces_sessions.rs:333`, `branches.rs:314`, `pinned_notes_watcher.rs:128`, `src/stores/obsidian.ts:173`.
- [x] The picker is the launch-options surface — `AgentPickerModal.tsx:300-340`; the add-shell nit above is a gap in it.
- [x] The picker offers session context — `AgentPickerModal.tsx:120-123`, `:161-173`, `:742`.
- [x] Keyboard order — `AgentPickerModal.tsx:124-128`, `:221-233`, `SessionContextRows.tsx:36`.
- [.] The user picks notes and one issue — `ChipSearchInput.tsx`, `VaultNoteChipInput.tsx:58`, `LinearIssueChipInput.tsx:13`; the exact-identifier rule fails in the first Important finding.
- [x] Picked context is stored before the agent starts — `src/stores/sessionContext.ts:18`, awaited at `useSidebarController.ts:268`.

### Default pins by creation path

| Path | Default pins now |
|---|---|
| Sidebar, with or without an installed agent | Stored, watched and injected at launch |
| Deep link, agent control `session.create` | Same, through `create_session_core` |
| Open a branch (app and agent control) | Same, through `open_branch_session_core` |
| Linear or ClickUp issue spawn, agent worktree request | Not stored, a declared non-goal |
| Resume, restore at startup | Row not rewritten; Claude Code reads its stored pins again, Codex drops launch context on resume |

### Checked with no finding

- No path injects a note twice: the launch reads only the stored row, and the picks use the store-only commands, with no live re-injection.
- Both cores release the database lock before the hook runs.
- The refresh returns early when no path or session changed. Otherwise it watches each distinct folder once, without recursion.
- A deleted session stays in the watch until the next rebuild, but the live filter hides its offers.
- A failed pin or bind keeps the session, continues with the other picks and raises one notice.
- While a slow pin is pending, the session is not opened and nothing on screen shows progress.
- The picker keeps its own workspace id, so a workspace switch cannot redirect the picks.
- The settings list closes at once on blur. The list prevents the default mouse-down action, so a click on a result should still pick it; confirm it in the WebKitGTK walk (task 10.8).

## Harness entropy check

- Speculative abstractions? No; `ChipSearchInput` has two users. · WHAT-comments? None worth reporting. · New deps? No.
- All files in the `.red-tests` lists of the open changes match their recorded hashes. `src/stores/pinnedNoteToasts.test.ts` is also locked by the archived change `2026-12-22-base-ui-toasts`, whose hash list I did not compare.
- Tasks 10.1 to 10.8 (full suites and the WebKitGTK walk) are still open.

## Verdict

FAIL — 2 Important and 5 Nits. Storage, ordering, failure handling and the injection guards hold up. Typing the identifier of the already picked issue silently swaps it for another one, and the settings copy describes a behavior that this change makes untrue for Codex and for issue spawns. Both fixes are small.
