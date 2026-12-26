# Evidence: transcript-search-fragments

The 51 locked tests pass. `openspec validate`: valid (warnings: long requirement text).
`scenario-trace.py`: 52/54. The two it reports, "The caller's own conversation is searched" and "Only the caller's project is searched by default", have the tests `the_callers_own_conversation_is_searched` and `only_the_callers_project_is_searched_by_default`; the tool does not match the apostrophe.

Open: 4.4 (the ignored test `measure_the_transcript_search` reads `NERGAL_MEASURE_TRANSCRIPTS`, optional `NERGAL_MEASURE_QUERY`, and prints counts and seconds only; run it with `--release`), 4.5, 4.6. No real transcript was read.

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
