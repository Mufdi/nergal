# Plan: pr-review-guide

## Decisions

```mermaid
stateDiagram-v2
  [*] --> Empty
  Empty --> Running: Write guide
  Running --> Shown: answer accepted
  Running --> Empty: cancel or error, no earlier guide
  Running --> Earlier: cancel or error, earlier guide kept
  Shown --> Earlier: listed head differs
  Earlier --> Running: Update guide
```

- **D1. The guide owns a frozen snapshot.** One entry per pull request holds head, diff text, sections, reading marks, active chunk and toggled chunks. The Guide view renders only that entry. It never reads or writes the diff cache of the Diff view. Alternative: sort the guide again over the newest diff. It lost: two writers of one diff need rules for waiting versions, and five review rounds kept finding holes in them.
- **D2. One backend command reads the pull request itself.** It reads title, body and head with `gh pr view`, the diff with `gh pr diff`, then the head again. Two different heads mean one retry, then `moved`. Alternative: the webview sends its cached diff. It lost: that text has no head, and the webview would choose what leaves the machine.
- **D3. A chunk number is the position of a line that starts with `@@`, counted from 1.** Inside a diff, content lines start with a space, `+`, `-` or a backslash, so no content can add a number. Rust and TypeScript use this one rule. Alternative: ids by path and line. It lost: longer answers and more invalid references.
- **D4. The frontend sorts chunks into sections, in one pure function.** The backend checks the shape and cuts the sizes. The frontend already parses the diff, so sorting in Rust would need a second parser there.
- **D5. The two views meet only in a lookup.** It finds a guide chunk in the parsed diff of the Diff view by file plus typed lines, without line numbers or the `@@` label. The rule is one: it acts only when the Diff view lists the same file name, else only the view changes. A quoted file has no such name there today, so it falls under that rule without a special case. It ignores empty context lines at the end of a chunk, because the parser adds one to the last chunk. Among equal chunks of a file it takes the same position, else the last one. Alternative: open the file only. It lost: long files lose the place.
- **D6. Memory, not a table.** Alternative: SQLite. It lost: a migration, cleanup with the workspace and private code on disk, to save one call after a restart.
- **D7. The active chunk decides the open section and its page.** So the active chunk is always mounted and no second state exists. Alternative: free open and close of sections. It lost: it mounts many diffs at once, which is worse for FRI-826.
- **D8. `G` is a local viewer key,** like `A`, `O` and `M`. Alternative: a registry shortcut. It lost: the key has meaning only in this viewer.
- **D9. Notices show in the view, not as toasts.** Toasts go to the notification history, and an error can repeat diff text.
- **D10. `GhBin` runs with a deadline.** Alternative: no limit, as `get_pr_diff`. It lost: a hung `gh` would leave the run open.

### Extraction from FRI-797

Decided: FRI-797 lands its logic in `src-tauri/src/mcp/summary/translate.rs`. This change moves the shared part to `src-tauri/src/mcp/summary/isolated.rs` as its first step, without an edit to the locked tests of FRI-797. The module offers:

- `begin(request_id)`: registers the run before the first await and returns a guard that removes it on drop. `cancel(request_id)` marks it, and ends the slot wait and the model call at once.
- `check(project_path)`: the refusal, without a process or a network call.
- `run_isolated_prompt(guard, project_path, instruction, label, content)`: refuses content over 100,000 bytes or a cancelled guard, and waits for a slot at most 120 seconds. Only with the slot in hand it loads the config, repeats the check with it and calls the backend with that same copy, for at most 120 seconds. Translation calls `check` before it, so its early refusals stay.
- Error codes: `off`, `project_off`, `needs_tool_free`, `not_configured`, `too_large`, `busy`, `timeout`, `cancelled`, `failed`. Each caller keeps its own words. Only `failed` carries provider text, at most 200 characters. The log gets the code only.
- An environment trait for config, default agent command, API key, slots and model call, so no test reads the real config or starts the real `claude`.

The locked tests of FRI-797 implement its trait `TranslateEnv` in one block, with those five methods and `session_project`. So that trait keeps its methods and its path. A small private adapter in `translate.rs` passes them to the trait of `isolated.rs`. The model call of the new trait takes the label; the adapter drops it, because translation sets its own. `TranslateError` and `cancel_translation` also keep their paths. This was read in unfinished code: check it again when FRI-797 is merged.

## Verified codebase facts (do not re-assume)

Viewer:

- `parsePrDiff` numbers chunks from 0 at each line that starts with `@@`: `src/components/git/PrViewer.tsx:93-172`. It skips every line that starts with `--- ` or `+++ `, also inside a chunk: `src/components/git/PrViewer.tsx:117-131`. The empty text after the last line break becomes a context line of the last chunk: `src/components/git/PrViewer.tsx:161-167`. A header with a quoted name matches no pattern and leaves the previous file as owner: `src/components/git/PrViewer.tsx:102-115`.
- Lines, chunks, active chunk and collapsed chunks are local state of each mounted viewer; the selected file is an atom per pull request: `src/components/git/PrViewer.tsx:270-281`, `src/stores/git.ts:322`.
- The active chunk snaps only when the selected file does not hold it: `src/components/git/PrViewer.tsx:424-429`. So file and chunk set in one handler stay together.
- `navigateHunk` scrolls to a row that must already be mounted: `src/components/git/PrViewer.tsx:486-500`.
- A failed background refresh replaces the whole viewer with the error screen, and so does the first load: `src/components/git/PrViewer.tsx:910-936`.
- Keys go through `prViewerKeyAction`, whose tests pass a context with fixed fields: `src/lib/prViewerKeys.ts:15-50`, `src/lib/prViewerKeys.test.ts:12`. New context fields are optional. The listener is on the window: `src/components/git/PrViewer.tsx:773-855`.
- Two document events reach the viewer, the file picker and "apply annotations": `src/components/git/PrViewer.tsx:859-888`. Every opening from the list mounts the viewer with the picker open: `src/components/git/chips/PrsChip.tsx:170-171`, `src/components/git/chips/PrsChip.tsx:236`, `src/components/git/chips/PrsChip.tsx:269`.
- The full view mounts a second viewer while the first stays mounted: `src/components/zen/ZenMode.tsx:164-189`. A click in its file list moves the keys to the list: `src/components/zen/ZenMode.tsx:181`, `src/components/git/PrViewer.tsx:319-321`. The list writes the selected file in two places: `src/components/zen/ZenMode.tsx:374-380`, `src/components/zen/ZenMode.tsx:413`.
- The pull request list refreshes every 60 seconds while the git panel is mounted: `src/components/git/GitPanel.tsx:236-246`. Each entry has `fetchedAt`, set when the answer arrives: `src/stores/git.ts:138-144`, `src/components/git/GitPanel.tsx:172`.
- `MarkdownView` replaces remote images with `gateRemoteImages`: `src/components/plan/MarkdownView.tsx:195-206`. It has no raw HTML plugin: `src/components/plan/MarkdownView.tsx:120-121`. Links open only http, https, mailto and tel: `src/components/ui/ExternalMarkdownLink.tsx:16-25`. An `obsidian://` link takes another path (`src/components/plan/MarkdownView.tsx:157-175`), and the backend accepts only the opening of a note: `src-tauri/src/commands/obsidian.rs:64-90`.
- A two-button view strip with `aria-pressed` exists: `src/components/editor/MarkdownPreview.tsx:14-45`.
- Settings open on a section through two atoms: `src/App.tsx:224-225`. The summary fields are in section `mcp`: `src/components/settings/SettingsPanel.tsx:2190`.
- `withBoundedEntry` keeps the newest entries of a record: `src/lib/boundedRecord.ts:4-16`.

Backend:

- `list_prs` asks for fixed fields without the head commit: `src-tauri/src/commands/ship_pr.rs:46-59`. Its row is also the answer of the agent command `pr.list`: `src-tauri/src/ctl/commands/git_files/ship.rs:161-166`. `headRefOid` is a field of `gh pr list` and `gh pr view` (checked with `--help`), and `src-tauri/src/commands/pr_branch.rs:86-112` already reads it.
- `get_pr_diff` is synchronous and has no limit: `src-tauri/src/commands/ship_pr.rs:102-131`. A new command must be async and use `blocking`: `src-tauri/src/commands/shared.rs:5-13`.
- `GhBin` with a deadline stops the process on unix, caps each stream at 1 MiB plus 1 byte and sets `truncated` and `timed_out`: `src-tauri/src/worktree.rs:225`, `src-tauri/src/worktree.rs:267-286`.
- The repository path comes from `workspace_repo`: `src-tauri/src/commands/ship_pr.rs:21-26`. The project opt-out takes that path: `src-tauri/src/config.rs:798-807`.
- The prompt is one argument of the process: `src-tauri/src/mcp/summary/agent_cli.rs:112`. Linux limits one argument to 131,072 bytes, and an argument with a NUL byte fails to spawn.
- `claude` gets no tools, no MCP servers and no saved session: `src-tauri/src/mcp/summary/agent_cli.rs:80-90`. A dropped call kills the child and removes its folder: `src-tauri/src/mcp/summary/agent_cli.rs:134-144`.
- Tests drive `gh` with a fake script: `src-tauri/src/commands/ship_pr_core_tests.rs:240-248`.
- Each Tauri command needs one coverage row: `src-tauri/src/ctl/coverage.rs:12`. `open_pr_branch_session` is a viewer button marked as not for agents: `src-tauri/src/ctl/coverage.rs:439-442`.

## Execution order

1. `src-tauri/src/mcp/summary/isolated.rs`: the extraction above. Risk: a regression in translation. Mitigation: its locked tests run unchanged.
2. `src/lib/prDiff.ts` (new): move the parser, its types and the file and count helpers out of the viewer. The Diff view changes in one point: after `diff --git`, header lines are skipped only until the first `@@`. Each chunk gets a second field, the own name of its file. For a quoted name that is the text after `diff --git `; the Diff view keeps the owner it shows today, which is empty when the quoted file is the first one. The guide groups and counts by the own name. The lookup compares that name with the owner in the Diff view. The parser also returns the files without chunks, by own name. The guide parses its text without the final line break. Risk: another change in the Diff view. Mitigation: it does not read the new field; the fix of quoted names there is not part of this change.
3. `src-tauri/src/commands/pr_guide.rs` (new): `generate_pr_guide(request_id, workspace_id, pr_number)` and `cancel_pr_guide(request_id)`. The core takes the database, a `GhBin` and the environment of `isolated.rs`, so tests count model calls.
   - Order: `begin`, `check`, the reads in `blocking` with one 60 second deadline, the `empty` and `too_large` checks (compare the length too, because the cap is unix only), input, prompt, answer. A cancel or a withdrawn consent during the reads is seen by `run_isolated_prompt`.
   - Input: title, description, then each file in diff order with one line for its name and kind of change (at most 200 bytes), and each chunk after a `[chunk n]` line. Cuts and ranges of missing chunks have their own line. These marker lines share an allowance of 12,000 bytes; a chunk whose marker has no room is not read, and files without a line end as "and N more files". So the content stays under 100,000 bytes. The size of a chunk includes its `@@` line. Ties keep diff order. Control characters other than tab and line feed become a space.
   - Instruction: core changes first, low-signal ones last; why each part exists; plain English; JSON only; the data warning.
   - Answer: a typed parse. A chunk that is not a positive whole number is dropped. Without any chunk that exists and was read, the code is `bad_answer`.
   - Result: head, diff text, sections, and the numbers of chunks partly read and not read.
   - Own codes: `empty`, `moved`, `bad_answer`, `github`. `github` shows the first line of the `gh` error, at most 200 characters, or "GitHub did not answer in 60 seconds." `busy` reads "Other AI summaries are running. Try again."
   - Risk: private code leaves without consent. Mitigation: `check` runs before any read, and tests assert zero `gh` and model calls.
4. `src-tauri/src/commands/ship_pr.rs`: add `headRefOid` to the list as `head_ref_oid`, empty when missing, so no row is dropped. The TypeScript field is optional, because fixtures build the type. Register the two commands with `NotAgentFacing` coverage rows ("the user's click spends their quota").
5. `src/lib/prGuide.ts` (new, pure): sorting (D4), reading order, pages, start state of collapsed chunks, the lookup (D5), and whether a guide is for an earlier version. That is so when the listed head is not empty, differs from the guide's, and its list arrived after the guide did. A list read that started earlier and arrives later can show the notice until the next refresh, at most 60 seconds. That is accepted.
6. `src/stores/prGuide.ts` (new): atoms per pull request for the guide (8 entries), job, error and view, plus the actions write and cancel. The action owns the promise, so a run survives an unmount. It sets the job before the first await, so a double press starts one run. It drops the result of a job that is no longer the current one. An accepted guide replaces the entry whole; its active chunk is the first one.
7. `src/components/git/PrGuide.tsx` (new): sections, notices, buttons and its own chunk render, with `Open in Diff` on each chunk. It shares only the row of one code line with the Diff view. Explanations use `MarkdownView` with `gateRemoteImages`; titles are text. The active section title carries `aria-expanded`. The running state uses `role="status"` and `PulseDots`. `Previous chunks` and `Next chunks` make the first chunk of that page active. The active chunk scrolls into view in an effect, after it is mounted.
8. `src/components/git/PrViewer.tsx`: the view strip in the header, and `PrGuide` in place of the diff rows inside the same scroll container.
   - In the Guide view hide the file bar and the annotation part of the footer, ignore the apply event, and pass the guide's counts to `prViewerKeyAction`. The error and loading screens show only in the Diff view.
   - `G` and `Open in Diff` use the parsed lines of this viewer. They set view, file and active chunk in one handler, and an effect scrolls after the rows are mounted.
   - A file pick in `src/components/zen/ZenMode.tsx` (both places) and the picker event set the Diff view. The picker shows and takes keys only while the shared view is Diff, and each mounted viewer closes its own picker when that view becomes Guide. A mount opens it only when the remembered view is Diff.
   - Focus: remember the last focused control of the viewer. After a commit that removed it, when the body has the focus, focus the scroll container. It stays mounted in every state.
   - Risk: the Diff view regresses. Mitigation: its rows, state and refresh stay as they are, and the existing viewer tests run unchanged.
9. `src/lib/prViewerKeys.ts`: `toggle-view` for `KeyG` after the modifier check, without Shift or repeat; no `annotate` in the Guide view.
10. Docs: `docs/patterns.md` §1.5 and §8 (`G` in the PR viewer), `docs/architecture.md` (the new files).

Security verdicts, no extra code:

- Text in a pull request can still steer the wording and the order. It cannot hide a chunk, run a tool or change a line on screen, and the view names the author as AI.
- A link in an explanation needs a click, as with Linear text today. It reaches only the browser, the mail client, the phone handler or a note in Obsidian.
- A diff can hold a secret. It is already on GitHub, and the button says what is sent.
- The process list shows the prompt while the CLI runs, as with summaries today.

## Builder coordination

- Step 1 starts after FRI-797 is merged. Steps 2, 5 and 9 do not need the backend.
- Steps 7 and 8 belong to one Builder.
