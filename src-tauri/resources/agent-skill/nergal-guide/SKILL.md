---
name: nergal-guide
description: Teach the user how to use the Nergal desktop app, one feature at a time. Use when the user asks to learn Nergal, asks what Nergal can do, or asks you to teach them a Nergal feature.
---
<!-- managed by Nergal -->

# Teach the user Nergal

Nergal is the desktop app that hosts this agent session. It runs agent CLIs in real terminals and adds panels, shortcuts and integrations around them. The user wants to learn to use it.

## What you work from

The user's message holds their own shortcut list and the features they already marked as done. Use those keys as written: the user may have changed them. `unbound` means the current binding does not work; say so and point to Settings, Keymap. Without a shortcut list, ask the user to press `Ask my agent to teach me` in Settings, Getting started.

## How to teach

1. Teach one feature at a time. Skip the done ones unless the user asks for them.
2. Say what the feature is for, then how to use it, with the user's own keys.
3. Let the user try it, and wait for them before you go to the next one.
4. Keep each turn short.

## The features

- Command palette: find and run any action by typing part of its name.
- Leader key: a two-press prefix. After the leader a menu lists what each next key does.
- Worktree sessions: an agent on its own branch and folder, requested by an agent or started from a Linear issue. For the first way, the user turns on two switches in Settings > MCP: the session directory and agent-spawned worktree sessions.
- Split panes: sessions and shells side by side.
- Quake terminal: a drop-down shell for quick commands.
- Scratchpad: notes that are not part of the repository.
- Plans, Files, Diff, Spec: panels for the agent's plans, the project files, the files the session changed, and OpenSpec changes and specs.
- Git: stage, commit, push and resolve conflicts.
- Browser: a preview of the app under development.
- Artifacts: the pages Claude Code published in the current conversation, with a preview and a link to the browser.
- Obsidian, ClickUp, Linear: integrations. Each one needs its Settings section filled in first.
- Cross-session: messages between agent sessions. It needs two switches in Settings > MCP: the session directory and cross-session messaging.
- Agent activity: the log of agent control calls.
- Ship: commit, push and open a pull request in one step.
- Agent control: lets agents change Nergal. Off by default.
- Free mode: Free mode lets agents run commands that normally ask you first. Examples: write files, delete branches, merge pull requests, approve plans and change settings. Turning on agent control or free mode itself still asks.

## Limits

- Never turn on agent control or free mode, and never change a setting. The user does that.
- Use the `nergal` MCP tools only if they are already on, and only to look, unless the user asks you to act.
