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

- [x] 4.1 Test (Red), `src/components/git/prGuideView.test.tsx`, with the Tauri boundary mocked: "The guide shows sections in reading order", "The guide has no annotations"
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

## 9. Revision 2: the backend

- [x] 9.1 Test (Red), Rust: the description read (deadline, cut, empty body, no text in the log), an old config file without the field reads as on, "An agent asks before it turns the setting on"
- [x] 9.2 The locked helpers: the setting off in `prGuideWorld.tsx`, a fake `get_pr_description` in `prGuideTauri.ts`, "The setting is off" in place of "Opening the guide costs nothing"; ruling and new hashes in `.red-tests`
- [x] 9.3 `get_pr_description`, the config field and its agent key

## 10. Revision 2: sections

- [x] 10.1 Test (Red): "Lock files leave the section of the model", "Names that only look generated stay", "A pull request with only lock files"
- [x] 10.2 `generatedFiles.ts` and the section
- [x] 10.3 Test (Red): "The bar walks the sections", "V marks the open section", "Marks follow the same code into a new guide", "Files without text do not stop the walk"
- [x] 10.4 The bar, the marks, `V` and the hint
- [x] 10.5 Test (Red): "Copy diff of an earlier guide"
- [x] 10.6 `Copy diff` per section

## 11. Revision 2: no wait

- [x] 11.1 Test (Red): "The changes show while the guide is written", "The place stays when the guide arrives", "The diff fails while the guide is written", "The place is found by its lines", "A refresh keeps the place", "An update opens at the first chunk"
- [x] 11.2 `All changes` and the hand over
- [x] 11.3 Test (Red): "The description shows on top", "A description is untrusted", "The description cannot load", "A hostile description stays in its place", "A cut description says so"
- [x] 11.4 The description

## 12. Revision 2: the guide writes itself

- [x] 12.1 Test (Red): "Opening the guide starts one run", "Only the user's switch starts a run", "The setting is off", "A cancel or an error does not start again", "The automatic run passes the same checks"
- [x] 12.2 The trigger, the setting and the help text
- [x] 12.3 Test (Red): "One press translates the text of the guide", "A new guide shows its original text", "The shortcut counts once in the full view", "An open code fence hides nothing", "An update without a new description changes nothing"
- [x] 12.4 The translate button and its notice

## 13. Security review, round 2

- [x] 13.1 Test (Red): "HTML inside a list does not hide what follows"
- [x] 13.2 The estimate of the render time takes a line as HTML only when it starts at the first column
- [x] 13.3 Test (Red): "A character without a shape shows its mark", "The header of the pull request shows its marks", and the same characters in the input of the model
- [x] 13.4 The longer list in the viewer, the model input and the terminal notices; marks in the title and the branches
- [x] 13.5 Test (Red): "Only a line ending changed", "A title that imitates one of Nergal"
- [x] 13.6 The line ending counts in the comparison of chunks; the word `AI` beside the title of each section of the model

## 14. Verification

- [x] 14.1 Update `docs/patterns.md` §1.5 and §8 and `docs/architecture.md`
- [x] 14.2 `npx tsc --noEmit`, `npx vitest run` and `pnpm build`; the existing PR viewer tests stay unchanged and green
- [x] 14.3 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [x] 14.4 Manual, isolated profile, summaries on with Claude Code: write the guide of a real pull request with 10 or more files. The order and the explanations help to read it
- [x] 14.5 Manual: the view strip, sections and notices fit in a narrow right panel and in the full view
- [x] 14.6 Manual: cancel a run. The `claude` process is gone from the process list
- [x] 14.7 Revision 2: tsc, vitest, build and the Rust gates again
- [x] 14.8 Revision 2, sandbox with a simulated model: the guide writes itself, the changes show meanwhile, the bar stays in view, a long description, dark and light, a narrow panel and the full view

## 15. The deb15 review

- [x] 15.1 Test (Red): "U updates an earlier guide", "The copy keys of the guide"
- [x] 15.2 Add `U`, `C` and `Shift+C` to the viewer keys, with their hints
- [x] 15.3 Full-width notice for an earlier guide; each section in its own frame; a stronger mark on the active chunk
- [x] 15.4 Test (Red): "The wheel over the bar of a chunk"
- [x] 15.5 A vertical wheel over the horizontal scrollbar of a chunk scrolls the guide
