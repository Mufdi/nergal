---
type: review
feature: session-search-relevance
reviewer: adversarial
reviewed_at: 2026-12-26T10:25:00-03:00
verdict: FAIL
---

# Review — session-search-relevance

## Diff scope

- Files changed: 4 tracked, 3 untracked code files (migration, `session_search.rs`, test module), plus change artifacts.
- Probes: SQLite 3.55.0 compiled from the `libsqlite3-sys` 0.41.0 source, with the real migration files 001 to 040, on throwaway databases. The query builder was ported to Python.
- Not run: cargo, the Rust tests, the app and the upgrade walk (task 5.5, still open).
- Disclosure: a repository-wide search printed two lines of `handoff/evidence.md` (a test count and a security reviewer row). The file was not opened, and no finding uses them.

## Important

1. [Important] `src-tauri/src/db/session_search.rs:27` — The prefix mark goes on every word, also one that ends in punctuation. FTS5 drops the punctuation, so `C++` and `C#` both become the prefix `c*`. Reproduced with four summaries (`Ported the C++ parser to Rust`, `Changed the CSS colors`, `Fixed the C# build`, `Cleaned CI cache`): the query `C++` returns all four with the same relevance, so recent activity decides. In a database with 14 summaries, the C++ session came last of the four. `C#` gives the same list. Before this change, `C++` returned only the C++ session. The spec says that a query word matches the start of a summary word, and `C++` is not the start of `Changed`. → Add the prefix mark only when the word ends in a letter or digit. Probed: `"C++"` without the mark returns only the C++ and C# sessions, and `auth*` still finds `auth:token`. To also separate C++ from C#, put summaries that contain the literal query first within rule 2, which needs a spec line. Add a test with `C++`. plan-covered: no (plan step 3 prescribes the mark on every word)

## Nits

2. [Nit] `src-tauri/src/mcp/mod.rs:498` — The tool text does not say that every word is required. An agent that sends a sentence (`the session where we fixed the toast`) gets an empty list and no reason. It also omits that text inside a word matches. → Say "all words must be in the summary" in the `query` description.
3. [Nit] `src-tauri/src/mcp/messaging.rs:728` — The doc comment says "Ties keep directory order". Within a rule, relevance decides first and then recent activity; directory order is only the last tie-break. → Correct the sentence.
4. [Nit] `src-tauri/migrations/040_session_summaries_fts.sql:30` — The delete trigger scans the whole index for each cascaded row, so a workspace delete grows with the square of its summaries, under the shared database lock. Measured for a workspace that holds all the summaries: 300 take 15 ms (2 ms before), 1,000 take 124 ms (6 ms), 5,000 take 3.2 s (30 ms). The plan measured one delete only. → Acceptable at real sizes; record the number in the plan.

## Pass 2 — Security

- No finding. User text is a bound parameter, and each word is quoted with inner quotes doubled. The read is limited to the sessions that `list_sessions` shows.

## Pass 3 — Compliance

`cross-session-messaging`, "search_sessions tool":

- [x] Read-only, inactive marked as not messageable — `src-tauri/src/mcp/messaging.rs:699`
- [x] Rule 1, name — `messaging.rs:746`
- [.] Rule 2, all words, prefix, accents — `session_search.rs:27`, `messaging.rs:748`; diverges for words that end in punctuation (finding 1)
- [x] Rule 3, inner text — `messaging.rs:753`
- [x] Order by rule, relevance, activity, directory — `messaging.rs:770`
- [x] Activity time, ended and running — `messaging.rs:759-766`
- [x] Plain text, no errors — `session_search.rs:27`
- [x] Empty query keeps directory order — `messaging.rs:703`

`session-summary`, "The search index follows the stored summaries":

- [x] Create, regenerate, delete, cascades — `040_session_summaries_fts.sql:19`, `:24`, `:30`
- [x] Upgrade fill — `040_session_summaries_fts.sql:15`

What held under probing:

- Migration: a second run leaves one entry per summary, and stored rows are identical before and after. A failure at the end rolls back everything, summary writes still work, and the next run succeeds. Rows with an empty text, a NUL, invalid UTF-8 bytes, CJK, emoji and 2.4 MB of text all pass. `summary` is `NOT NULL` since 021, and 022 already removed orphans.
- Sync: an upsert with the same text keeps one entry; session and workspace cascades empty the index; writes work with `trusted_schema=off`; `VACUUM` does not break the link.
- Query: quotes, backslash, braces, a zero-width space, a lone punctuation mark, one word of 1,000,000 letters and 20,000 words raise no error.
- Lock time: a 30-word sentence takes 6 ms and 300 words take 67 ms on 5,000 summaries.
- Merge: `archive-workspaces` registers 039 at the same position 39. The plan and open task 5.4 cover it.

Contrived, no action: 20,000 one-letter words that all match hold the lock for about 4 s; a corrupt index would make summary writes and session deletes fail, because there is no rebuild at runtime.

## Harness entropy check

- Speculative abstractions: no. WHAT-comments: no (finding 3 is an inaccurate one). New dependencies: no.

## Verdict

FAIL — One Important finding: names such as C++ and C# return unrelated sessions, sometimes ahead of the right one, a regression from today's exact match. The fix is one condition in the query builder plus a test. The migration, the triggers and the order rules held under every probe.

---

---
type: review
feature: session-search-relevance
reviewer: security
reviewed_at: 2026-12-26T10:31:56-03:00
verdict: FAIL
---

# Review — session-search-relevance

## Diff scope

- Files changed: 4 tracked, 3 untracked code files (migration 040, `session_search.rs`, test module), plus change artifacts.
- `session_search.rs` was read again after the lead's punctuation edit; line numbers are from that version.
- Probes: SQLite 3.55.0 compiled from the `libsqlite3-sys` 0.41.0 source, with the real migration 040, on throwaway databases. The query builder was ported to Python. The probes ran at low priority on a busy machine, so times are indicative; the growth is what matters.
- Not run: cargo, the Rust tests, the app. `handoff/evidence.md` was not read.

## Important

1. [Important] `src-tauri/src/db/session_search.rs:24` — A long query from any agent holds the shared database lock for seconds to minutes, because nothing limits its size or its number of words. Severity: medium.
   - **Who and boundary:** a hostile agent that has only the MCP tool, which is marked read-only (`src-tauri/src/mcp/mod.rs:501`). It stops the user's window and the other sessions. An agent with an unrestricted shell can already kill the app, so the gain is for confined agents.
   - **Input:** the word `a` repeated, as `query`. Any words that match the summaries work. The only limit in the path is the 16 MiB frame (`src-tauri/src/mcp/transport.rs:22`).
   - **Result, measured for the SQL read alone:**

     | Words | Query size | Summaries that match | Time |
     |---|---|---|---|
     | 32 | 64 B | 5,000 | 0.05 s |
     | 512 | 1 KB | 5,000 | 4.7 s |
     | 5,000 | 10 KB | 200 | 19.5 s |
     | 20,000 | 40 KB | 20 | 17 s |
     | 100,000 | 200 KB | 20 | stopped at 45 s |
     | 200,000, no match | 600 KB | 0 of 200 | stopped at 45 s |

   - **Cause:** `bm25` compares every phrase again for each match (`fts5CacheInstArray` in the SQLite source), so the cost grows with the square of the words. The old substring search had no such cost.
   - **Effect:** the read runs inside `with_db` (`src-tauri/src/mcp/messaging.rs:736`), in the async dispatch with no timeout. Window commands such as `get_workspaces` (`src-tauri/src/commands/workspaces_sessions.rs:357`) wait for the same lock in a synchronous Tauri command, so the window freezes. The freeze itself was derived from the code, not run in the app. The agent can repeat the call.
   - **Relation to the adversarial review:** it listed 20,000 words as contrived, at about 4 s. With hostile agents in the trust model, and 10 KB enough on 200 summaries, it is a real case.
   - → Limit the text and the words before the expression is built, for example 1 KB and 32 different words. Limit both: one word such as `a-a-a-…` becomes a phrase with many tokens, so a word limit alone does not bound it. Within those limits the probes took 0.11 s or less on 5,000 summaries. Define in the spec what happens to the rest (ignored, no error), and add a test with an oversized query.
   - plan-covered: no (the plan only records that 20,000 words run without error)

## Nits

2. [Nit] `src-tauri/src/db/session_search.rs:13` — The result order can reveal whether a word is in a summary that `list_sessions` hides, because `bm25` counts all indexed summaries. Reproduced: visible A is `acquisition acquisition acquisition zebra` and visible B is `acquisition zebra zebra zebra`. For the query `acquisition zebra`, A and B have equal relevance when no hidden summary has either word. When one hidden summary contains `acquisition`, B comes first. The agent must first get both words into two visible summaries, and it learns one yes or no per word. Severity: low. → Accept and record it in the plan. To close it, compute relevance only over the visible sessions.
3. [Nit] `src-tauri/migrations/040_session_summaries_fts.sql:9` — A deleted or regenerated summary leaves its words in the index blocks. Reproduced: after the delete, a word that only that summary had is still in two live blocks, and it is still in the file after `VACUUM`. No MCP call returns it, and only the local user's processes that can read the database file see it, so no boundary is crossed today. It matters if the user shares or backs up the file. → Turn on the FTS5 `secure-delete` option in the migration. Probed: the word is then gone from the live blocks and from the file after `VACUUM`.

## Pass 2 — Security: what held

- **Query injection:** the expression is a bound parameter. Each word is quoted, inner quotes are doubled, and NUL and other control characters split words. The new prefix condition adds only a fixed `*` outside the quotes.
- **Result content:** no score, count or index text is returned. Results come only from the `list_sessions` list, so an entry of a hidden or deleted session never appears.
- **Hostile summary text:** it is indexed as data. Repeated words can raise its position, but `list_sessions` already shows the same text to the same agents.
- **Migration and triggers:** read only; the runner applies the file in one transaction, and the statements drop or change no existing table. The failure, repeat and cascade probes of the adversarial review were not repeated.
- **Errors:** a database error returns an error to the caller and does not fall back silently.

## Gate 4 — insecure defaults

PASS. The diff adds no secret, credential, environment fallback, permission, debug switch or cryptography. The search fails closed on a database error. The missing query limit is finding 1, not an insecure default.

## Harness entropy check

- Speculative abstractions: no. WHAT-comments: no. New dependencies: no.

## Verdict

FAIL — One Important finding: an unbounded query lets an agent with only a read-only tool block the database, and with it the window. The fix is a limit in the query builder plus a test. Query injection and result visibility held.
