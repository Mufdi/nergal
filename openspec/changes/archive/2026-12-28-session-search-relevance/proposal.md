Linear: FRI-774

## Why

An agent that asks "which session did X?" gets sessions in sidebar order, not by relevance. The search also misses a summary when the words are in another order or lack an accent. FRI-774 continues FRI-465.

## Scope

- `search_sessions` puts the most relevant summaries first.
- The search matches words in any order, word prefixes, and words typed without accents.
- Name matches stay, and they come first.
- Every match of today stays, also text inside a word.
- A search index follows the summaries when they are created, regenerated or deleted.
- The upgrade fills the index from the summaries that already exist.
- **Fix (spec only):** the current spec says that the tool searches transcripts. The tool never did. The spec now says name and summary.

## Non-goals

- Search by meaning (embeddings, sqlite-vec).
- Transcript content in `search_sessions`.
- The global search of the window and `search.global` of `nergal ctl`. They search files, not summaries.
- A new `nergal ctl` command, a new setting, or a relevance score in the result.
- Accent-insensitive or any-order matching of session names.

## Decisions

User decisions:

- FTS5 only, with no new dependency. SQLite already includes it.
- The index is additive. It never changes or replaces the stored summaries.

Planner defaults, which the user may overrule:

- A name match comes before any summary match, because the user chose the name.
- All the words of the query must be in the summary. One missing word means no match.
- With equal relevance, the session with the most recent activity comes first. For an ended session, that is the end of its last turn.
- Search operators have no special meaning. The query is plain text.

## Capabilities

- Modified: `cross-session-messaging` (one modified requirement).
- Modified: `session-summary` (one added requirement).

## Risk

risk_tier: critical — the change adds a schema migration that runs at startup on the user's database. A failed migration would stop the app from opening. The migration only adds an index and its triggers. It changes no existing table or row, and the index holds only derived data. The change adds no lock and no system action.
