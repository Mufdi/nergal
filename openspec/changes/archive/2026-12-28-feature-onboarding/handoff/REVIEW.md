---
type: review
feature: feature-onboarding
reviewer: adversarial
reviewed_at: 2026-12-26T10:03:47-03:00
verdict: FAIL
---

# Review — feature-onboarding

## Diff scope

- Files changed: 15 tracked (+203 / -82), plus new untracked files (about 1650 lines, tests and harness included)
- Probes: vitest in a scratch copy of the worktree, now removed. The terminal is the harness stand-in, not the real canvas.
- Not run: any cargo command (reserved for builders), the full `pnpm test`, the real app, the real skill install. `handoff/evidence.md` was not read.

## Pass 1 — Bugs

- [Important] `src/components/settings/GettingStartedSection.tsx:202` — A double click on "Ask my agent to teach me" pastes the request twice. The button stays enabled while `askAgent` (`:166`) awaits the install. Probe: `dblClick` gives 2 `terminal_paste` calls, so the prompt holds the line twice, joined; the spec says one paste → ignore a second call while one is in flight (a ref, not only state) and until Settings has closed. plan-covered: no
- [Important] `src/components/settings/GettingStartedSection.tsx:144` — "Try it" on Leader key can leave the keyboard nowhere. `closeThen` closes Settings with `finalFocus={false}` and `startLeaderPending` focuses nothing. Probe: terminal focused, open Settings, Try it on Leader key, then Escape or no key for 2 s: `document.activeElement` is `BODY` in both cases, and typing does not reach the terminal until a click. Closing Settings with Escape returns to the terminal. The 2 s case is likely, because the item tells the user to wait and read the menu → put the focus back in the active terminal before `startLeaderPending` (the dispatcher takes the next key in capture phase, so the chord still works). plan-covered: no

## Pass 2 — Security

- No finding. The install runs only from the button and checks the webview origin (`src-tauri/src/commands/guide_skill.rs:15`). A file without the marker is not replaced (`src-tauri/src/agent_skill.rs:96`). Keys pass an allowlist and control characters are removed from the whole line (`src/lib/onboarding/items.ts:76`, `:102`). By reading only: Rust was not executed.

## Pass 3 — Compliance

- [Important] `src/lib/onboarding/items.ts:41` and `:54` — The steps for Worktree sessions and Cross-session do not work from the default settings. Both name one switch, but both features also need "Expose session directory to agents (MCP)", which is off by default; Settings says "Requires the MCP server above to be enabled" for each (`src/components/settings/McpSection.tsx`). Input: a new user turns on only "Agent-spawned worktree sessions" and asks the agent. Result: the agent has no `nergal` server registered, and a tool call returns `mcp_disabled` (`src-tauri/src/mcp/mod.rs:652`) → name the MCP switch first in both texts, and in the guide skill. plan-covered: no
- [Nit] `src/lib/onboarding/items.ts:41` — "approve the request" is not always true: with agent control on, a request without escalation input is approved with no popup (text of `McpSection.tsx`) → "approve the request if Nergal asks".
- [Nit] `src/components/layout/TopBar.tsx:396` — Opening a session tab beside the current one from the top bar reaches Split panes but does not mark it. The plan lists only two gestures → mark it here when the result is not `no-room`, or accept it.
- [Nit] `src/components/settings/GettingStartedSection.tsx:184` — When the paste fails, the toast shows the raw backend text, for example `no PTY for session`, after the skill was already installed → say that the session has no running terminal.
- [Nit] `src/components/settings/gettingStartedAsk.test.tsx` (and Misses, Try, Use) — The first test of a file is close to the 5 s default timeout: 1.2 to 2.9 s alone. Run together with the other agents' load, my copy had 1 failure in one run and 6 in another, mostly timeouts; each file alone passed → load the modules in `beforeAll` or raise the timeout for these files.

### Requirements

Paths are the implementing code. "Tested" means that the change's vitest file passed here when run alone.

- [x] Getting started lists the features — `src/lib/onboarding/items.ts:38`, `src/components/settings/GettingStartedSection.tsx:195`. 20 items, 4 groups; the free mode text equals the spec. `branch.delete`, `pr.merge`, `plan.approve` and `file.write` are always destructive, so free mode runs them; `agent-control.set` still asks (`src-tauri/src/ctl/authorize.rs:74`). The browser grant also still asks (`src-tauri/src/ctl/precheck.rs:557`); the text does not mention it, and it is not false.
- [x] Shortcuts are shown from known keys only — `src/lib/onboarding/items.ts:76`, `:82`. Tested.
- [x] Progress comes from real use or a manual mark — `src/stores/onboarding.ts:47`; sites `src/hooks/useKeyboardShortcuts.ts:135`, `:185`, `:300`, `:307`, `:343`, `:381`, `src/components/command/CommandPalette.tsx:177`, `src/components/layout/TopBar.tsx:344`, `:797`, `:849`, `:873`, `src/components/git/chips/FilesChip.tsx:148`, `src/stores/shortcuts.ts:969`. Tested. Agent calls go through `src/lib/ctl/uiAction.ts:55`, which does not mark.
- [x] A switch that is on marks its item — `src/components/settings/GettingStartedSection.tsx:83`.
- [.] Try it takes the user to the feature — `src/components/settings/GettingStartedSection.tsx:129`, `src/components/settings/SettingsPanel.tsx:2975`. Scenarios tested; the leader key finding is the gap.
- [x] Opens after the setup wizard and on request — `src/components/setup/HooksSetupDialog.tsx:60`, `src/stores/onboarding.ts:59`, `src/stores/shortcuts.ts:1035`.
- [.] The user's agent can teach Nergal — `src-tauri/src/agent_skill.rs:123`, `src/components/settings/GettingStartedSection.tsx:166`. Scenarios tested in the frontend; the double paste is the gap.
- [x] Layout state and placement commands (modified) — `src-tauri/src/ctl/registry_args.rs:22`. Only the new section id changes. Rust tests not run.

### Old behaviour

- Shortcut handlers: the diff only adds return values and marks. `toggleQuake` split into `showQuake` keeps its three branches (by reading).
- Settings focus rule (`src/components/settings/SettingsPanel.tsx:3181`): probed. Opened for an agent, the focus stays in the terminal; a later plain open focuses the content again; opened by the user it focuses the content.

## Harness entropy check

- No new dependency and no comment that only restates the code. The panel flags for `visiblePanelButtonTypes` are now built in two places (`TopBar.tsx` and the section); they agree today.

## Verdict

FAIL — three Important findings, each with a small fix: the double paste, the lost keyboard after "Try it" on Leader key, and two item texts that omit a switch that is off by default. The structure, the progress marks, the key allowlist and the skill install match the spec.

Unlikely, no fix asked: a held Enter on the wizard can reach the first focused button of Getting started.
