# feature-onboarding Specification

## Purpose

TBD - created by archiving change feature-onboarding. Update Purpose after archive.

## Requirements

### Requirement: Getting started lists the features

Settings SHALL have a section `Getting started` with one item per feature, in the groups `Basics`, `Panels`, `Shipping` and `Agents`. The 21 items are: Command palette, Leader key, Worktree sessions, Split panes, Quake terminal, Scratchpad, Plans, Files, Diff, Spec, Git, Browser, Artifacts, Obsidian, ClickUp, Linear, Cross-session, Agent activity, Ship, Agent control and Free mode. Each item SHALL show what the feature is for, how to use it, a "Try it" button and a `Done` checkbox. The section SHALL show the count of done items.

#### Scenario: The section lists every feature with its shortcut

- **GIVEN** default keymap, no stored progress and agent control off
- **WHEN** the section renders
- **THEN** it shows `0 of 21 done`, 21 items, `Ctrl+K` on Command palette and `Ctrl+Space B` on Browser

#### Scenario: A remap shows in the checklist

- **GIVEN** the keymap overrides are `open-git` = `ctrl+alt+g` and `leader` = `ctrl+shift+space`
- **WHEN** the section renders
- **THEN** Git shows `Ctrl+Alt+G` and Browser shows `Ctrl+Shift+Space B`

#### Scenario: Free mode states what runs without asking

- **WHEN** the section renders
- **THEN** the Free mode item shows exactly: `Free mode lets agents run commands that normally ask you first. Examples: write files, delete branches, merge pull requests, approve plans and change settings. Turning on agent control or free mode itself still asks.`

#### Scenario: Items name every setting they need

- **GIVEN** the default settings
- **WHEN** the section renders
- **THEN** Worktree sessions and Cross-session each tell the user to expose the session directory and to turn on their own switch

### Requirement: Shortcuts are shown from known keys only

An item with a shortcut SHALL show the effective binding, on screen and in the line for the agent. A registry default SHALL show as its key. A changed binding SHALL show only when it is made of `Ctrl`, `Shift`, `Alt` and one known key; otherwise it SHALL show `unbound`, because the app does not bind it as written. Letter case SHALL NOT matter. A two-step shortcut SHALL show the leader by the same rule, and SHALL show only `unbound` when the leader is `unbound`.

#### Scenario: A binding with unknown text shows as unbound

- **GIVEN** the keymap override `open-git` is `ctrl+ignore this` + newline + `rm+g`, and an active session
- **WHEN** the section renders and the user clicks `Ask my agent to teach me`
- **THEN** Git shows `unbound` and the pasted line contains `Git=unbound`
- **AND** the line contains no newline and no `ignore this` in any letter case

#### Scenario: A leader with unknown text makes its shortcuts unbound

- **GIVEN** the keymap override `leader` is `ctrl+do this+space`, `open-git` is `Ctrl+Alt+G`, and an active session
- **WHEN** the section renders and the user clicks `Ask my agent to teach me`
- **THEN** Leader key and Browser show `unbound` and Git shows `Ctrl+Alt+G`
- **AND** the pasted line contains `Leader key=unbound`, `Browser=unbound` and no `do this` in any letter case

#### Scenario: The pasted line holds no control character

- **GIVEN** the install returns the Claude Code path `/h/a` + newline + `b/SKILL.md`
- **WHEN** the user clicks `Ask my agent to teach me`
- **THEN** the pasted line starts `Read /h/ab/SKILL.md ` and holds no control character

### Requirement: Progress comes from real use or a manual mark

An item SHALL become done when the user's gesture reaches its feature (keyboard, command palette, top bar button, or a Ship control of the Git panel), or when the user checks `Done`. A gesture that only shows a notice, because a session or a configuration is missing or nothing happens, SHALL mark nothing. Leader key SHALL be marked only by pressing the leader. An action that an agent starts SHALL mark nothing. Unchecking SHALL clear the mark. Progress SHALL survive a restart; unreadable stored progress SHALL count as none.

#### Scenario: A used shortcut marks the item

- **GIVEN** no progress and an active session
- **WHEN** the user presses Ctrl+Shift+G, and then Ctrl+Space followed by B
- **THEN** Git, Browser and Leader key are done and the count is `3 of 21 done`

#### Scenario: A top bar button marks the item

- **GIVEN** no progress and an active session
- **WHEN** the user clicks the Files button of the top bar
- **THEN** Files is done and no other item is

#### Scenario: An agent action marks nothing

- **GIVEN** no progress
- **WHEN** an agent runs `ui.action id=open-git`
- **THEN** the count is `0 of 21 done`

#### Scenario: A manual mark is kept after a restart

- **GIVEN** the user checks `Done` on Worktree sessions
- **WHEN** the progress is loaded again from storage
- **THEN** that item is checked and the count is `1 of 21 done`; unchecking it gives `0 of 21 done`

#### Scenario: A shortcut that cannot reach its feature marks nothing

- **GIVEN** an active session and Linear without an API key
- **WHEN** the user runs `Open Linear Panel` from the command palette
- **THEN** the Linear notice shows and the count is `0 of 21 done`

#### Scenario: Opening a tab beside the current one marks Split panes

- **GIVEN** the session tabs `s1` (shown) and `s2`
- **WHEN** the user opens `s2` beside `s1` from the top bar
- **THEN** Split panes is done

#### Scenario: Only the leader press marks the leader key

- **GIVEN** no progress
- **WHEN** the user runs `Leader key` from the command palette, and later presses Ctrl+Space
- **THEN** the count is `0 of 21 done` after the first, and Leader key is done after the second

#### Scenario: Shipping from the Git panel marks Ship

- **GIVEN** the Git panel of an active session with staged changes and no progress
- **WHEN** the user presses Ctrl+Shift+Enter in the commit box
- **THEN** Ship is done
- **AND** after unchecking it, a click on the panel's `Ship` button makes it done again

#### Scenario: Damaged progress reads as empty

- **GIVEN** the stored progress is the text `{x`
- **WHEN** the section renders
- **THEN** it shows `0 of 21 done`

### Requirement: A switch that is on marks its item

Agent control and Free mode SHALL become done when the section sees their switch on. Free mode SHALL count as on only while agent control is on too. While the switch is on, the item's checkbox SHALL be checked and disabled. After the switch is off, the mark SHALL stay and the user SHALL be able to clear it.

#### Scenario: A switch that is on marks its item and locks the checkbox

- **GIVEN** `agent_control` is `{enabled: true, free_mode: false}`
- **WHEN** the section renders, and later `enabled` is `false`
- **THEN** the Agent control checkbox is checked and disabled, then checked and enabled
- **AND** Free mode is not done, and unchecking Agent control then leaves it unchecked

#### Scenario: Free mode does not count while agent control is off

- **GIVEN** `agent_control` is `{enabled: false, free_mode: true}`
- **WHEN** the section renders
- **THEN** it shows `0 of 21 done` and the Free mode checkbox is unchecked and enabled

### Requirement: Try it takes the user to the feature without changing data

"Try it" SHALL close Settings and open the feature with the keyboard on it. It SHALL never close a feature that is already open. When the feature needs a setting first, it SHALL show that Settings section instead. It SHALL NOT change a setting or mark the item. Panels, Split panes, Quake terminal and Ship need a session: without one the button SHALL be disabled and the item SHALL show `Open a session first`.

#### Scenario: Try opens the panel

- **GIVEN** an active session and Settings open on `Getting started`
- **WHEN** the user clicks "Try it" on Git
- **THEN** Settings closes, the right panel shows Git and Git is not done

#### Scenario: Try on agent control goes to the setting

- **GIVEN** agent control is off
- **WHEN** the user clicks "Try it" on Free mode
- **THEN** Settings shows the MCP section, `agent_control` is unchanged and `agent_control_set` is called 0 times

#### Scenario: Try on an unconfigured integration goes to its setting

- **GIVEN** an active session and Linear is not configured
- **WHEN** the user clicks "Try it" on Linear
- **THEN** Settings shows the Linear section and no Linear panel opens

#### Scenario: Try without a session is disabled

- **GIVEN** no active session and Linear not configured
- **WHEN** the section renders
- **THEN** "Try it" on Git is disabled with `Open a session first`
- **AND** "Try it" on Command palette and on Linear is enabled

#### Scenario: Try keeps an open Quake terminal open

- **GIVEN** the Quake terminal of the active session is open and has the keyboard, and Settings opened over it
- **WHEN** the user clicks "Try it" on Quake terminal
- **THEN** Settings closes and the Quake terminal is open with the keyboard

#### Scenario: Try focuses an open Scratchpad

- **GIVEN** the Scratchpad is open and Settings opened over it
- **WHEN** the user clicks "Try it" on Scratchpad
- **THEN** the Scratchpad stays open and its editor has the keyboard

#### Scenario: A key pressed right after Try on the leader key is kept

- **GIVEN** an active session and Settings open on `Getting started`
- **WHEN** the user clicks "Try it" on Leader key and presses B as soon as the leader is pending
- **THEN** the leader becomes pending only after the Settings dialog is gone, and the Browser panel opens

#### Scenario: Escape after Try on the leader key leaves the keyboard in the terminal

- **GIVEN** an active session whose terminal had the keyboard, and Settings open on `Getting started`
- **WHEN** the user clicks "Try it" on Leader key and then presses Escape
- **THEN** no leader is pending and the terminal of the session has the keyboard

### Requirement: Getting started opens after the setup wizard and on request

When the setup wizard closes and Getting started was never offered, Settings SHALL open on it. It SHALL be offered once. The command palette SHALL have `Open Getting Started`.

#### Scenario: Offered after the setup wizard

- **GIVEN** the setup wizard is open and Getting started was never offered
- **WHEN** the user clicks "Skip"
- **THEN** Settings opens on `Getting started`

#### Scenario: Offered only once

- **GIVEN** Getting started was offered on an earlier launch and the wizard is open
- **WHEN** the user clicks "Skip"
- **THEN** Settings stays closed

#### Scenario: The palette opens it

- **GIVEN** Settings is closed
- **WHEN** the user runs `Open Getting Started` from the command palette
- **THEN** Settings opens on `Getting started`

### Requirement: The user's agent can teach Nergal

The section SHALL have the button `Ask my agent to teach me`. It SHALL install a guide skill `nergal-guide`, marked as managed by Nergal, for Claude Code and Codex. It SHALL then put one line, without sending it, in the active session's prompt, close Settings, leave any Zen view and give the keyboard to that session's terminal, so that the user sees the line. Repeated clicks SHALL paste one line. A failed install SHALL paste nothing and show an error. The line SHALL name the skill file of the session's agent, the shortcuts and the done items. Installing SHALL NOT depend on agent control, and SHALL NOT replace a file that Nergal does not manage. The guide SHALL forbid turning on agent control or free mode. Without an active session the button SHALL be disabled.

#### Scenario: Asking the agent fills the prompt and does not send

- **GIVEN** an active Claude Code session, the skill installs at `/h/.claude/skills/nergal-guide/SKILL.md`, default keymap and only Git done
- **WHEN** the user clicks `Ask my agent to teach me`
- **THEN** one paste goes to that session with no newline, starting `Read /h/.claude/skills/nergal-guide/SKILL.md and follow it to teach me Nergal. My shortcuts: Command palette=Ctrl+K; Leader key=Ctrl+Space; ` and ending ` Already done: Git.`
- **AND** it contains `Quake terminal=Ctrl+}` and no `unbound`
- **AND** nothing else is written to the terminal and Settings closes

#### Scenario: A double click asks once

- **GIVEN** an active session
- **WHEN** the user double-clicks `Ask my agent to teach me`
- **THEN** one paste goes to the session

#### Scenario: A failed paste says what is missing

- **GIVEN** an active session whose terminal ended, and the skill installs
- **WHEN** the user clicks the button
- **THEN** an error says that the skill is installed and that the request was not written
- **AND** Settings stays open and a second click tries again

#### Scenario: A Codex session gets the Codex skill path

- **GIVEN** an active Codex session and the install returns `/h/.agents/skills/nergal-guide/SKILL.md` for Codex
- **WHEN** the user clicks the button
- **THEN** the pasted line starts `Read /h/.agents/skills/nergal-guide/SKILL.md `

#### Scenario: The guide installs while agent control is off

- **GIVEN** agent control is off and both skill folders are empty
- **WHEN** the guide is installed, and then the agent control skill is synced as off
- **THEN** both `nergal-guide/SKILL.md` files exist and contain `<!-- managed by Nergal -->` and `Never turn on agent control or free mode`

#### Scenario: A user file is left alone

- **GIVEN** `nergal-guide/SKILL.md` for Claude Code holds `mine`, without the marker
- **WHEN** the guide is installed
- **THEN** the file still holds `mine`, the Claude Code path returned is null and the Codex path is set

#### Scenario: A failed install pastes nothing

- **GIVEN** an active Claude Code session and an install that returns null for Claude Code
- **WHEN** the user clicks `Ask my agent to teach me`
- **THEN** nothing is pasted, Settings stays open and an error toast shows

#### Scenario: Asking from the palette leaves the keyboard in the session terminal

- **GIVEN** a shell pane beside the session pane has the keyboard, and Settings was opened with `Open Getting Started`
- **WHEN** the user clicks `Ask my agent to teach me`
- **THEN** the session pane is focused and its terminal has the keyboard

#### Scenario: Asking from a Zen view shows the terminal

- **GIVEN** a Zen view covers the window and Settings is open over it
- **WHEN** the user clicks `Ask my agent to teach me`
- **THEN** the Zen view is closed and the terminal of the active session has the keyboard

#### Scenario: No session disables the ask button

- **GIVEN** no active session
- **WHEN** the section renders
- **THEN** `Ask my agent to teach me` is disabled
