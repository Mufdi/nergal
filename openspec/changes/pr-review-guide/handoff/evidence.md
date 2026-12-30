# Evidence: frontend of pr-review-guide

## Verification

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run` | 441 files, 3514 tests, all passed. The log holds one happy-dom iframe notice from `ArtifactsPanel.test.tsx` |
| `pnpm build` | built |
| `git hash-object` against `handoff/.red-tests` | the 5 locked files are unchanged |
| `openspec validate pr-review-guide` | valid; only "requirement text is very long" warnings on the delta spec |

Existing PR viewer tests are unedited and green. No mistake was found in the locked files. No cargo command ran.

## Added tests

- `src/lib/prGuide.test.ts`: the lookup of the last chunk of an older diff, and equal chunks in one file (task 5.2).
- `src/components/git/prGuideViewLoad.test.tsx`: the Diff view failed to load while the guide shows (task 5.2).

## Deviations from the plan

- The guide entry keeps the parsed chunks of its diff, not the diff text. Nothing reads the text again.
- Coming back to the Diff view by any route scrolls to its active chunk, not only after `G` or `Open in Diff`.
- A file name shows again when the files of a section alternate, so each chunk stays under its own file.
- Task 6.2: the frontend did the `head_ref_oid` type and the notice; the list command sends the field since the backend part.

## Open

- Tasks 9.4 to 9.6 need a walk.
- Only a walk can prove: the scroll to the active chunk, the fit of the view strip, notices and chunk headers in a narrow panel and the full view, `event.code` of `G` under WebKitGTK, focus rings, and the cost of a page of 100 chunks.

# Evidence: backend of pr-review-guide

## Verification

| Command | Result |
|---|---|
| `cargo test --lib pr_guide -- --test-threads=1` | 22 passed |
| `cargo test --lib translate` | 28 passed |
| Whole suite (`full-test`) | main library 5453 passed, 0 failed, 8 ignored |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `npx tsc --noEmit` | clean |
| `npx vitest run src/components/git src/lib` | 171 files, 1591 tests, all passed |
| `git hash-object` against `handoff/.red-tests` | the guide and translation test files are unchanged |

## One flaky locked test

`a_failure_leaves_no_pull_request_text_in_the_log` fails at `pr_guide_tests.rs:802` in 5 of 6 parallel runs of the guide tests alone. It passes with one test thread and passed in the whole suite. The subscriber of the test is local to its thread. While it is the only one, `tracing` takes the interest of a new callsite from the thread that reaches it first, so another test can switch the warning off for this one. Keeping a second `tracing::Dispatch` alive inside the test would fix it.

## Deviations from the plan

- A chunk with room for its `@@` line only counts as not read, and the chunks after it in the same file can still be read. The control case of "Pull requests that cannot have a guide" needs that.
- The notes about cut and missing chunks are two lines at the end of the input. Their room is 8 bytes per listed chunk, taken from the allowance of the marker lines.
- The app environment (`AppEnv`) lives in `isolated.rs`; the one of translation wraps it. `TranslateError` is an alias of the shared error.

## Only a walk can prove

A real `gh` and a real model: the usefulness of the guide, `gh pr view --json title,body,headRefOid` on a real pull request, the API key backend with the keyring, and that cancel ends the `claude` process inside the app.

## Log tests

`a_failure_leaves_no_pull_request_text_in_the_log` failed in 5 of 6 parallel runs: with one thread-local subscriber alive, another test that reaches the warning first registers it as disabled. The test now keeps a second subscriber alive (8 parallel runs green), and so does the same test of the translation. Assertions unchanged, locks renewed.

## Gates (work-gates.sh)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | manifest changed (package.json pnpm-lock.yaml ); no auditor for it — compare with the base before blocking |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 2 suppression/skip line(s) — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 8 locked file(s), 0 edited by a later change |

```
6b bar weakening:
+#[allow(clippy::type_complexity)]
+src-tauri/src/commands/pr_guide.rs:#[allow(clippy::type_complexity)]
```

6b: `type_complexity` is allowed in two test modules only, for the result type of the fake command runner. 5: `package.json` comes from FRI-797.

# Evidence: review fixes, round 1 and 2

| Command | Result |
|---|---|
| Whole Rust suite | 5456 passed, 0 failed, 8 ignored |
| `cargo clippy -- -D warnings`, `cargo fmt --check` | clean |
| `npx tsc --noEmit`, `pnpm build` | clean, built |
| `npx vitest run` | 453 files, 3593 tests, all passed |
| scenario-trace | 40 of 40 |

- `a_path_in_the_text_attaches_no_file` failed before the fix (the variable was not set).
- The reviewer proved with the real CLI, an empty home and a local fake API that the variable alone stops every form. The mark alone missed a mention after four CJK punctuation marks. The mark now follows every `@` that does not come after a letter or a digit.

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | the manifest change comes from the base branch, none here |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | `clippy::type_complexity` on two test modules, for their tuple fixtures |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PASS | round 1 and 2, findings fixed |
| 2. Red locks | PASS | 11 locked files, 0 edited by a later change |

## Revision 2: locked frontend helpers (task 9.2)

| File | Old hash | New hash | Reason |
|---|---|---|---|
| `src/components/git/prGuideView.test.tsx` | `d57b0057546eeba4341c4e9371ba9fb59f83b42d` | `6169d8bb4d22a1fe7a9c35d084c3a610b393e092` | revision 2: "The setting is off" replaces "Opening the guide costs nothing"; the translation notice adds a second `status` region, so the running state is read by its text |
| `src/test/prGuideWorld.tsx` | `c0da7c330b2f8c6668c40595b263d91dc0af9e9f` | `80ede4765aad9aba5d9486f0a31e96094ac8e055` | revision 2: the existing tests were written for the setting off, so `resetWorld` sets `pr_guide_auto` to false |
| `src/test/prGuideTauri.ts` | `69c1d4163e6574ffc875d279a898378d8ebf899f` | `dfd86ce33a8f74deae829b8dbef86f21c5dddd64` | revision 2: the viewer reads the description, so the fake answers `get_pr_description` with an empty one |

## Revision 2: frontend (tasks 10.2, 10.4, 10.6, 11.2, 11.4, 12.2, 12.4)

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run src/components/{diff,git,plan,settings,zen,editor,notices} src/stores src/lib src/hooks src/styles --maxWorkers=3` | 392 files, 3078 tests, all passed |
| `npx vite build` into a scratch folder | built |
| `git hash-object` against every `.red-tests` | all match, with the two rulings below |

### Locked files changed by a ruling of the lead

| File | Old hash | New hash | Reason |
|---|---|---|---|
| `src/components/git/prGuideSections.test.tsx` | `12665254186ace157070490ea69843998e9ea3a3` | `3308f44ed865c3ffcd524daeb699ccf2a4404ba9` | the last `V` went to the text field that still had the focus; a `blur()` before the two clicks takes it out, no assertion changed |
| `src/test/prGuideWorld.tsx` | `80ede4765aad9aba5d9486f0a31e96094ac8e055` | `40646b2fd43ad412e4d5b8ec6ef71187984dc12e` | a run starts by itself only once the saved config is known, so `resetWorld` sets `configLoadedAtom` to true |

### Two fixes after the first report

- No run starts by itself before `configLoadedAtom`, and the config that arrives starts none. Red first: `prGuideConfigLoad.test.tsx` and one case of `prGuide.test.ts`.
- `buildDiffModel` started a file after a CR, U+2028 or U+2029 inside a changed line, so `Copy diff` and the viewed marks could take the wrong part. A file now starts only at the start of the text or after a line feed. Red first: `src/lib/diffModelParts.test.ts`. No other multiline regex reads diff text in the files of the diff views and the guide.

### Choices beyond the plan

- The description comes first, then the state of the run, then the bar and the sections.
- After a failed read, the last good description stays and "Could not load the description." with `Retry` shows above it.
- The bar shows beside `All changes` only when there is a second section, and without the count of reviewed ones.
- `Translate` sits beside the view buttons and its notice above the scroll area, so both stay in view. The button waits for the first read of the description, which would change the document right after a press.
- The switch of the setting saves at once, like the switches beside it, and goes back with a toast when the save fails.
- A chunk that differs only in the mark "No newline at end of file" does not keep its reviewed mark.
- The first chunk does not scroll into view when the view opens, or the description would leave the screen.
- Chunks show no count of unchanged lines, because the previous chunk of the file can sit in another section.

### Added tests

`src/lib/prGuideSections.test.ts` (every chunk exactly once, marks), `src/stores/prGuide.test.ts` (no start with the setting off or unknown, late and failed descriptions), `src/components/settings/prGuideSettingSave.test.tsx`.

### Not verified

Only a webview can show: the sticky bar and the scroll margin, the cut at 240 px with `Show more`, the smooth scroll when a guide arrives, the fit in a narrow panel, focus rings, light and dark, and the time that a description just under the render budget takes.

## Revision 2: the Rust side (tasks 9.1 and 9.3)

| Command | Result |
|---|---|
| `GIT_CONFIG_GLOBAL=/dev/null cargo test` | 5528 passed, 0 failed, 8 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `git hash-object` of every file in `.red-tests` | all match |

- `get_pr_description` (`src-tauri/src/commands/pr_guide.rs`) reads only `body`, on a blocking thread, under one 60 second deadline. The guide and the description share the read of `gh pr view` and the deadline helper.
- `pr_guide_auto` (`src-tauri/src/config.rs`) is owned by the frontend, so it is not in `BACKEND_OWNED_CONFIG_KEYS`. A payload of `save_config` without it keeps the value on disk: `the_guide_setting_is_saved_and_survives_a_payload_without_it` in `config_misc.rs`. A payload that names an old value would still win, as for each frontend-owned key; the Settings panel sends only the changed keys.
- The agent key is destructive when turned on (`src-tauri/src/ctl/commands/settable.rs`). Free mode skips the dialog, as for each key of that class.
- Not verified: a real `gh`, and the macOS and Windows checks of CI. Off unix `GhBin` ignores its deadline, as it does for the guide.

## Revision 2: review findings M1 and M2

Tests: `src/components/git/prViewerPanel.test.tsx`. Before the fixes 7 of its cases failed: `G`, `J`, `V`, `A` and `M` on a sidebar row, and both cases of the newer diff.

- **M1.** Outside the full view, the whole key handler of `PrViewer` needs a target inside the panel or `focusZoneAtom` at `panel`. A viewer mounted outside any panel is not gated: only locked tests mount it so, and they send the keys to `body`.
- **M1, the file picker.** Its shortcut works from every zone, and the picker reads its keys in the same handler. Opening it from another zone now moves the zone and the focus to the viewer.
- **M2.** The viewer takes a newer cache text through `nextShown`, without another read. The panel does it when the full view closes, not while it is covered: nothing can act on it there, and the scenario "A refresh keeps the place" asks each view to keep its own diff while both are open.

## Security fixes: the Rust half (L2, L3, and the model input of M2 and M4)

New tests in `src-tauri/src/commands/pr_guide_untrusted_tests.rs`. Five of the seven failed on the old code; the other two guard against a fix that goes too far.

| Finding | Change in `src-tauri/src/commands/pr_guide.rs` | Test |
|---|---|---|
| L2 | A model title equal to a title of Nergal, without regard to case, spaces and punctuation, arrives as `AI: <title>`. The run is not refused, because an honest model can also choose "Other changes" | `a_reserved_title_from_the_model_is_marked` |
| L2 | `[chunk n]` in the title, the description, file names and code reaches the model as `(chunk n]`. An index such as `a[chunk + 1]` stays | `a_chunk_marker_of_the_author_does_not_reach_the_model`, `code_that_indexes_with_a_chunk_keeps_its_brackets` |
| L3 | The name comes from the header lines that hold one name, else from the two equal halves of the `diff --git` line | `a_file_name_with_the_separator_of_the_header_is_read_whole`, `a_changed_line_that_looks_like_a_header_does_not_rename_its_file` |
| M2 | A renamed file keeps "mode changed" in the model input; the rename used to erase it | `a_renamed_file_keeps_its_other_changes_in_the_input` |
| M4 | Invisible and bidi characters of the author reach the model as U+FFFD: the list of `src-tauri/src/terminal/alerts.rs` plus the tag letters U+E0000 to U+E007F | `invisible_characters_of_the_author_are_visible_to_the_model` |

- M2 in the viewer: TypeScript reads how each file changed from the diff text, so Rust sends no field for it. The text of the generated section is in `src/lib/prGuide.ts`.
- Not covered: a title that uses look-alike letters of another alphabet, and a file name that git quotes, which keeps its raw form when only the `diff --git` line names it.

## Review and security fixes: the frontend half

New tests: `src/lib/markdown/previewGuard.test.ts`, `src/lib/prGuideTrust.test.ts`, `src/components/git/prGuideTrust.test.tsx`. Against the code before these fixes, 36 of 67 cases failed, one of them in `prGuideNoWait.test.tsx`, which was changed for a ruling that is now withdrawn and is back to its locked content. The rest are controls that have to pass on both sides. The two `Show less` cases came later: the one that has to scroll failed before its fix, the other is a control.

Locked test changed with the lead's approval: the text of the generated section in `prGuideSections.test.tsx`, because a file name does not prove that a tool wrote the file (M2). Old hash `3308f44ed865c3ffcd524daeb699ccf2a4404ba9`, new hash `bf1db91b98f78b8bba4bb888f49b2b0f3b4ac232`.

| Finding | Change |
|---|---|
| Review L3 | A guide that arrives does not scroll while part of the description is in view and the first chunk was active |
| H1 | `previewGuard.ts` estimates the render time from the shapes that micromark reads again and again. Limit for a description: 300 ms. For a file: 4 seconds, above the old limits, which stay. More than 100 levels of quotes, lists or footnotes is refused in both |
| M1 | A mark is carried only with the same files without chunks and the same headers |
| M2 | New text of the generated section, both names of a rename have to match, and each file shows its state |
| M3 | `G` starts a run only from the viewer, or from no element with the panel zone active. From another control of the panel it only switches the view |
| M4 | `HiddenChars.tsx` puts each hidden character in a box one column wide. The character stays in the text, so copy, selection and digests do not change. Same list as the model input |
| Walk, `Show less` | Brings the start of the description into view, without animation, when it is above the visible part |
| L1, L3, L4, L5 | Frame and label of the description, names read from the lines that hold one name, plain links in an explanation, its own error boundary |

Times in node with production React, best of three, on a loaded machine (the same text varies by a factor of about 2):

| Text | Real | File preview | Description |
|---|---|---|---|
| README of 64 KiB | 209 to 308 ms | shows | refused, estimate 477 ms |
| README of 256 KiB | 1.7 s | shows | over its size limit |
| Table of 300 rows and 4 columns, 32 KB | 171 to 246 ms | shows | shows |
| Table of 300 rows and 8 columns, 57 KB | 222 to 355 ms | refused by the limit that existed | refused |
| 300 commits with links, 34 KB | 99 to 153 ms | shows | shows |

The fuzz script joined random markdown pieces and rendered the largest text that the guard lets through, in runs of one minute. It found shapes that the report does not name, all refused now: nested footnote definitions (12 KB took 24 s), stray `]`, open `<!--`, escaped backticks, words after an open `[`, plain lines after a quote, many quotes, headings underlined with `=` and nested lists. In the last run the slowest text that passed as a description took 410 ms on the loaded machine.

- The estimate is not a proof. A shape that the fuzz did not find can still be slow.
- Not verified: the look of the marks, the frame and the file states in a webview, and render times in WebKitGTK.

## Gates of the final tree (2026-12-29)

`work-gates.sh 2eace046^ pr-review-guide`, on `8ce9c2e6`. The range also holds the other changes of the batch.

| Gate | Result | Detail |
|------|--------|--------|
| 1-3. Project gates | PASS | cargo test 5542, clippy and fmt clean, vitest 4201, tsc and vite build clean; again after the round 2 fixes: cargo test 5548, vitest 4233 |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PASS | round 1 on `6a2bf848`, round 2 on `6a2bf848..8f718f8d` plus the fixes of its findings; nothing open |
| 2. Red locks | PASS | 22 locked file(s), 0 edited by a later change |

## Security round 2 and its fixes (2026-12-29)

Range `6a2bf848..8f718f8d`. H2, M1, M2, M3 and L1 to L5 of round 1 were confirmed as fixed. Four findings were open, all fixed test first (27 cases failed before the fixes) and verified by the same reviewer.

| Finding | Severity | Fix |
|---|---|---|
| H1. An indented HTML tag after a list item switched the render estimate off: a 6 KB table took 4 to 11 s, a larger one ran out of memory | High | A line counts as HTML only when it starts at the first column |
| M4. Invisible characters without a mark, among them U+3164, a valid JavaScript identifier; no marks in the title and branches | Medium | Longer list in the viewer, the model input and the terminal notices; marks in the title and branches of the header |
| N1. A change of only the line ending kept the reviewed mark | Low | The line ending counts in the comparison. It shows no mark, because a CRLF line shows without its carriage return |
| N2. A title with a look-alike letter passed for one of Nergal | Low | Every section of the model shows `AI` |

- The new estimate against 11,818 real Markdown files: no new refusal, as a file or as a description. Fuzz by the reviewer, 65 s with a new seed: no bypass.
- `pr_guide_untrusted_tests.rs` (not locked) used U+2029 as an example of ordinary text. It is now in the hidden list, and emoji with their selector took its place.
- Known limit: the footer hints and the merge dialog name the branches without marks. The header shows the same names with them.
- Sandbox walk of the packaged app, all pass: `AI` only beside sections of the model (narrow panel, full view, dark and light), marks in the title, its tooltip and the branch, the hostile description refused at once with `j` still moving, an ordinary description whole.
