---
name: nergal
description: Control the Nergal desktop app you are running in (sessions, workspaces, layout, settings, worktree requests) through its agent control interface. Use when the user asks you to change Nergal itself, such as the theme, the panel layout, another session, or a workspace.
---
<!-- managed by Nergal -->

# Nergal agent control

Nergal is the desktop app that hosts this agent session. It exposes its own controls to you, behind a switch the user owns. Use them only when the user asks for something about Nergal, not for ordinary coding work.

## How to call it

Prefer the MCP tools of the `nergal` server:

- `ctl_help` lists the commands with their arguments and whether each one asks the user first. Pass `command` to describe one.
- `ctl` runs a command: `command` is the name, `args` is an object. The result is a JSON envelope; `isError` is true when the command was refused or failed.

The shell command `nergal ctl <command> key=value` reaches the same commands, and `nergal ctl help --json` prints the full command list. Use it only when the MCP tools are missing.

Codex runs shell commands in a sandbox that blocks the unix socket Nergal listens on, so `nergal ctl` fails there with a permission error. In Codex always use the `ctl` tool. Claude Code's optional sandbox can block the socket the same way.

## Rules

- Call `ctl_help` before a command you have not used; it is the only source of the argument names. This text does not list them on purpose.
- A command marked destructive opens a dialog for the user. Wait for the answer: the call may take up to a minute and a half, and `nergal ctl` accepts `--timeout SECS` to wait longer. A denied call is final; do not retry it or look for a way around it.
- If the call comes back `agent_control_disabled`, the user has turned agent control off. Tell them; do not try to turn it on yourself unless they ask.
- A reason of `rate_limited` or `worktree_limit` means a safety limit stopped the call. Wait or ask the user.
- Never read or change another session's work unless the user named that session.

## Exit codes of `nergal ctl`

- `0` the command worked.
- `1` the command failed; read the message and the hint.
- `2` the arguments were malformed.
- `3` Nergal is not running or is too old.
- `4` the call was refused: control is off, the user denied it, or a limit applied.
