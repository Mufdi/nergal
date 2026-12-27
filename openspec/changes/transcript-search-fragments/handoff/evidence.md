# Evidence: transcript-search-fragments

The 51 locked tests pass. `openspec validate`: valid (warnings: long requirement text).
`scenario-trace.py`: 52/54. The two it reports, "The caller's own conversation is searched" and "Only the caller's project is searched by default", have the tests `the_callers_own_conversation_is_searched` and `only_the_callers_project_is_searched_by_default`; the tool does not match the apostrophe.

Open: 4.6 (walk). 4.4 and 4.5 were run by the lead; their numbers are below. The builder read no real transcript.

## Suite

- `full-test` (last run): lib 5334 passed, 0 failed, 8 ignored; the integration binaries pass. The run before it had 1 real failure (`help_without_json_lists_one_command_per_line`: the new `search.global` summary passed the 200 character line) and 1 LOAD-SENSITIVE test that passed alone (`the_db_lock_is_free_while_the_engine_runs`). The summary was shortened.
- `clippy --all-targets -- -D warnings`: clean. `rtk proxy cargo fmt --check`: clean.
- `npx tsc --noEmit`: clean, after an offline `pnpm install` in the worktree. vitest not run: no TypeScript changed.
- After the last suite run only doc comments were removed.

## work-gates.sh ca8af627

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical; 3 added line(s) with env/secret reads, raw SQL or outbound fetch |
| 2. Red locks | PASS | 9 locked file(s), 0 edited by a later change |

## Deviations and choices to review

- No line pre-filter before the JSON parse: escapes, section removal and case folding can make the raw line differ from the text. The cheap filter runs on the extracted text: a message is masked only when it holds every word of the query.
- Only `<root>/<project>/<id>.jsonl` is listed, so saved tool results and subagent files deeper in a conversation folder are never opened.
- The `search.global` summary is one help line (200 characters), so it holds the two required limits only; the description of the fragments is on the `scopes` argument.
- The engine also gets the transcripts folder as a denied root, so a custom folder cannot answer raw lines through a workspace or vault scope. Skipped when the folder holds a searched root.
- A chain of scheme words before a value is followed at most 4 times.
- The `date` of a result is kept only when it reads as a date, and `project` passes the mask: both are transcript text.

## Task 4.4: real transcripts, `days_back` 365, release build, warm cache (2026-12-26, before the review fixes)

| Query | Seconds | Conversations | Matches | Masked and inspected | With a detector finding |
|---|---|---|---|---|---|
| `deploy` | 11.1 | 820 of 820 | 1123 | 1137 | 100 |
| `the` | 21.6 | 820 of 820 | 12727 | 12809 | 694 |

Under the 45 s limit. A cold cache was not measured.

## Task 4.5: filters against gitleaks 8.30.1, 34 invented samples, one per format

- Neither filter found, gitleaks did: `hf_`, `dop_v1_`, `shpat_`, Slack webhook address (4 formats, added in the fix round).
- Only the detector: age secret key (the mask has it now). Only the mask: `curl -u`, address with user info, Twilio key.
- Nothing finds: 64 hex characters with no name, and a password in prose (accepted).
- The filters find and gitleaks does not: Google OAuth, OpenAI project key, Supabase, Telegram, password assignment, address with user info.

## Review fix round (base a753184e)

- Added 4 new test files, all locked. Red before the code: 14 of 18 failed; 4 passed as guards (three asterisks, what the detector must not report, credentials on both sides, and the detector prefixes, whose body was then shortened so that only a prefix rule can report it).
- Accented text: the cause was ours. A Unicode word boundary (`\b`) in the shared shapes and in the `Bearer` rule made the regex engine leave its fast path. The mask now compiles its own copy of the shared shapes with ASCII boundaries; `mask_text` does not change. 200 KB in a debug build: shared shapes 1.14 s before, the whole mask 0.13 s after (ASCII 0.15 s).
- A tie between an archived and a visible folder goes to the visible one.
- `hf_` needs 20 letters and digits and `pypi-` 20 characters, so names such as `hf_hub_download` stay.
- Still open, listed in the spec: table cells, words or a dash in place of a separator.
- The server instructions are longer than 2048 characters already before this round, and no test limits them. The new sentence sits before the field notes.
- `full-test`: lib 5352 passed, 0 failed, 8 ignored; the integration binaries pass. `clippy --all-targets -- -D warnings` and `rtk proxy cargo fmt --check`: clean. `openspec validate`: valid. `scenario-trace.py`: 66/68 (the same two apostrophe names). After the run one doc comment was removed. No TypeScript changed.
- `work-gates.sh ca8af627`: Deps SKIP; 6a, 6b, 6c, 6d PASS; B5 security reviewer REQUIRED (risk_tier critical; 10 lines); Red locks PASS (13 files).

## Second security round

The rewritten mask left two leaks around backticks and one path rule. Three tests seen red, then green; 169 affected tests and clippy pass. A year of real transcripts, counts only: 15 to 17 s, 820 conversations.

Gate 6b warns about one `#[ignore]`: the measurement test of task 4.4, which needs a folder given by hand.

## Walk (task 4.6)

Installed build, isolated profile, invented transcripts, 2026-12-26:

- Fragments for user text, assistant text and a Bash command, three per conversation at most.
- From a session of one project: only its own hits. From outside a session without `all_projects`: `invalid_args`.
- A tool result, a thinking block, a password, a database password and an invented key never show; a search for each value gives 0.
- A conversation of 30 days ago shows only with `days_back` 60. An archived workspace shows nothing, with `all_projects` too.
- The window's search panel has only the vault scope, so it never shows transcripts; it still lists the vault notes.
