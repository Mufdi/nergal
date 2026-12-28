## 1. The shared prompt and the diff reader

- [x] 1.1 Extract `isolated.rs` from the merged translation code (plan step 1). Refactor without a new test: the locked tests of FRI-797 stay green. Their only change is the second log subscriber that ends a false failure in parallel runs, with the lock renewed
- [x] 1.2 Test (Red), new `src/components/git/prGuideView.test.tsx` through the viewer: "A changed line that looks like a header shows" (the Guide half passes after 4.2)
- [x] 1.3 Move the parser to `src/lib/prDiff.ts` and fix it (plan step 2)

## 2. Backend: consent and reading

- [x] 2.1 Test (Red), new `src-tauri/src/commands/pr_guide_tests.rs`, with a fake `gh` and a model that counts calls: "A refused run sends nothing", "Consent withdrawn during a run stops it"
- [x] 2.2 Write `generate_pr_guide` with `check` before any read, and register the commands with their coverage rows
- [x] 2.3 Test (Red), same file: "The pull request moves while it is read", "Pull requests that cannot have a guide"
- [x] 2.4 Write the read with its deadline, retry and refusals
- [x] 2.5 Test (Red), same file: "The input is cut by file and in total", "The model gets data and no tools" (spawn plan and prompt text)
- [x] 2.6 Write the input builder and the instruction. Extra cases: a NUL byte, a first line longer than the room, 3,000 files

## 3. Backend: answer and limits

- [x] 3.1 Test (Red), `src-tauri/src/commands/pr_guide_tests.rs`: "Bad answers are rejected", "A long answer is cut to its limits", "A failure leaves no pull request text in the log" (captured log and message length)
- [x] 3.2 Write the answer parser, its limits and the error codes
- [x] 3.3 Test (Red), same file: "A run without an answer ends" (paused clock, the slot is free after), "Cancel stops the run" (both moments, and a wait for a slot; a unix fake `claude` proves that the process ends)
- [x] 3.4 Wire `cancel_pr_guide` and the time limits

## 4. The Guide view

- [x] 4.1 Test (Red), `src/components/git/prGuideView.test.tsx`, with the Tauri boundary mocked: "The guide shows sections in reading order", "Opening the guide costs nothing", "The guide has no annotations"
- [x] 4.2 Write `src/lib/prGuide.ts`, `src/stores/prGuide.ts`, `PrGuide.tsx`, the view strip and the switch with `G`
- [x] 4.3 Test (Red), same file: "Unknown, repeated and missing chunks", "Every file is named"
- [x] 4.4 Complete the sorting and `Other changes`
- [x] 4.5 Test (Red), same file: "The keys cross sections", "The hint bar follows the view", "PR viewer shows its keys"
- [x] 4.6 Wire the keys, the scroll after mount and the hint bar
- [x] 4.7 Test (Red), same file: "Explanations pass the markdown rules", "Each refusal shows its reason", "Chunks that the model did not read are marked"
- [x] 4.8 Wire the explanations, the notices with `Open Settings` and the reading marks

## 5. Between the two views

- [x] 5.1 Test (Red), `src/components/git/prGuideView.test.tsx`: "G opens the chunk in the Diff view and comes back", "A chunk is found in a newer diff", "A quoted file only changes the view"
- [x] 5.2 Write the lookup, and `Open in Diff`. Extra cases: the last chunk of the older diff that is no longer last; two equal chunks in one file; the Diff view failed to load while the guide shows
- [x] 5.3 Test (Red), same file: "A file opens in the Diff view", "The file picker opens in the Diff view", "A guide in memory costs nothing" (through the rows of the pull request list)
- [x] 5.4 Wire the file list of the full view, the picker rules and the mount from the list
- [x] 5.5 Test (Red), same file: "The end of a run leaves the focus alone", "A run does not touch the Diff view"
- [x] 5.6 Write the focus rule

## 6. Head commits, memory and size

- [x] 6.1 Test (Red), `src/components/git/prGuideView.test.tsx`: "A new head marks the guide as earlier", "A failed update keeps the guide"
- [x] 6.2 Add `head_ref_oid` to the list, and the notice with `Update guide`
- [x] 6.3 Test (Red), same file: "A large section starts collapsed", "A section with many chunks has pages"
- [x] 6.4 Add the start state of collapsed chunks and the pages

## 7. Frontend review fixes

- [x] 7.1 Test (Red), new `src/components/git/prGuideReview.test.tsx`: "The view buttons stay when the diff cannot load", "Space presses a button that the keyboard reached"
- [x] 7.2 `src/components/git/PrViewer.tsx`: loading and error states inside the body, and `Space` left to a focused button
- [x] 7.3 `src/components/git/PrGuide.tsx`: notices readable in the light theme, `role="alert"` on a failed run, a click does not center its chunk, no button for a section without chunks

## 8. Review fixes, round 1

- [x] 8.1 Test (Red), new `src-tauri/src/mcp/summary/mention_tests.rs`: "A path in the text attaches no file", "Other at signs reach the model unchanged"
- [x] 8.2 `src-tauri/src/mcp/summary/agent_cli.rs`: attachments disabled in the child, mentions broken in the content and restored in the answer (FRI-832)
- [x] 8.3 Test, new `src-tauri/src/commands/pr_guide_description_tests.rs` and `src/components/git/prGuideReviewTwo.test.tsx`: "A cut description is named"
- [x] 8.4 `src-tauri/src/commands/pr_guide.rs` and `src/components/git/PrGuide.tsx`: the note and the notice of a cut description
- [x] 8.5 `src/components/git/PrViewer.tsx`: the `M` hint hides on a draft

## 9. Verification

- [x] 9.1 Update `docs/patterns.md` §1.5 and §8 and `docs/architecture.md`
- [x] 9.2 `npx tsc --noEmit`, `npx vitest run` and `pnpm build`; the existing PR viewer tests stay unchanged and green
- [x] 9.3 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [ ] 9.4 Manual, isolated profile, summaries on with Claude Code: write the guide of a real pull request with 10 or more files. The order and the explanations help to read it
- [ ] 9.5 Manual: the view strip, sections and notices fit in a narrow right panel and in the full view
- [ ] 9.6 Manual: cancel a run. The `claude` process is gone from the process list
