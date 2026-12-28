Linear: FRI-773

## Why

Many Nergal features are hard to find: the leader key, the panels, worktree sessions, ship, the integrations and agent control. The setup wizard only installs hooks.

## Scope

- A checklist, "Getting started", in Settings. Each item says what the feature is for, shows the effective shortcut and offers "Try it".
- Progress per item, kept across restarts: marked by real use or by hand.
- It opens once after the setup wizard closes. Settings and the command palette open it again.
- A guide skill for the user's agent, and a button that puts the request in the agent's prompt.
- Agent control `settings.open` accepts the new section.

## Non-goals

- A tour overlay, a second window or coach marks.
- "Try it" never changes a setting, and never turns on agent control or free mode.
- Progress in agent control or in the config file.
- Items for Zen, reading mode, keymap editing, themes and notifications.

## Decisions

- A checklist that teaches. Each item says purpose and use, with the real shortcut, and lets the user try it (user).
- It covers every important feature; panels, palette, agent control and free mode matter most (user).
- A skill that the user's agent takes to teach them, shipped like the `nergal` skill (user).
- After the setup wizard, and in Settings for any user; it closes at any time and keeps progress (user).
- One surface, app copy in English, no tour overlay (user).

## Capabilities

- New: `feature-onboarding`.
- Modified: `agent-control`. `settings.open` takes one more section, `getting-started`.

## Risk

risk_tier: medium — A click writes a Nergal-owned skill file, which agents read as instructions, and puts one line in a terminal prompt without sending it. Config text could reach that line, because the app's key parser ignores unknown tokens. One renderer closes this: a key is a registry default, or known modifiers plus one known key, else `unbound`. The rest of the line is fixed text and the skill path, and control characters are removed from the whole line. So no free text from config reaches the prompt. No capability switch changes. `API key` appears only as a test state, Linear without one; this change reads and stores no key. No auth, secrets, migration, data loss or new locks.
