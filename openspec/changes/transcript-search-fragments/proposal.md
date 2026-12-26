Linear: FRI-788

## Why

Session names and summaries rarely hold a message or a detail of the work. The transcript search of agent control holds them, but an agent cannot use it today.

## Scope

- `search.global` of agent control returns short, masked text fragments for the transcript scope, newest first.
- The search stays in the caller's project by default. `all_projects` widens it.
- The fragments cover user messages, assistant messages and the commands that the agent ran.
- Two credential filters run on every fragment.
- It takes the `days_back` argument of `session-search-window`.
- **Fix:** today the transcript scope of `search.global` returns nothing with the default settings. The transcripts folder sits inside the protected folder `~/.claude`.
- The text of `search_sessions`, and its "nothing found" note, say how to reach the transcript search.

## Non-goals

- No index, no schema change, no model call and no automatic injection.
- The global search of the window does not change.
- Codex rollouts and subagent transcripts are not searched.
- No new `nergal ctl` command and no new setting.

## Decisions

User decisions (2026-12-26):

- The search may read `~/.claude/projects`, and nothing else under `~/.claude`.
- The default is the caller's own project. `all_projects` widens it, without a dialog.
- The commands that the agent ran are included. Tool results never come out.
- An extra layer protects against credentials.

Lead decisions:

- Fragments come from an allow list. The filters are not the only defence.
- Layer 1 masks and reuses the rules that Nergal has. Layer 2 is an independent detector that withholds.
- The order is mask, match, cut, detect.
- `gitleaks` is not a runtime dependency.
- A copied message counts once. The caller's own conversation is searched.

Planner defaults, which the user may overrule:

- At most 20 fragments of 240 characters, about 2,600 tokens. `max_results` allows up to 50.
- The search follows the same history window as the session search.
- It stops at 45 seconds and returns the newest matches.
- A match inside a string that the detector reports gives no result, so a search cannot test a guess.
- Fragments appear only when the caller names the transcript scope.

## Capabilities

- Modified: `agent-control` (one modified requirement and added requirements).
- Modified: `cross-session-messaging` (one added requirement).

## Risk

risk_tier: critical — the change lets an agent search inside a protected folder whose files can hold secrets and other projects' text.

- A wrong waiver would open `~/.claude` settings or another protected folder.
- The allow list leaves out tool output and injected text. Two filters lower the remaining risk.
- **Limit:** a credential in a form that neither filter knows can still appear.
- Commands can hold secrets, so both filters run on them too.
- The project scope is a default, not a barrier.
- `session.transcript` already returns unmasked text of one session, so agents can already read transcripts.
- Transcript text is untrusted input. Nergal returns it as data and triggers no action from it.
- No schema change, no new lock and no write.
