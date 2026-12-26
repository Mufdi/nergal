Linear: FRI-788

## Why

An agent can only find sessions inside the history window of the user, 7 days by default. When it needs an older session, it has no way to look further back.

## Scope

- `search_sessions` and `get_session` take an optional `days_back` argument.
- A search with `days_back` returns a capped list, the total and the number of sessions without a summary that did not match.
- The tool texts say when to use the argument.

## Non-goals

- No search inside transcripts. The change `transcript-search-fragments` covers it.
- No index, no schema change and no automatic injection.
- No bulk generation of summaries.
- `list_sessions` does not change.
- No new `nergal ctl` command and no new setting.

## Decisions

User decisions:

- The wider search is a parameter. The agent uses it only when it needs to look further back.
- Without the new argument, `search_sessions` and `list_sessions` answer as today.
- The argument widens the history window and never narrows it.
- A history window of 0 means live sessions only. The argument does not override it.
- No summaries are generated in bulk.

Planner defaults, which the user may overrule:

- The argument is `days_back`, an integer from 1 to 365, the same ceiling as the setting.
- A widened `search_sessions` returns at most 20 sessions, about 3,000 tokens.
- `get_session` takes the same argument. An explicit id alone does not open an older session.

## Capabilities

- Modified: `cross-session-messaging` (one added requirement).
- Modified: `session-directory` (one added requirement).

## Risk

risk_tier: medium — an agent can read older session records on request, and `get_session` can start a summary for one of them.

- The records are names and summaries of the same user. The session directory is already global for that user.
- A summary of an older session costs one model call. It starts only for one explicit id, with the existing limits.
- The user's window of 0 still hides every ended session.
- The new input is one bounded integer. No schema change, no new lock, no protected folder and no new write.
