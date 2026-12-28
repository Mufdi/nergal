# Plan: feature-onboarding

## Decisions

1. **One surface: a Settings section.** `Getting started` (id `getting-started`) is the first section of the `About` category. Alternative: a new dialog, a second surface with its own focus and keys.
2. **Progress lives in `localStorage`** (`nergal:onboarding`, `{done: string[], offered: boolean}`). Alternative: a config field. It needs Rust changes, and `save_config` would also write unsaved Settings drafts.
3. **Use is recorded at the user's gesture.** A handler returns `false` when it did not reach the feature; the dispatcher, the palette and the top bar mark otherwise. Agents call handlers without marking. Alternative: watch panel atoms. Agent commands and layout restore would mark items.
4. **Manual mark only where no gesture exists:** Worktree sessions. The new session picker makes no worktree; an agent request or an issue does.
5. **One key renderer, by allowlist.** It lowercases the binding first, as the app does. A binding equal to the registry default is rendered as written there. Any other must be an optional `leader `, modifiers from `ctrl|shift|alt` and one token of `KEY_TO_CODE`, else `unbound`. For a chord, the effective `leader` binding goes through the same check before it is put in; an `unbound` leader makes the whole chord `unbound`. Do not copy the palette, which formats the raw leader (`src/components/command/CommandPalette.tsx:158`). Alternative: `canonicalKeys`. It drops unknown middle tokens silently and cannot read `ctrl+}`.
6. **A stored override with an unknown token renders `unbound`, not the default.** The app does not ignore it: it replaces the default, and binds the last key or nothing. Locked ids ignore overrides, so they resolve to the default.
7. **The pasted line carries the dynamic data; the skill file is fixed text.** Alternative: the frontend writes the generated skill. It would let the webview write any instruction into the agent's skills.
8. **Paste without submit, on one line.** `terminal_paste` types newlines as Enter when the app has no bracketed paste. Alternative: submit it. A shell or a busy agent would run it.
9. **The agent is told to read the file by path.** Alternative: `/nergal-guide`. A running session may not list a skill installed now.
10. **A second skill, not a section of `nergal`.** That skill exists only while agent control is on. The guide is installed on the user's click and then stays.
11. **The palette action is a normal registry entry** with `keys: ""`. The registry has no dynamic sources, so the ledger needs its rows.
12. **Actions after Settings wait for the dialog to leave the DOM.** A fixed frame loses to the 100 ms exit animation, and the dispatcher cancels a pending leader while dialog content is mounted.

## Verified codebase facts

- Skill install: marker, never replacing an unmanaged file (`src-tauri/src/agent_skill.rs:3`, `src-tauri/src/agent_skill.rs:78`); targets honor `CLAUDE_CONFIG_DIR` (`src-tauri/src/agent_skill.rs:70`); the `nergal` skill follows the agent control switch (`src-tauri/src/lib.rs:1006`, `src-tauri/src/commands/ctl_api.rs:90`).
- `terminal_paste(sessionId, text)` pastes without submit (`src-tauri/src/pty.rs:2965`); without bracketed paste a newline becomes `\r` (`src-tauri/src/pty.rs:3058-3063`).
- Key parsing checks only the last token and uses `includes` for modifiers (`src/lib/keymap.ts:70-83`). `formatKeyParts` upper-cases unknown parts (`src/lib/keymap.ts:146-166`). `KEY_TO_CODE` has no `}` (`src/lib/keymap.ts:7-34`); the quake and shell pane defaults use it (`src/stores/shortcuts.ts:621`, `src/stores/shortcuts.ts:624`) with dedicated handlers (`src/hooks/useKeyboardShortcuts.ts:292-306`). An override replaces the default (`src/stores/shortcuts.ts:1041-1047`); startup cleanup keeps malformed ones (`src/lib/keymapMigration.ts:36-50`).
- Every Tauri command needs a ledger entry (`src-tauri/src/ctl/coverage.rs:12`). Every shortcut id needs one in `SHORTCUT_ACTIONS` (`src-tauri/src/ctl/coverage.rs:841`) and one row in `ACTIONS` (`src-tauri/src/ctl/commands/ui_actions.rs:49`); the counts must match (`src-tauri/src/ctl/commands/ui_actions_tests.rs:50`).
- `settings.open` accepts only `SETTINGS_SECTIONS`, an array of 11 (`src-tauri/src/ctl/registry_args.rs:22-34`).
- `check_respond_origin` limits a command to the app's own webview (`src-tauri/src/ctl/bridge.rs:217`).
- Dispatcher sites: chord (`src/hooks/useKeyboardShortcuts.ts:134`), palette key (`src/hooks/useKeyboardShortcuts.ts:183`), quake (`src/hooks/useKeyboardShortcuts.ts:298`), shell pane (`src/hooks/useKeyboardShortcuts.ts:305`), leader activation (`src/hooks/useKeyboardShortcuts.ts:340`), other actions (`src/hooks/useKeyboardShortcuts.ts:378`). The palette runs handlers at `src/components/command/CommandPalette.tsx:75` and `src/components/command/CommandPalette.tsx:177`. A pending leader is cancelled while dialog content exists (`src/hooks/useKeyboardShortcuts.ts:80-83`).
- Ship: the dispatcher leaves Ctrl+Shift+Enter in the commit box to the panel (`src/hooks/useKeyboardShortcuts.ts:359`); the box and the panel button both call `handleShip` (`src/components/git/chips/FilesChip.tsx:145`). The shortcut handler opens the dialog after an async check (`src/stores/shortcuts.ts:920-951`); agents may run it (`src-tauri/src/ctl/commands/ui_actions.rs:547-553`).
- Early exits with a notice: quake without a session (`src/stores/shortcuts.ts:335-345`), Obsidian, ClickUp, Linear, Cross-session (`src/stores/shortcuts.ts:690-756`), no tab or no room for panes (`src/stores/shortcuts.ts:468-483`).
- Top bar: panel buttons call `handleOpenPanel` (`src/components/layout/TopBar.tsx:342`); ship (`src/components/layout/TopBar.tsx:793`), quake (`src/components/layout/TopBar.tsx:843`) and shell pane (`src/components/layout/TopBar.tsx:865`) have their own.
- Agents reach handlers through `runUiAction` (`src/lib/ctl/uiAction.ts:55`), which sets `isAgentInitiated` only while the handler runs (`src/stores/shortcuts.ts:219-226`).
- Try targets: `openPanel` does not toggle (`src/stores/shortcuts.ts:186`); `toggleQuake` closes a focused open shell (`src/stores/shortcuts.ts:354-359`); `openShellPane` always adds a pane (`src/stores/shortcuts.ts:479`); `togglePalette` toggles (`src/stores/shortcuts.ts:91`); `startLeaderPending` (`src/stores/leader.ts:52`); the Scratchpad focuses only when it just opened (`src/components/scratchpad/ScratchpadPanel.tsx:68-73`), by `scratchpadFocusSignalAtom` (`src/stores/scratchpad.ts:72`).
- Without a session the Git panel shows `No active session` (`src/components/layout/RightPanel.tsx:564`).
- Hidden panels: `visiblePanelButtonTypes` (`src/components/layout/topBarPanels.ts:26`), with the flags the top bar builds (`src/components/layout/TopBar.tsx:244-261`).
- `DialogContent` passes props such as `finalFocus` to the popup (`src/components/ui/dialog.tsx:42-54`). `waitUntil` polls by frame (`src/components/terminal/waitUntil.ts:6`). `focusPaneByKeyAction` focuses a session's pane (`src/stores/panes.ts:77`).
- Free mode: only `agent-control.set` always asks (`src-tauri/src/ctl/authorize.rs:74-75`), plus the browser grant (`src-tauri/src/ctl/precheck.rs:557`). `file.write`, `branch.delete`, `pr.merge` and `plan.approve` are destructive (`src-tauri/src/ctl/commands/git_files/rows.rs:730`, `:329`, `:418`, `:532`), as are several settings (`src-tauri/src/ctl/commands/settable.rs:155-157`). Free mode counts only with agent control on (`src-tauri/src/config.rs:277-279`).
- Effective keys: `resolvedShortcutsAtom` (`src/stores/shortcuts.ts:1049`), `Kbd` (`src/components/ui/kbd.tsx:77`).
- Settings sections: ids (`src/components/settings/SettingsPanel.tsx:2169`), categories (`src/components/settings/SettingsPanel.tsx:2178`), search words (`src/components/settings/SettingsPanel.tsx:2218`), dialog (`src/components/settings/SettingsPanel.tsx:3405`), render (`src/components/settings/SettingsPanel.tsx:3635`). A section request opens one (`src/stores/config.ts:14`); agents open Settings without focus (`src/stores/config.ts:9`).
- The wizard closes on skip and on success (`src/components/setup/HooksSetupDialog.tsx:59`, `src/components/setup/HooksSetupDialog.tsx:71`).

## Item catalog

`panel X / S` opens panel X, or the Settings section S when the panel is hidden (no session needed for S). `Keys` is the shortcut shown and pasted. Every `panel` item is also marked by its top bar button. `Session` says whether opening it needs one.

| Title | What it is for / how to use it | Keys | Marked by | Try | Session |
|---|---|---|---|---|---|
| Command palette | Find and run any action. Open it and type part of a name. | `command-palette` | same | open palette | no |
| Leader key | Reach most features in two presses. Press it, wait to see the menu, press a letter. | `leader` | leader press | start leader | no |
| Worktree sessions | Run an agent on its own branch and folder. In Settings, MCP, expose the session directory and turn on agent-spawned worktree sessions, then ask your agent for one; or start one from a Linear issue. | none | hand only | `mcp` | no |
| Split panes | See sessions or a shell side by side. | `open-tab-in-pane` | `open-tab-in-pane`, `open-shell-pane` | new shell pane | yes |
| Quake terminal | A drop-down shell for quick commands. | `toggle-quake` | same | show quake | yes |
| Scratchpad | Keep notes that are not part of the repository. | `toggle-scratchpad` | same | show and focus it | no |
| Plans | Read, annotate and approve the agent's plans. | `open-plan` | same | panel plan; hidden: disabled, `This session's agent has no plans` | yes |
| Files | See the files this session changed. | `open-files` | same | panel file | yes |
| Diff | Review changes line by line. | `open-diff` | same | panel diff | yes |
| Spec | Read OpenSpec changes and specs. | `open-spec` | same | panel spec | yes |
| Git | Stage, commit, push and resolve conflicts. | `open-git` | same | panel git | yes |
| Browser | Preview your app and pick elements; an agent may drive it when you allow it. | `open-browser` | same | panel browser | yes |
| Artifacts (added at the merge of FRI-776) | Find the pages Claude published in this conversation. | none | `open-artifacts` | panel artifacts | yes |
| Obsidian | Bring vault notes into a session, capture and search. | `open-obsidian-finder` | plus `obsidian-quick-capture`, `obsidian-vault-search` | panel obsidiannote / `obsidian` | yes |
| ClickUp | Work on ClickUp tasks from a session. | `open-clickup` | same | panel clickup / `clickup` | yes |
| Linear | Work on Linear issues from a session. | `open-linear` | same | panel linear / `linear` | yes |
| Cross-session | Read the messages between your agents' sessions. | `open-crosssession` | same | panel crosssession / `mcp` | yes |
| Agent activity | See every call agents made to Nergal. | `open-agent-activity` | same | panel agentactivity / `mcp` | yes |
| Ship | Commit, push and open a pull request in one step. | `ship-session` | same, plus the Git panel and top bar controls | panel git | yes |
| Agent control | Let agents change Nergal (sessions, layout, settings). Destructive calls ask you. | none | switch on | `mcp` | no |
| Free mode | The exact text of the spec scenario "Free mode states what runs without asking". | none | switch on | `mcp` | no |

## Execution order

1. `src-tauri/src/agent_skill.rs`: split `sync` into a part that takes folder name and text; the `nergal` behaviour does not change. Add `install_guide(targets)`, which returns a path per agent only when the file holds the guide. New `src-tauri/resources/agent-skill/nergal-guide/SKILL.md`: frontmatter `name`, `description` (use when the user asks to learn Nergal), the marker, then: teach one feature at a time from the user's shortcut list, skip done ones unless asked, say what it is for and how, let the user try; the free mode text of the spec, word for word; `Never turn on agent control or free mode`, never change a setting, use the `nergal` tools only if already on; without a shortcut list, ask the user to press the button in Settings.
2. New `src-tauri/src/commands/guide_skill.rs`: `install_guide_skill` (async, `check_respond_origin`), returns `{claude: string|null, codex: string|null}`. Register it in `commands/mod.rs`, `lib.rs` and `coverage.rs` (`NotAgentFacing`).
3. Add `getting-started` to `SETTINGS_SECTIONS` (length 12).
4. New `src/stores/onboarding.ts`: progress atom over `localStorage`, `markFeatureUsed`, `offerOnboarding`. Catalog and key renderer (decision 5) in new `src/lib/onboarding/items.ts`.
5. `ShortcutAction.handler` returns `unknown`. Return `false` from: `toggleQuake` without a session; `openShellPane` and `openNextTabInPane` on no tab or `no-room`; `togglePanel` without a session; the Obsidian (3), ClickUp, Linear and Cross-session guards; the `leader` entry. The Obsidian, ClickUp, Linear and Cross-session handlers return the result of `togglePanel` (`src/stores/shortcuts.ts:725`, `:744`, `:756`), so a configured one without a session is a miss too. The ship handler returns `false` and, where it sets `triggerShipAtom`, calls `markFeatureUsed` only if `isAgentInitiated()` was false when the handler started.
6. Mark at the sites above when the result is not `false`: the action id at the dispatcher and palette; `command-palette` at the palette key; `leader` only beside `startLeaderPending`; `panel:<type>` in `handleOpenPanel` with an active session; quake, shell pane and ship from their top bar buttons; `ship-session` in `FilesChip` `handleShip`.
7. Registry entry `open-getting-started` next to `open-settings`: it sets the section request and opens Settings (never toggles), with focus off when `isAgentInitiated()`. Ledger `Covered("ui.action")`, row class `View`, rule `Never`.
8. New `src/components/settings/GettingStartedSection.tsx`, plus the four small edits in `SettingsPanel.tsx`. A row has title, text, `Kbd` chips (two for a chord, the text `unbound` otherwise), `Try it` (outline, small) and a native checkbox labelled `Done`. While mounted it stores the mark of a switch that is on (`enabled`; `enabled && free_mode`), and that checkbox is disabled.
9. After-close actions: `SettingsPanel` offers `closeThen(run)`: close, set `finalFocus={false}` on its content for this close only (Settings stays mounted, so reset it when it opens again), `waitUntil` no `[data-slot="dialog-content"]` is left (1 s), then `run`. Try targets that are not a Settings section use it. A section target only sets the section request.
10. Try runs, never a toggle: palette sets open and armed; leader `startLeaderPending`; scratchpad sets open and bumps the focus signal; quake uses a new `showQuake()` in `shortcuts.ts` (open if closed, then focus) that `toggleQuake` reuses; panels `openPanel(type)`; shell pane `openShellPane()`. Panel, quake and pane targets first leave terminal fullscreen and any Zen view that `isZenCovering` reports.
11. Ask: install, then paste. The line: `Read <path> and follow it to teach me Nergal. My shortcuts: <Title>=<keys>; … . Already done: <titles|none>.` Keys render as `Ctrl+K`, `Ctrl+Space B` or `unbound`. Remove every control character and U+2028/U+2029 from the whole line, as the last step. Codex sessions (`agent_id` `codex`) take the Codex path, all others the Claude Code path. A `null` path or a rejected call shows an error toast and keeps Settings open. After the paste, `closeThen` leaves Zen as in step 10, runs `focusPaneByKeyAction(sessionId)`, sets the terminal zone and calls `focusActive` with `force`.
12. `HooksSetupDialog`: call `offerOnboarding()` where it closes.
13. Review fixes. Try on Leader key focuses the session terminal before `startLeaderPending`, because the leader takes no focus. Ask ignores a call while one runs (a ref) and tells a failed paste from a failed install. `handleOpenBeside` in `TopBar.tsx` marks `open-tab-in-pane`. The item texts and the guide name both MCP switches.

Edge: the wizard's focus return can land after Settings opens. The walk checks it. Each "Try it" on Split panes adds a shell pane until there is no room.

## Builder coordination

One builder. Merge risks:

- `fri-756` edits the same two dispatcher call sites (chord and registry loop) with a text-size branch, adds `plus` and `minus` keys and three registry entries. Keep its branch and mark beside the plain `handler()` call. Its new keys enter the allowlist through `KEY_TO_CODE`.
- `ui-fixes` edits `FilesChip.tsx`, `TopBar.tsx`, `keymap.ts` and `shortcuts.ts`, and adds a shortcut hint helper. Keep this change's renderer: it needs the allowlist.
- `ui-fixes`, `fri-756` and `picker-context` edit `SettingsPanel.tsx`; `fri-723` edits `coverage.rs` and `lib.rs`; `picker-context` edits `lib.rs`.
- Each new registry id shifts the ledger counts of any branch that adds one.
