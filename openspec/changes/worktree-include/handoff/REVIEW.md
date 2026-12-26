---
type: review
feature: worktree-include
reviewer: adversarial
reviewed_at: 2026-12-26
verdict: FAIL
---

# Review — worktree-include (FRI-777)

## Diff scope

- 14 tracked files (+423 / -154) plus `include.rs` (556 lines), `worktree_include_tests.rs`, `worktreeInclude.ts` and its test. Base 2a57fb46.
- Not read: `handoff/evidence.md`. Not run: any cargo command, the test suites, the app. Nothing below was reproduced in the built app.
- How each finding was checked is stated in it: "probed" (git 2.34.1 in throwaway repositories, or ripgrep), or "by reading".

## Important

1. [Important] `src-tauri/src/worktree/include.rs:317-322` — The search of an ignored folder reports every folder it cannot open, even when no line matches it. Input: git ignores `data/`, the list holds `data/seed.json`, and `data/pg/` belongs to a container with mode 0700. Result: `data/seed.json` is copied, and each new worktree still raises `1 item not copied to X: data/pg (permission denied)`. The proposal says the notice appears only when a matched file was left out, and the spec's notice is for "something left out". By reading (the error branch calls `skip_walk_error` with no match test); the unreadable subfolder was probed only with `find`. → In `search`, ignore walk errors, or report one only when the error path itself has a key in the list. Errors under a key are already reported by `measure`. plan-covered: no (step 3 says "every error becomes a report line", without this case)

2. [Important] `src-tauri/src/worktree/include.rs:178-185` — `{`, `}` and `,` are treated as alternatives, which gitignore syntax does not have. The spec asks for gitignore syntax and the proposal wants one file to serve Claude Code too. Inputs and results, compared with `git check-ignore`:
   - `.env.{local,test}`: git matches only a file with that literal name; the crate matches `.env.local` and `.env.test`, so files with secrets that the list does not name in gitignore terms are copied.
   - `{{cookiecutter.slug}}/.env`: git matches the file in that folder; the crate does not, so it is silently not copied. `reaches` (line 218) has the same fault.

   Probed with ripgrep 13, which uses an older version of the crate; in the pinned pair, `globset` 0.4.22 `src/glob.rs:880-881` still opens an alternative on every unescaped `{`. The same probe showed two rarer differences: `a[[:digit:]]` and `foo**/bar` match in git and not in the crate. → Escape unescaped `{` and `}` outside `[...]` before `add_line`, in `matcher`, so both uses get it. Add a case to the line tables. plan-covered: no

3. [Important] `src/components/worktree/WorktreeGate.tsx:286` (unchanged file, new behaviour from `src-tauri/src/mcp/worktree_sessions.rs:1089`) — Approving one request now erases the edit of another. Input: requests A and B are pending; approve A; while A builds, press E on B and rewrite its prompt. When A finishes, `setDraft(null)` runs without looking at whose draft it is, and the text typed for B is gone. Before the change the build ran on the main thread, so the window could not take that input. D4 accepts losing a session name, not an edited prompt. By reading. → `setDraft((d) => (d?.id === req.id ? null : d))`. `setBusyId(null)` on lines 287 and 296 needs the same test: with two approvals in flight, the first to end enables the buttons of the other, and a second click shows `request is no longer pending`. plan-covered: no

4. [Important] `src/stores/linear.ts:845`, `src/stores/clickup.ts:578` (unchanged files, new behaviour from `src-tauri/src/linear/mod.rs:608` and `src-tauri/src/clickup/mod.rs:864`) — A second start of the same item, one second or more after the first, makes a second worktree and session. Input: press W on an issue while the list makes the copy take 3 seconds; nothing on screen says that work is running, so press W again. The slug and session id carry only the second (`derive_worktree_slug`), so they differ and every check passes. Result: two worktrees, two sessions bound to one issue, and two agents started with the same prompt. D4 covers only two starts in the same second. A key pressed during the old freeze may also have been delivered afterwards, so this may not be wholly new, but the window now accepts it at once and gives no sign of progress. By reading. → Keep a set of item ids in flight in the two actions and ignore a repeat, ideally with a "Creating worktree" state. The new session row in the sidebar has the same gap: its field stays open with the name during the wait, although a repeat there must pass the agent picker again. plan-covered: no (only the same-second case)

## Nits

5. [Nit] `src-tauri/src/worktree/include.rs:141-146` — A folder that ignores itself through its own `.gitignore` holding `*` (as virtual environments and several tool caches do) is never copied. Probed: git lists its files in the main folder, and `check-ignore` in the new worktree prints none, because that `.gitignore` is not there yet. This follows the spec's safety rule, but `not ignored on this branch` misleads, since no branch change helps. → State the limit in the README or the spec.

6. [Nit] `src/stores/linear.ts:863`, `src/stores/clickup.ts:592` — After the wait, the action closes whichever detail is open, not the one it was started from. Open another issue during the copy and it closes, and focus goes to the terminal. → Compare the open id with `issueId` / `taskId`.

7. [Nit] `src-tauri/src/commands/workspaces_sessions.rs:485` and the other three commands — Quitting during the copy no longer waits for it. The worktree and its `nergal/` branch stay without a session, possibly with a cut-off file, although the spec says a failed file leaves no partial copy. The branch then counts as in use, so it cannot be opened from the branch list. By reading; the window is a few seconds at most. → Record it as accepted in D4, or wait for running creations in `shutdown_cleanup`.

8. [Nit] `src-tauri/src/worktree/include.rs:173` — One byte that is not UTF-8, such as an accented letter in a Latin-1 comment, makes the whole list `could not be read`. Git reads such a file. The plan accepts names that are not valid UTF-8 but does not mention the list. By reading. → Read bytes and convert each line, skipping a bad one.

## Checked and found correct

- CRLF, BOM, trailing spaces, escaped `\!` and `\#`, anchors, `**`, negation below a matched folder: 38 patterns against 19 paths gave no other difference than those in finding 2 and a trailing tab, which the crate trims.
- `core.quotePath` cannot change the paths, because both git calls use `-z`. `--exclude-standard` and `check-ignore` both read the global excludes file and `info/exclude`.
- `ls-files --directory` lists `mixed/.env` alone when the folder also holds untracked files, and does not enter a nested repository.
- Database lock: all four paths release it before the copy. The branch lock is held during the copy of `open_branch_session`; that command and `delete_local_branch` run on the blocking pool.
- Workspace delete during the copy: if the delete ends first, the insert fails on the foreign key and the worktree is removed; if the insert comes first, the delete keeps the workspace with `created during the deletion`.
- `fs_guard`: the callers that existed before still pass `0o644` for files and `0o755` for folders.
- In the sidebar, a failed creation shows nothing (`useSidebarController.ts:282`, empty `catch`). This was so before the change, so it is not counted.

## Compliance (spec requirements)

| Requirement | Code |
|---|---|
| A new worktree gets the ignored files the project lists | `include.rs:115`, `:225`, `:259`. Gitignore syntax: finding 2 |
| A pattern reaches into an ignored folder only when it names it | `include.rs:203`, `:293` |
| Other repositories and worktrees are never copied | `include.rs:270-271`, `:335`, `:395` |
| The copy never replaces a file and never leaves the repository | `include.rs:423`, `:442`, `:485`; `fs_guard.rs` `copy_file_without_symlinks`, `set_original_mode`, `make_folder_without_symlinks` |
| The copy has a limit | `include.rs:18`, `:346`, `:370` |
| A failed copy never costs the worktree | `include.rs:62`; `lib.rs:862`; `worktreeInclude.ts:14`. False notice: finding 1 |
| Every new session worktree gets the copy | `worktree.rs:1010`, used at `:990`, `:998` and `local_branches.rs:356`; four `async` commands. Findings 3 and 4 are side effects |
| Copied files do not count as work | `loss.rs:155` (status without ignored files), pinned by `a_worktree_with_copies_is_not_at_risk` |

No requirement lacks code. Tasks 8.4 (CI) and 8.5 (walk) are open.

## Harness entropy check

- Speculative abstractions: no. WHAT comments: none worth removing. New dependency: `ignore` (with `globset`), decided in D3.

## For the security reviewer

- `make_folder_without_symlinks` reads and sets the mode by path after the no-follow creation, so that step follows links.
- The rule for a copy that lands in another group is applied to files, not to the folders made for them.

## Verdict

FAIL — The core copy matches the spec by reading and the git probes. Findings 1 and 2 are small divergences in the matcher and the notice; findings 3 and 4 come from the window staying usable during the wait. All four have local fixes.

---
type: review
feature: worktree-include
reviewer: security
reviewed_at: 2026-12-26T11:05:04-03:00
verdict: FAIL
---

# Review — worktree-include (FRI-777, security)

## Diff scope

- Base `2a57fb46`, uncommitted. Tracked: 18 files, +556 / -179, plus the untracked files (`include.rs`, the TS store, tests). Not read: `handoff/evidence.md`, and the test files.

## Trust model used

- Repository content (`.worktreeinclude`, `.gitignore`, links, tracked folders) can come from a branch the user did not write. It runs nothing by itself.
- Other local users and groups exist and have only what the mode bits and ACLs give them.
- The agent in a worktree runs as the user. It can already read the main folder, so a copy that only the agent can read crosses no boundary.

## Method

No cargo and no test run, as instructed. The findings come from reading the source, plus throwaway repositories with invented content and real git 2.34.1. The probe repeated the syscalls of `make_folder_without_symlinks`, `copy_file_without_symlinks` and `set_original_mode` in Python: **it is an emulation, not the Rust binary**. Reader access is deduced from owner, group and mode; I did not log in as a second user.

## Important

1. [Important] `src-tauri/src/worktree/include.rs:126` — a committed `.worktrees` link sends the copied secrets out of the repository.
   - Input: a branch that commits `.worktrees` as a link to a folder outside the repository, a `.gitignore` with `.env`, and a `.worktreeinclude` with `.env`. The user clones it (or checks it out where no `.worktrees` exists yet), puts a `.env` in place and creates a session worktree. `.worktrees/nergal` as a link works the same way.
   - Boundary: repository content to the user's private files, then to any local user who can reach the link target.
   - Result: `git worktree add` follows the link. `apply` then canonicalizes the worktree path, so the no-follow walk starts after the link and accepts the outside folder. A `.env` with the usual mode `0644`, which a `0700` clone protected, becomes readable in the target. A `.env` with `0600` stays private.
   - Checked: clone `0700`, `.worktrees` linked to a `0777` folder. The add exited 0, `check-ignore` accepted the file, and the copy was at `<target>/nergal/s/.env` with mode `0644`, below folders that others can search. No caller checks for the link. `src-tauri/src/worktree/reclaim.rs:94-102` already refuses a `.worktrees` or `nergal` that is not a real folder.
   - Smallest fix: after line 126, return a list problem (for example `the worktree folder is outside the repository`) unless the canonical worktree starts with `repo.join(".worktrees")`, where `repo` is the canonical root. The worktree is still created; only the copy stops. A user who links `.worktrees` to another disk on purpose loses the copy and gets the notice, so the spec needs that sentence.
   - plan-covered: no (the requirement title says the copy "never leaves the repository", but plan step 3 canonicalizes both roots and does not consider this link)

2. [Important] `src-tauri/src/worktree/include.rs:537` — a file that only its folder protected becomes readable, because the folder in the worktree is more open. The file keeps `0644` in both cases below. This breaks "A copied file SHALL NOT be readable by more users than its original at any moment".
   - Boundary: the user's private files to another local group (case a) or to every local user who can reach the repository (case b).
   - Case a, new folder in another group (`src-tauri/src/worktree/include.rs:552`, `src-tauri/src/fs_guard.rs:454`). Input: a shared repository with the setgid bit and group `devs`, and an ignored, listed `secrets/` with mode `0750` and the user's own group. Result: the copy of `secrets/` has mode `0750` but group `devs`, so `devs` can enter it and read `key.txt`. `folder_mode` keeps the group bits and never compares groups. **So yes: the group rule of `set_original_mode` must also cover the folders.**
   - Case b, folder that git made. Input: a tracked `config/` that the user closed with `0700`, and an ignored, listed `config/local.env` with `0644`. Git does not keep folder modes, so the worktree has `config/` with `0755` or `0775`. `make_folders` skips an existing folder at line 542. Result: everyone who can reach the repository can read `config/local.env`. The same happens when the branch tracks any file in a folder that is private and untracked in the main folder.
   - Checked: both cases with umask `022` and `002`. Case a gave `drwxr-s--- plugdev secrets` with `-rw-r--r-- key.txt`, from `drwxr-x--- felipe`. Case b gave `drwxr-xr-x config` with `-rw-r--r-- local.env`, from `drwx------`.
   - Limit: a repository below a home folder that others cannot search is not affected.
   - Smallest fix: (a) after `mkdirat`, compare the group of the new folder with the original and apply the same rule as for files. (b) For each folder of `rel`, when the folder in the worktree gives group or others a search bit that the original denies, clear the bits of that class in the file mode. Applying (b) only when the worktree folder is wider keeps the scenario "Permissions are kept" (`secrets` `0700`, `key.txt` `0644`) valid.
   - plan-covered: yes

## Nits

3. [Nit] `src-tauri/src/fs_guard.rs:459` — `make_folder_without_symlinks` reads and sets the mode by path, and `make_dir_at` accepts `EEXIST`.
   - Input: another member of a group that can write in the worktree folder (shared repository, umask `002`). This user creates the folder name between the check at `include.rs:542` and the `mkdirat`, with a mode such as `0077`. Between lines 459 and 462 the user swaps it for a link to a folder of the victim.
   - Boundary and result: another local user makes Nergal run `chmod 0777` on a folder that the victim owns.
   - Checked: the steps run in that order changed a `0700` folder to `0777`. I did not win the two races against a live process, which is why this is a nit.
   - Fix: refuse `EEXIST` in this function, so the bits always come from our own `mkdirat`. Then open the new folder with `O_NOFOLLOW` from the parent descriptor and change the mode through that descriptor.

4. [Nit] `src-tauri/src/fs_guard.rs:410` — the group bits of a file with an ACL are the ACL mask, not the rights of the group.
   - Input: an ignored, listed file with mode `0600` and `setfacl -m u:<name>:r`. `stat` then shows `0640`.
   - Boundary and result: the copy has no ACL and a real `group::r--`, so the owning group can read a file whose original has `group::---`.
   - Checked with `getfacl` on both files. It has no effect where the user's group has no other member, the default on Ubuntu.
   - Fix: when the source has a `system.posix_acl_access` attribute, treat it as a file from another group (group gets what others get).

## Checked and correct

- **Links in the source**: `ls-files` prints a link as a file, `measure` skips it, and the open walks from `/` with `O_NOFOLLOW` on each name. A link swapped in after the check makes the copy fail.
- **Links in the destination, below the worktree root**: `blocker` reports them, and the create uses `O_EXCL` and `O_NOFOLLOW` from a parent descriptor. An existing file is never replaced. Only the root itself is open to finding 1.
- **File birth mode**: `0600` first, content next, final mode last through the descriptor. No early reader. The group rule for files is right, and set-id bits are dropped.
- **Paths**: names come from git, relative and without `..`; `parent_of` refuses anything else. Git never lists `.git`. `.worktrees` at the root and each folder with a `.git` entry are left out, also inside a matched folder.
- **What git would pick up**: `check-ignore` runs in the new worktree, so a branch that does not ignore the file gets no copy. A `./` prefix stops pathspec magic. Any exit code other than 0 or 1 copies nothing.
- **A committed list by itself**: it selects only files that are ignored and untracked in the main folder and puts them at the same relative path for the same user. Without finding 1 or 2, no new reader appears.
- **Special, sparse and growing files**: the type is checked in the walk and again on the open descriptor, and `O_NONBLOCK` stops a FIFO from blocking. The limit uses the apparent size, and `take(max + 1)` caps a growing file and removes the partial copy.
- **Braces**: outside a class they are escaped, inside a class they are already literal, and `class_end` finds the same closing bracket as the crate in the forms I traced by reading. I found no line that matches more than intended.
- **Notices and logs**: names, fixed reasons and counts only. No file content and no git error text. The toast gets plain strings and I found no raw HTML in the toaster; the log uses the `Debug` form, which escapes control characters.
- **The four async commands**: each reads its state inside the blocking closure, not before the wait.
  - Approval takes the request out of `pending` in one critical section, so a second approval, a cancel or a timeout cannot act on it too. The feature switch is read before the build, as before; turning it off during the copy does not stop a session the user already approved.
  - `create_session` and approval use a counter in slug and id. A failed insert rolls the worktree back.
  - Linear and ClickUp can still collide within one second. The plan accepts this, and it crosses no boundary.
- **Search cost**: neither the size of the list nor the search of a named folder has a limit. A hostile list can delay a session start, off the main thread. The plan accepts the search cost. Not a finding.

## Gate 4 — insecure defaults: PASS

- No secret, credential, token or weak algorithm in the changed code, and no environment variable with a fallback.
- The feature is off without a `.worktreeinclude`. A list that is a link or cannot be read, a git failure and a matcher that cannot be built all copy nothing.
- New files are born `0600`. The open modes in finding 2 come from the source file and from git, not from a permissive default here.
- Off unix the copy does not set a mode. That target is frozen and has no unix mode bits.

## Verdict

FAIL — two Important findings. Finding 1 lets a committed link move ignored secrets out of the repository. Finding 2 breaks an explicit promise of the spec about who can read a copy. Both fixes are local to `include.rs` and `fs_guard.rs`.

---
type: review
feature: worktree-include
reviewer: verify
reviewed_at: 2026-12-26
verdict: FAIL
---

# Verify — worktree-include (FRI-777) fixes

Base 2a57fb46, uncommitted. `handoff/evidence.md` not read. No code edited.

Run: `wtcargo.sh worktree-include test --lib worktree` (382 passed, 0 failed; this user has 11 groups, so the second-group tests did not skip for that reason) and vitest on the three TS test files (16 passed). The app was not run. Macos and Windows checks were not run.

## Important

1. [Important, new, brought by the S2 fix] `src-tauri/src/fs_guard.rs:501-503` with `:510-523` — `folder_access` lowers the group bits of a folder that has an access list. That is safe for the original, and wrong for the copy: the copy folder then looks closed to its group while the group and the named users can enter, so `classes_let_in` denies nothing.
   - Input: the worktree folder gets a default access list from its parents (`setfacl -d`, the usual shared-repository setup) with no access for others. The branch tracks a file in `config/`, `config/` is `0700` in the main folder, and the ignored, listed `config/local.env` is `0644`.
   - Result: `config/` in the worktree is `0770` with `group::rwx` and `user:nobody:r-x`; the check reads it as `0700`, `denied` is 0, and the copy is `0644`. The mask becomes `r`, so the owning group and the named user read a file that the `0700` folder kept from them. This breaks the new spec sentence "When a folder of the new worktree lets in the group ... a file below it SHALL give that class no access".
   - Checked: folder and file modes and `getfacl` in a throwaway folder (the folder is `770` with others `---`, a `0644` file in it gives `nobody` and the group effective `r--`). `denied = 0` follows from the code; the Rust binary was not run on this case.
   - Fix: on the copy side, do not reduce: keep the mode bits (the mask) as what the group class may do, or treat an access list on the copy folder as "group and others are let in". Keep the reduction for the original. Add a test with an access list on the worktree folder.

## Nits

2. [Nit, new with D6] `openspec/changes/worktree-include/plan.md:23` — "a line with one of them copies nothing, never more" is not true for a negated line. `.env*` followed by `!.env[[:digit:]]` does not exclude `.env1` in the crate, so it is copied while git excludes it. By reading. Correct the sentence.
3. [Nit] `src-tauri/src/worktree/include.rs:190-199` — `ignore` 0.4.34 sets `allow_unclosed_class: true`, so the line `[abc` copies an ignored file named `[abc`; git matches nothing with that line (`check-ignore` exit 1, probed). The crate side is by reading its source. `builder.allow_unclosed_class(false)` removes it. It comes from the first implementation, not from the brace escaping.
4. [Nit, open part of adversarial 1] `openspec/changes/worktree-include/specs/worktree-include/spec.md:244` — the requirement still promises a notice for something left out, while D6 accepts that `data/pg/key`, named in full, is left out silently when `data/pg` cannot be opened. State the exception in the spec.

## The 12 findings

| Finding | State | Where and how checked |
|---|---|---|
| A1 walk errors reported without a match | closed (spec wording: nit 4) | `include.rs:370-381`; test `an_unreadable_folder_that_no_line_matches_stays_silent` run |
| A2 braces as alternatives | closed | `include.rs:202-237`; `\{`, `[{]`, unclosed `[`, class that starts with `]` traced by reading; brace test run |
| A3 one approval erases another edit / busy state | closed | `WorktreeGate.tsx:196,281-297`; both gate tests run |
| A4 second start of an item | closed | `linear.ts:826,847-848,893`, `clickup.ts:559,579-580,607`; all callers go through the two atoms (rg); replacement by id in `toast.ts` read. ClickUp has no progress toast (frozen); the sidebar field is recorded in D4 |
| A5 self-ignored folder not explained | closed | `README.md:33` |
| A6 wrong detail closed | closed | `linear.ts:874`, `clickup.ts:594`; tests run |
| A7 quit during the copy | closed as accepted | `plan.md:17` |
| A8 one non-UTF-8 byte drops the list | closed | `include.rs:134-139`, `fs_guard.rs` `read_without_symlinks`; test run |
| S1 linked `.worktrees` | closed | `include.rs:128-132`; a link at `.worktrees` or `.worktrees/nergal`, also to a folder inside the repository, fails the prefix test; a repository path with a link passes because both sides are canonical. By reading; test run |
| S2 folder more open, or in another group | partly closed (finding 1) | `fs_guard.rs:510-523,562-575`, `include.rs:544-560`. Nested levels are OR-ed (conservative), a root file is guarded by the repository root itself, a folder made earlier in the run compares the same, set-gid stays; a file system without access lists gives a negative `fgetxattr` and no reduction |
| S3 `chmod` by path, `EEXIST` accepted | closed | `fs_guard.rs:313-345,562-575`; test run |
| S4 access-list mask read as group bits | closed | `fs_guard.rs:446,470-480`; test run |

## Tests

By reading (the fixes were not reverted): each new test of a fix fails without it. Three rows guard the fix and pass without it: "A finished start can be repeated", "The detail of the started item closes", and the `[{]x.env` row of the brace test. No test covers an access list on the copy side (finding 1).
