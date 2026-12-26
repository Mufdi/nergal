Linear: FRI-765

## Why

A new session starts without its Obsidian notes and its Linear issue. The user adds both by hand after the agent starts. FRI-765 continues FRI-495.

## Scope

- The agent picker gets a "Context" section: notes to pin and one Linear issue to bind.
- Nergal stores the picks after the session exists and before the agent starts.
- A failed pick keeps the session and shows one notice.
- **Fix:** workspace default pinned notes are now stored with the new session. Today they are lost, so the agent never receives them.
- The note search of the settings panel shares the picker's search fixes.
- A changed pinned note is offered only for running sessions, and the offer names the session.

### What changes for the user with default pins

The settings panel and the changelog promise that default pins reach every new session. They do not today. After this change they do, even with nothing picked.

- Claude Code receives them in its system prompt. No turn starts.
- Codex receives them as its first prompt, so **each new Codex session in such a workspace starts one turn**. A deep-link or agent-control prompt joins that same turn.
- Sessions that already exist are not changed.
- A note edit offers re-injection only for running sessions. A Claude Code session reads its pins again when it resumes.
- A resumed Codex session does not receive launch context. That is today's behavior and stays.

## Non-goals

- ClickUp tasks (frozen).
- Context choices in other creation paths: zero installed agents, deep links, worktree spawns, agent control, agent-requested worktrees.
- Default pins for sessions made by issue worktree spawns, ClickUp spawns and agent-requested worktrees. Those paths never applied them. Report to the lead.
- Any write to Linear. Binding stays local, as today.
- Adapter or injection changes, and schema changes.
- Launch context for resumed Codex sessions.
- Extra pinned issues. The picker binds one active issue only.

## Decisions

No discovery ran. These are planner defaults and lead rulings; the user may overrule them.

- The "Context" section sits below "Environment shells". Existing keyboard positions do not move.
- An integration that is not configured shows no row.
- Nothing is pasted or submitted into a live agent. The context travels with the agent launch.
- Picked context starts one Codex turn, for the reason above.
- Default pins are fixed in this change (lead ruling), because picks would otherwise replace them.
- The note search covers the whole vault, like the default-pins setting.

## Capabilities

- Modified: `session-launch-options` (one modified requirement, four added).
- Modified: `obsidian-context-injection` (two added requirements: default pins, note watch and offers).
- Unchanged: `linear-agent-integration` already defines how bindings reach the agent.

## Risk

risk_tier: medium — the change touches session creation and sends note and issue text to a new agent. Default pins start to reach agents, also in sessions created by agent control. It uses the existing guarded and fenced paths. It adds no command, schema, lock or external write.
