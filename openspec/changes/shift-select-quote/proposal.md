Linear: FRI-796

## Why

The user often quotes terminal output back to the agent. Today this needs a copy and a paste.

## Scope

- Shift plus left drag in an agent terminal pastes the selection into that terminal as a quote.
- The paste never sends. It reaches the PTY only as a bracketed paste.
- When a quote cannot be pasted safely, the selected text goes to the clipboard.

## Non-goals

- No confirmation, menu or new key binding.
- No quote from double click or triple click.
- No quote from selections in the right panels. No shared code path makes this trivial.
- No join of wrapped rows. The quote uses the rows that drag copy produces.
- No change to plain drag.

## Decisions

Settled by the user:

- Plain left drag selects and copies, as today.
- Shift plus left drag selects and pastes the text into the prompt of that session.
- The quote has no mark before its lines: the user removed the first `> ` version on 2026-12-28.
- The paste goes through the `terminal_paste` command.
- It is direct, with no extra key, confirmation or menu. It never sends.

Taken by the planner (reversible):

- The Shift key counts at the press. Ctrl, Alt or Meta with Shift keeps the plain copy.
- Shift with double or triple click only copies. A double click starts every triple click, so it would paste twice.
- A blank selection does nothing. Blank rows at both ends are dropped.
- A successful quote leaves the clipboard unchanged. The user keeps what they copied before.
- A shell pane keeps the plain copy (see below). A pasted row at a shell prompt runs on Enter.
- Only the first press of a click series can start a quote.
- A terminal without bracketed paste turns the quote into a copy.
- A window that loses focus during the drag cancels the quote. The release then copies, as a plain drag.
- The pane where the drag starts receives the quote.
- Control, bidirectional control and invisible tag characters are removed.

Orchestrator defaults (not user answers):

- Shell panes never receive the quote.
- The quote ends with one newline inside the bracketed paste. The next text starts on a new line. Nothing follows the paste.
- Wrapped rows stay separate lines, as drag copy produces them.
- The quote is never pasted while Nergal records that the session waits for an answer. It becomes a copy with a toast. The agent does not matter.
- The records are plan review, pending question, attention notice and `blocked` root status.
- The accepted gap is a wait with no record. It is safe because no Enter is ever written.
- A terminal notification text (OSC 9) is not a record. It is free program text with no closing event. A Codex approval that only sends it receives the quote.
- A leftover record can refuse a quote after the dialog closed. The toast says "may be".

## Capabilities

- Modified: `terminal-wezterm` (new requirements; no existing requirement changes).

## Risk

risk_tier: critical — untrusted terminal text goes into a PTY and, on fallback, into the clipboard. A wrong paste could run a command in a shell.
