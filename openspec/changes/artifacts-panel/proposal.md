Linear: FRI-776

## Why

Claude Code publishes artifacts during a session. The user cannot see them in Nergal. See FRI-776 (before: FRI-484).

## Scope

- A new right panel, "Artifacts", lists what the active session published.
- The panel previews the local page of an entry as a static page.
- The panel sends the claude.ai link of an entry to the external browser.
- The top bar and the command palette open the panel.

## Non-goals

- No network access, no login, no new polling.
- No scripts, fonts, media or remote content in the preview. The link shows the live page.
- No artifacts from Codex or other agents.
- No artifacts of earlier conversations of the same session (before `/clear`).
- No keyboard shortcut. The user can bind one in the keymap editor.

## Decisions

- A dedicated right panel lists and shows the artifacts of the active session: the user's request.
- The change stays small: the user expects a simple feature.

## Capabilities

- New: `claude-artifacts-panel`.
- Modified: none.

## Risk

risk_tier: critical — the app renders an untrusted HTML page, reads a file whose path comes from a transcript, and opens a transcript URL in the browser.
