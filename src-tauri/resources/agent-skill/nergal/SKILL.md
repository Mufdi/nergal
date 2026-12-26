---
name: nergal
description: Control the Nergal desktop app you are running in (sessions, workspaces, layout, settings, worktree requests, Linear, Obsidian, the scratchpad, AI summaries, cross-session messages, keymap, custom themes) through its agent control interface, and search past conversations for a command or a message. Use when the user asks you to change Nergal itself, such as the theme, the panel layout, another session, or a workspace, or when you need to find something said or run in past conversations.
---
<!-- managed by Nergal -->

# Nergal agent control

Nergal is the desktop app that hosts this agent session. It exposes its own controls to you, behind a switch the user owns. Use them only when the user asks for something about Nergal, not for ordinary coding work. One exception: searching past conversations with `search.global` (scope `sessionTranscripts`) is a read that you may run whenever you need to find a command or a message.

## How to call it

Prefer the MCP tools of the `nergal` server:

- `ctl_help` lists the commands with their arguments and whether each one asks the user first. Pass `command` to describe one.
- `ctl` runs a command: `command` is the name, `args` is an object. The result is a JSON envelope; `isError` is true when the command was refused or failed.

The shell command `nergal ctl <command> key=value` reaches the same commands, and `nergal ctl help --json` prints the full command list. Use it only when the MCP tools are missing.

Codex runs shell commands in a sandbox that blocks the unix socket Nergal listens on, so `nergal ctl` fails there with a permission error. In Codex always use the `ctl` tool. Claude Code's optional sandbox can block the socket the same way.

## The two switches

Both live in the Nergal settings and both are off by default.

- Agent control must be on for the commands to run; `ctl_help` works either way, and so does `browser.access-set`, which runs with Agent control off and always asks the user for one click. Turning Agent control on through a command also always asks one click.
- Free mode removes the confirmation dialogs of destructive commands. With it off, every destructive call asks the user; with it on, nothing asks, except `browser.access-set enabled=true`, which always asks one click. Turning it on through a command also always asks one click. Never switch either one on to save yourself a dialog; suggest it only when the user wants fewer prompts.

`agent-control.status` shows both; `agent-control.set` changes them.

## How Nergal knows who you are

Nergal identifies the caller from the terminal it runs in: the session id Nergal puts in the environment of each session terminal and the process tree behind the call. A call from a session is labelled with the session name in the dialog and in the activity log. A call from a terminal outside the app is labelled external; the same OS user may use it. Because the identity comes from the terminal, a session cannot act as another one: it cannot send a prompt to itself, and it cannot approve a worktree request it made.

## Examples

Create a worktree session and tell it to do something:

```
ctl command="session.create" args={"workspace_id": "<id from workspace.list>", "name": "docs", "prompt": "update the README"}
```

Change the theme (`theme.list` shows the ids):

```
ctl command="theme.set" args={"id": "<theme id>"}
```

Send a prompt to a live session that is idle:

```
ctl command="session.send" args={"session_id": "<id from session.list>", "text": "run the parser tests"}
```

Open a view of the right panel:

```
ctl command="panel.open" args={"view": "git"}
```

Approve a worktree request that another session made (`worktree.list` shows the pending ones; the approver can override preset, prompt, branch and agent):

```
ctl command="worktree.approve" args={"request_id": "<id from worktree.list>"}
```

Find a command or a message in past conversations (masked fragments, the caller's project unless `all_projects`):

```
ctl command="search.global" args={"text": "ufw allow", "scopes": [{"kind": "sessionTranscripts"}]}
```

The shell form of the first example is `nergal ctl session.create workspace_id=<id> name=docs prompt="update the README"`.

## Rules

- Call `ctl_help` before a command you have not used; it is the only source of the argument names. This text does not list them on purpose.
- A command marked destructive opens a dialog for the user unless free mode is on. Wait for the answer. Through the `ctl` MCP tool the dialog closes after about 55 seconds when the command creates a session (a little longer for the others); through `nergal ctl` it closes after a minute and a half. `--timeout SECS` only sets how long the CLI itself waits for any answer before it reports `client_timeout`; it never keeps a dialog open longer. If a call comes back `still_running`, the command is still going: check `session.list` before retrying so it does not run twice. A denied call is final; do not retry it or look for a way around it.
- While a dialog waits, `nergal ctl` prints one line on stderr that starts with `nergal:` and gives the seconds left. Stopping the command closes the dialog and starts a cooldown, so give your shell tool a longer timeout than that. A `confirmation_cooldown` message says how the last dialog ended (denied, not answered, or closed because the command stopped waiting) and how many seconds to wait.
- `palette.set` and `quake.set` open their surface without taking keyboard focus: the user takes it with a click or the shortcut. The `note` in the result says so; tell the user when they are expected to type there.
- If the call comes back `agent_control_disabled`, the user has turned agent control off. Tell them; do not try to turn it on yourself unless they ask.
- A reason of `rate_limited` or `worktree_limit` means a safety limit stopped the call. Wait or ask the user.
- Never read or change another session's work unless the user named that session. The exception for reading is the transcript search above. It only reads. Changing another session still needs the user.

## Exit codes of `nergal ctl`

- `0` the command worked.
- `1` the command failed; read the message and the hint.
- `2` the arguments were malformed.
- `3` Nergal is not running or is too old.
- `4` the call was refused: control is off, the user denied it, or a limit applied.
