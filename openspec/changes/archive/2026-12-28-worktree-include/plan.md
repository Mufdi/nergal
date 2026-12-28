# Plan: worktree-include

## Decisions

**D1. One helper makes every session worktree: git add, then the caller's check, then the list.** The helper takes the arguments of the add and a check as a closure. `create_worktree` passes an empty check. `add_worktree_for_branch` passes its HEAD check with its rollback, so a rejected worktree gets no copy. The three calls of today go through it (`src-tauri/src/worktree.rs:985`, `src-tauri/src/worktree.rs:997`, `src-tauri/src/worktree/local_branches.rs:339`). Alternative: call the copy from each session core. It lost because a new path could forget it. The temporary merge worktree (`src-tauri/src/worktree.rs:494`) keeps its own call.

**D2. The report leaves through a process-wide listener, set once at startup.** It copies the pattern of `set_change_listener` (`src-tauri/src/config.rs:324-342`). Alternative: return the report from `create_worktree`. It lost because five callers, the session type and locked tests would change. The copy function itself returns the report, so tests read it without the listener.

**D3. Git decides what is ignored, the `ignore` crate decides what the list matches.** Alternative: `git ls-files --exclude-from=.worktreeinclude`. It lost because git does not say which pattern matched, and the reach rule of the spec needs that. The crate is new here and brings `globset`. Pin `0.4.34`.

**D4. The copy runs before the function returns.** Alternative: a background copy. It lost because the agent would start without its `CLAUDE.md`. So the callers move off the main thread, and the limits keep the copy short. Four effects are accepted:

- After a create, the sidebar clears the name field and focuses the terminal (`src/components/layout/useSidebarController.ts:277-281`). A name typed for another session during the wait is lost. It is short text, and today the same clear runs after a frozen window.
- While a manual approval builds, its status reads `not_found` (`src-tauri/src/mcp/worktree_sessions.rs:213-222`). That gap exists today and grows with the copy. The outcome is still sent to the agent, and a repeated request needs a new approval.
- Two starts of one Linear or ClickUp item in the same second share a folder name, as today. The second is refused by the folder check or by the session check (`src-tauri/src/linear/mod.rs:653-657`, `src-tauri/src/linear/mod.rs:694-710`). Between the folder check of one call and the moment git makes the folder, both can pass. Then one session is stored, the other call fails, and that session may start before the copy ends. Unique names would close this gap and lose the guard.
  - Two different items in that second get two folders but one session id (`src-tauri/src/linear/mod.rs:672`, `src-tauri/src/clickup/mod.rs:931`). The second insert fails, its worktree is rolled back (`src-tauri/src/linear/mod.rs:717-726`), and the user sees the error.
- Quitting during a copy does not wait for it. The worktree and its branch can stay without a session, possibly with a cut-off file. Waiting in the shutdown cleanup lost because the window is a few seconds at most.
- The window takes input during a copy. The gate keeps a busy state for each request, and each item store refuses a second start of an item that is in progress. The sidebar row keeps its open field: a repeat there has to pass the agent picker again.
- The limits do not cover the search of an ignored folder. The session waits for it: `node_modules/.prisma/client/*.json` reads the names in all of `node_modules/`. The user named that folder, and the window stays free.

**D5. A copy, not `std::fs::copy`.** A new function in `src-tauri/src/fs_guard.rs` opens both ends with the existing walk that refuses links. `std::fs::copy` follows links and replaces files.

**D6. Two known differences from git.** The crate does not match `[[:digit:]]` classes and does not match `foo**/bar` as git does. Alternative: translate these patterns. It lost because both are rare in a list of local files, and a line with one of them copies nothing. Only a negated line (`!.env[[:digit:]]`) can copy more than git would: the exception does not apply. Braces are escaped before the crate sees a line, because there the difference would copy files that git does not name.

A search of an ignored folder reports a folder it cannot open only when that folder itself matches a line. So a matched file inside an unreadable folder of a searched folder is left out without a notice. Alternative: report every unreadable folder. It lost because container data would raise a notice on each new worktree.

**D7. Modes follow who could reach the original, not only the file bits.** A file gives up the class that its folder in the worktree lets in and the original folder keeps out, and a new folder follows the group rule of a file. A folder is made with a `mkdirat` that refuses an existing name and changed through its own descriptor. A worktree outside the canonical `.worktrees` gets no copy; the callers all create it there (`src-tauri/src/worktree.rs`, `src-tauri/src/worktree/local_branches.rs`). Alternative: copy every listed file as `0600`. It lost because scripts would lose their execute bit and shared setups their group. An access list on the copy counts too, because a default list on `.worktrees` adds users to each new file. Limits: access lists are seen only on Linux, and only the folders of the relative path are compared, not those above the two roots.

```mermaid
flowchart TD
  A[git worktree add ok] --> B{list present?}
  B -- no --> Z[return path]
  B -- link or unreadable --> R
  B -- yes --> C[git: ignored entries, folders collapsed]
  C --> D[match entries, apply limits]
  D --> E[drop: exists, or linked folder in worktree]
  E --> F[git check-ignore in the new worktree]
  F --> G[copy one by one]
  G --> R[report to listener if anything was left out]
  R --> Z
```

## Verified codebase facts

Code:

- `create_worktree` returns an existing folder without running git (`src-tauri/src/worktree.rs:980-982`), then tries with `-b` and again without it.
- Its callers: `src-tauri/src/commands/workspaces_sessions.rs:296`, `src-tauri/src/mcp/worktree_sessions.rs:1373`, `src-tauri/src/linear/mod.rs:661`, `src-tauri/src/clickup/mod.rs:917`. `add_worktree_for_branch` has one: `src-tauri/src/commands/branches.rs:292`.
- The first three and ClickUp drop the database lock before the call. `open_branch_session_core` holds only the branch lock of its repository (`src-tauri/src/commands/branches.rs:259`).
- These commands are synchronous, so they run on the main thread (`src-tauri/src/commands/shared.rs:3-4`): `create_session` (`src-tauri/src/commands/workspaces_sessions.rs:475`), `linear_spawn_worktree_with_issue` (`src-tauri/src/linear/mod.rs:609`), `clickup_spawn_worktree_with_task` (`src-tauri/src/clickup/mod.rs:865`), `approve_worktree_request` (`src-tauri/src/mcp/worktree_sessions.rs:1090`).
- Agent control already uses the blocking pool with `app.state` inside (`src-tauri/src/ctl/app_host.rs:176-204`, `src-tauri/src/ctl/app_host.rs:333-341`). `linear.spawn-worktree` goes through that route (`src-tauri/src/ctl/commands/integrations/linear_prompts.rs:226-235`).
- A workspace counts as git only when its folder has `.git` (`src-tauri/src/worktree.rs:337-339`), so the workspace folder is the repository root.
- `parent_of` opens each folder from `/` without following links and needs an absolute path (`src-tauri/src/fs_guard.rs:218-248`). `create_new_without_symlinks` fails with `AlreadyExists` (`src-tauri/src/fs_guard.rs:315-331`). Missing folders are made with `0755` and files with `0644` (`src-tauri/src/fs_guard.rs:186-205`). `is_symlink_refusal` does not tell a link from a file: `swapped` maps `ELOOP` and `ENOTDIR` to the same error (`src-tauri/src/fs_guard.rs:209-216`). `openat` gets a fixed mode of `0o644` (`src-tauri/src/fs_guard.rs:191`).
- The delete check reads `git status --porcelain` without `--ignored` (`src-tauri/src/worktree/loss.rs:155-169`).
- Toasts with an `id` replace only their own (`src/stores/toast.ts:7-9`). The event goes to the main window with `emit_to`, as `src-tauri/src/ctl/app_host.rs:77-78` does.

Git 2.34.1, probed in throwaway repositories:

- `git ls-files -z --others --ignored --exclude-standard --directory` prints an ignored folder as `name/` without entering it. With 100,000 files inside it took 2 ms.
- A folder that is not ignored but holds only ignored files is printed too, next to its entries (`sub/`, `sub/local.txt`, `sub/node_modules/`). An ignored folder never has entries below it.
- An ignored folder with a forced tracked file prints its untracked parts (`vendor/x/`).
- `git check-ignore -z --stdin` exits 1 when no path is ignored. A tracked path is not printed. One path beyond a link, or inside a submodule, makes it exit 128 for the whole batch.
- With a broken index, `worktree add` succeeds and `ls-files` exits 128. When a `post-checkout` hook breaks the index of the new worktree, the add exits 0 and `check-ignore` there exits 128.

`ignore` 0.4.34, `src/gitignore.rs` of the crate: `add_line` (line 463) takes one pattern. `matched_path_or_any_parents` (line 234) returns the last matching line, also for parents. It panics on an absolute path outside its root, so pass relative paths. `add` strips a leading BOM (lines 427-430) and `add_line` does not.

Claude Code documentation (page "Run parallel sessions with worktrees", read 2026-12-26): copy, only matching and ignored files, and the `**/` rule. It gives no limit and does not mention links.

## Execution order

1. `src-tauri/Cargo.toml`: add `ignore`.
2. `src-tauri/src/fs_guard.rs`: a function that copies one regular file to a new path.
   - Source: read-only, no-follow, non-blocking open, then refuse anything but a regular file.
   - Target, in two functions: one creates the new file with `0600` and returns it open, the other writes and then sets the source mode (`& 0o777`). The test of 3.5 reads the mode of the file that the first returns. The open helper gets a mode parameter; its other callers pass `0o644`. Permissions are checked at open, so a file born as `0644` would leak through a descriptor opened early. Unlink the target on any error after the create.
   - A third function makes one folder with a given mode: `parent_of` without creation, then `make_dir_at` (`src-tauri/src/fs_guard.rs:199-207`), which gets a mode parameter; its other caller passes `0o755`.
   - Non-unix: refuse a link by metadata at the target and its parent, then `create_new` or `create_dir`, without a mode.
3. `src-tauri/src/worktree/include.rs` (new): `apply(repo, worktree) -> Report`, with the limits as a parameter for its inner function. Canonicalize both roots first, because the walk refuses a linked ancestor.
   - **List**: `symlink_metadata`, then read. Strip a leading BOM. Skip an invalid line, as git does.
   - **Entries**: first drop each folder entry that has another entry below it. What stays is disjoint, so each file is reached once.
   - **Match**: for each entry, test its parents from the top and then itself. The topmost path that the list matches is the key of the match. Entries with the same key form one match. The limit charges it or leaves it out as one, and then the notice shows the key. Every other reason names the file or folder it applies to.
   - An entry that is a file and has no key does not qualify. For a folder without a key, build a matcher from the lines that reach it by the rule of the spec, plus the `!` lines. To test a line: for each of its names except the last that has no wildcard and equals the folder's own name, cut the line after that name, give it exactly one leading `/` (a line may already have one, and the crate strips only one), and match it against the folder path with the same crate. Search only when one line reaches, and give the found files keys in the same way.
   - Sort the matches by path bytes.
   - **Walk**: `walkdir` without following links. Skip any folder that has a `.git` entry, and `.worktrees` at the root. Name them in the report only when a key covers them, not during a search.
   - **Limits**: count while walking and stop at the first file over the budget. A left-out match uses no budget.
   - **Target checks**, in this order: the first parent that is not a folder, existing path, then one `check-ignore` for the rest. Read the file type of that parent with `symlink_metadata`: a link gives `symbolic link`, anything else `already in the worktree`. If the copy is refused later all the same, the reason is `could not be copied`. This order avoids the exit 128. Exit 1 means no path is ignored. Any other failure copies nothing and is a problem of the whole list, never `not ignored on this branch`. Feed stdin from a second thread, or both pipes can fill and block.
   - Make missing folders top-down with the folder function of step 2 and the mode of the source folder plus `0700`. The file walk then runs without its own folder creation, which would use `0755`.
   - Every error becomes a report line. No `?` leaves `apply`.
   - Log counts, names and reasons only.
4. `src-tauri/src/worktree.rs` and `src-tauri/src/worktree/local_branches.rs`: the helper of D1.
   - Risk: the new module sits in the shared `worktree.rs`. Mitigation: one `mod` line, the helper, two replaced calls.
5. The four commands become `async` and use `blocking` with an `AppHandle` clone. Their JS arguments stay the same. Use `queue_session_prompt_inner` (`src-tauri/src/pty.rs:2655`) inside the closure.
   - Risk: two fast calls can now overlap. The accepted case is in D4. Leave the slugs, ids and checks of the Linear and ClickUp commands as they are.
6. `src-tauri/src/lib.rs`, in `setup` beside `set_change_listener` (line 857): set the listener, which emits `worktree:include-skipped` to `main`. Payload: worktree name, `skipped: [{path, reason}]` with at most 5 items, `total`, and an optional `problem` text for the whole list.
7. `src/stores/worktreeInclude.ts` (new) with the texts and the listener; one line in `src/App.tsx`. Toast type `info`, id `worktree-include:<worktree name>`.
   - With `problem`: title `Files not copied to <name>`, text is the problem.
8. `README.md`: two sentences on `.worktreeinclude`. The second says: to copy files out of an ignored folder, write the name of that folder in the line.

Edge cases: if the branch turned a listed folder into a submodule, git refuses the whole check and nothing is copied; the notice says so. A disk that fills up gives one report line for each file that fails. A rolled back session can still leave its notice on screen. A name that is not valid UTF-8 is copied and shown with replacement characters.

## Builder coordination

- One Builder. Locked tests: check `openspec/changes/*/handoff/.red-tests`, archived ones included.
- `pr-branch` moves the body of `add_worktree_for_branch` into a function that takes folder and branch. The helper call goes inside that function, so sessions on a pull request get the copy. The branch that merges second adds a test for it.
- `archive-workspaces` and `fri-723` edit `src-tauri/src/worktree.rs` and `src-tauri/src/commands/workspaces_sessions.rs`. `picker-context` edits the latter and `src-tauri/src/lib.rs`. `fri-756` edits `src/App.tsx`. Keep those edits to the lines named above.
- `create_session` in `picker-context` may gain lines after the core call. They go inside the closure.
