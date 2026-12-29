Linear: FRI-797

## Why

The translation language and the AI summaries model sit in Settings, MCP. They have nothing to do with MCP, and the user did not find them there.

## Scope

- Settings gets the main menu "AI", between "Interface" and "Integrations".
- "AI" holds four sections: "Agents", "AI model", "Agent control" and "MCP".
- "AI model" holds the summaries model and the translation language.
- "Agent control" holds its two switches and "Open agent activity".
- "MCP" keeps the session directory, cross-session messaging and agent-spawned worktrees.
- Links to a moved setting open its new section.

## Non-goals

- No setting changes its name, value or default.
- No other section moves. "Paths", "Scratchpad", "Editor", "Appearance", "Notifications", "Keymap" and the trackers hold what their name says.

## Decisions

- The user asked to move the misplaced options and allowed new main menus (2026-12-28).
- "MCP" and "Agents" move to "AI", because both are about the agents and not about an outside service.

## Capabilities

Modified: `agent-control` (requirements "Agent control settings section" and "Layout state and placement commands").

Ceremony: quick-fix.

## Risk

risk_tier: low — existing controls move to other sections. No stored field, default or consent check changes.
