## Build

Commands run in the worktree and the tail of their real output.

- `cd src-tauri && cargo clippy --all-targets -- -D warnings`: `Finished dev profile [unoptimized + debuginfo] target(s)`, no warnings from the crate.
- `cd src-tauri && cargo test`: `test result: FAILED. 2540 passed; 1 failed; 6 ignored; 0 measured; 0 filtered out`. The one failure is the locked Red test `terminal::session::search_tests::stable_rows_survive_new_output` (see Deviations). The 6 ignored are the 5 pre-existing plus the new timing spike.
- `cd src-tauri && rtk proxy cargo fmt --check`: no output (clean). Touched files were formatted with `rustfmt --edition 2024 --config skip_children=true <file>`.
- `pnpm exec tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files  192 passed (192)`, `Tests  2014 passed (2014)`.
- `openspec validate terminal-clipboard-search`: valid, only the existing "requirement text very long" warnings.

### Lock-budget spike (task 3.8), release build, LTO off, 16 codegen units

Test: `search_spike_lock_budget` in `src-tauri/src/terminal/session_search_spike_tests.rs` (`#[ignore]`), 10,000 rows of 200 columns.

- Single-lock `collect_logical_lines`: 64.17 ms, 85.80 ms and 69.12 ms in three runs (noisy machine). Over the 10 ms budget, so task 3.8b was implemented.
- `find_matches` off the lock: 25.30 ms, 32.72 ms, 25.29 ms.
- Chunked copy at 1,000 rows per chunk: longest lock hold 10.08 ms (11 chunks), at the budget edge.
- Chunked copy at 500 rows per chunk (shipped): longest lock hold 3.90 ms over 21 chunks, total 71.76 ms. Command: `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo test --release --lib search_spike -- --ignored --nocapture` printed `test result: ok. 1 passed`.

### Task 3.8b

`collect_logical_lines_chunked` in `src-tauri/src/terminal/session.rs`, used by `terminal_search`. New tests (written here, not locked) in `src-tauri/src/terminal/session_search_chunk_tests.rs`: chunked equals single-lock copy, a wrapped chain across a chunk boundary stays one line, a column change between chunks restarts with the new epoch, rows evicted between chunks are skipped without panic, repeated column changes fall back to one full-lock copy.

### Deviations

- `stable_rows_survive_new_output` (locked Red, `session_search_tests.rs:136-143`) contradicts its own spec scenario and cannot pass with a correct implementation. It writes `lines(20)` (`line1` to `line20`), searches `line3`, then appends `lines(5)` (`line1` to `line5`, which contains a new `line3` row) and asserts the match list is identical. The appended output legitimately adds a second match (`[(2,0,4)]` before, `[(2,0,4),(22,0,4)]` after). The spec only requires the old row to stay valid; the test should compare against `before` plus the new match, or search a query the appended lines do not contain. Task 3.1 stays unchecked for this reason.
- Chunk size is 500 rows instead of the 1,000 of design D5, because 1,000 measured 10.08 ms (over the 10 ms gate) and 500 measured 3.90 ms.
- `terminal_clipboard_write` now takes an `AppHandle` (Tauri injects it, the frontend call is unchanged) to reach the single ordered clipboard worker.
- Walk tasks 8.4 to 8.7 are not run (manual).

## Ruling and gates (orchestrator, base 79a491fe)
- Red conflict: `stable_rows_survive_new_output` asserted identical match lists although the appended output legitimately adds a match. Ruled against the spec scenario (only the old stable row must stay valid): the test now asserts the old matches are an unchanged prefix of the new list. Re-locked. Passes.
- work-gates.sh: 5 SKIP, 6a PASS, 6b PASS, 6c PASS, 6d PASS, Red locks PASS (12 files). B5 security REQUIRED by path match: covered by the batch security review (OSC 52 clipboard write is a real boundary).
- Builder: clippy clean, cargo 2540 passed + the ruled test, fmt clean, tsc clean, vitest 192 files / 2014 tests.

## Review fixes

Each logic fix started with a test that failed first.

- Important 1 (case toggle): `terminalFindCase.test.ts` red with `controller.isCaseSensitive is not a function` (2 failed). Fix: `close()` resets `caseSensitive` with the query, `isCaseSensitive()` added, `TerminalFindBar` initializes its toggle from it. Green: 2 passed.
- Important 2 (clipboard queue): `pty_clipboard_queue_tests.rs` red, 3 failed: writes `[slow, a, b, c]` instead of `[slow, c]`; `[slow, a, b, mine, d, e]` instead of `[slow, mine, e]`; five `Blocked` events instead of one. Fix: the worker drains and coalesces pending jobs after every write (`coalesce_clipboard_jobs`). Green: 3 passed, and the locked `pty_clipboard_tests.rs` still pass. Design D1 updated.
- Nit 1 (`session_id`): `outcomes_carry_the_session_that_produced_them` and `the_event_payload_has_session_id_and_outcome` did not compile before `start_session_clipboard_worker`, `ClipboardJob::FromSession` and `clipboard_payload` existed; green after. Listener type in `src/stores/hooks.ts` updated.
- Nit 3 (alt screen per chunk): `session_search_alt_chunk_tests.rs` red (`assertion failed: chunked.alt_screen`); `ChunkState` now carries `alt_screen` and a change restarts like an epoch change. Green.
- Nit 5 (`trimEnd`): `lineSelectTrim.test.ts` red for a wrapped row with real blanks followed by an empty row (blanks lost); fix trims only the last row. Green.
- Nit 4 (container listeners under the bar): `isFindBarEvent` (`findBarEvent.test.ts`) guards `mousemove` (clears the hover instead of underlining) and `contextmenu` (native menu kept). Pure predicate tested; the DOM wiring is a walk item (9.8).
- Nit 2 (spike numbers): recorded in design D5 and tasks 3.8b.
- Missing scenario tests: extracted pure helpers in `findBarEvent.ts` and wired them into the real paths, tested in `findBarEventReview.test.ts` (click on the bar, keys and Tab, Escape refocus, scroll indicator, hidden-terminal focus guard) and `terminalFindShell.test.ts` (aux shell session id). Double click is already covered by `wordRange.test.ts`. Backend resolution of an aux shell id and the DOM wiring need the live app: task 9.8.

## Security review fixes
- Security nit 1 (OSC 52 toast): red `names the session that wrote to the clipboard` and `does not share dedupe between writers or with the anonymous copy toast` in `src/stores/terminalClipboardWriter.test.ts` (4 failures before, the toast read "Copied to clipboard" and ignored the writer); green after `clipboardNotice` took a `writer` and keyed dedupe by writer plus outcome. `hooks.ts` passes the session name ("A terminal" without one).

## Frontend review and walk fixes (2026-12-21)

Red f2d733c6 (failed by assertion first), build on top. Checks: tsc clean; pnpm test 300 files, 2659 passed; cargo clippy --all-targets -D warnings clean (known pulldown-cmark manifest warning only); cargo test --lib 4830 passed, 0 failed, 6 ignored; --test and --doc ok; rtk proxy cargo fmt --check clean; openspec validate valid. `work gates f2d733c6 terminal-clipboard-search`: 6a, 6b, 6c, 6d PASS; 2 PASS (locks unchanged).

VER1-1 (verify, 2026-12-21): the find bar passed the React synthetic event, which has no `isComposing`; `findBarKeyInput` reads `nativeEvent.isComposing` or keyCode 229. Red 94f90bc5 (findBarImeWiring.test.ts, 2 failed by assertion first). tsc clean; pnpm test 301 files, 2662 passed.

Screenshot check 11.3 on the installed deb of 756b88ec (2026-12-21): Tab-cycled Match case and Close show the focus ring; Enter on Close closes the bar; the bar fits a ~400 px pane.

## Walk fix round 2 (2026-12-21)

Red c5dd7585 (failed by assertion first; test-writer report: 16 failing across the four changes), build on top. Checks: tsc clean; pnpm test 307 files, 2705 passed; no Rust touched. Gates (base 67d163f7):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 16 locked file(s) unchanged |

## Walk fix round 3 re-checks (2026-12-21)
- D1 PASS: quake shell scrolled back shows "Scrolled — type or press End to return"; End returns to the live bottom; with find open the pill reads "Scrolled — Esc closes search, then End returns"; Esc then End returns.
