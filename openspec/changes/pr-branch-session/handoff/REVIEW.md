---
type: review
feature: pr-branch-session
reviewer: adversarial
reviewed_at: 2026-12-26T09:30:24-03:00
verdict: FAIL
---

# Review — pr-branch-session

## Diff scope

- Files changed: 11 tracked, 4 untracked code files · LOC: +2599 / -136
- Not run: cargo (reserved for builders). The Rust findings come from reading the code plus git 2.34.1 probes in throwaway repositories. The UI findings were reproduced with vitest in a scratch copy.

## Pass 1 — Bugs

- [Important] `src/components/git/PrViewer.tsx:521` — An open during the deletion of the session on that branch "succeeds" on the session being deleted. Input: PR #12 on `nergal/toast`, session S1 on it; delete S1, then click "Open session on branch" before the delete ends (a 7 s undo window, then the folder removal). S1 has left `workspacesAtom`, so the button shows, but its row and folder still exist, so `resolve_branch` (`src-tauri/src/commands/pr_branch.rs:145`) returns S1 with `created: false`. Reproduced: the active session becomes S1, which is not in the workspace list, "Apply with Agent" stays disabled, no error toast shows, and `delete_session` for S1 still runs afterwards and leaves the dead id active. The app's own message "Delete the session, then try again." (`pr_branch.rs:98`) sends the user into the same window, where the retry repeats that message. → Refuse a returned session that is not in `workspacesAtom`, with a toast that says it is being deleted (this covers the undo window and the running delete), and use the same text for the "folder is gone" answer about such a session. plan-covered: no
- [Nit] `src-tauri/src/worktree/local_branches.rs:371` — A worktree folder that the user moved with `mv` reads as deleted, so the open runs `git worktree remove --force` on its registration. Probed: the moved folder then answers `fatal: not a git repository`, and its staged content is no longer reachable from it; the working files stay. The spec allows this for a deleted worktree only. `clear_missing_worktrees` already does the same for the Branches list. → Keep a copy of the registration's `index` and `HEAD`, or accept it and name moved folders in the spec.
- [Nit] `src-tauri/src/worktree/remote_branch.rs:34` — The fetch error shows the first stderr line, which can be a warning. Probed with an upload-pack that prints `** WARNING: server notice` first: that line is shown and the real `error: cannot lock ref ...` is lost. → Prefer the first line that starts with `fatal:` or `error:`, then fall back to the first line.
- [Nit] `src/components/git/PrViewer.tsx:536` — The `completed` branch cannot do what it is for. `TerminalPane.tsx:90` clears the pane of a completed session, so nothing resumes. No production code writes that status today, so it is also unreachable. → Remove the branch.

## Pass 2 — Security

- Left to the security reviewer. Nothing found in passing.

## Pass 3 — Compliance (vs specs/**, plan.md, project conventions)

- [Important] `src/components/git/chips/PrsChip.tsx:190` — Backspace with the focus on the draft's Save or Esc button closes the viewer and goes back to the PR list. Reproduced with the panel zone focused: the viewer unmounts and the selected PR becomes null. The draft text survives in its atom, so the impact is low. Spec "An open draft does not take the keyboard": a key pressed on a control of the draft SHALL belong to that control. → Return early in this listener when the target is inside `[data-pr-draft]`, as `PrViewer.tsx:732` does. plan-covered: no
- [Nit] `src/components/git/PrViewer.tsx:1303` — The tooltip promises "Create a worktree on <branch> and open a session in it", but the same button also opens an existing session whose git info was not read yet. → "Open a session on <branch>, in a new worktree if none has it".

Requirements (paths under `src-tauri/src` unless they start with `src/`):

- [x] The PR viewer offers a session on the branch — `src/components/git/PrViewer.tsx:299`, `:312`, `:1288`; `commands/git.rs` reports `unknown` for a missing folder
- [x] Opening creates one worktree session — `commands/pr_branch.rs:356`, folder and name `:426`, lock per repository and branch `:391`
- [x] The local branch follows without losing commits — `commands/pr_branch.rs:176`, `:307`, upstream `:318`
- [x] An open succeeds or changes nothing — checks `commands/pr_branch.rs:429-444`, undo `:239`
- [x] A branch in a rebase or bisect is refused — `commands/pr_branch.rs:110`, `worktree/local_branches.rs:335`
- [x] The pull request data is checked first — `commands/pr_branch.rs:379-389`, head commit `:435`, limits `:30-31`
- [x] A checked-out branch is never checked out twice — `commands/pr_branch.rs:103-168`
- [.] The opened session is ready for Apply with Agent — `src/components/git/PrViewer.tsx:521-561`; fails for a session being deleted (first finding)
- [x] A full view closes before the session changes — `src/components/git/PrViewer.tsx:523-530`; shared draft `src/stores/git.ts` `prDraftMapAtom`
- [.] An open draft does not take the keyboard — `src/components/git/PrViewer.tsx:476`, `:727-745`; Backspace is missing (finding above)
- [x] Nergal keeps a branch outside its prefix — mark `commands/pr_branch.rs:297`; guards `worktree.rs:604` (merge cleanup) and `worktree.rs:864` (session delete, workspace delete, delete preview). The Branches list delete accepts only `nergal/<slug>` (`commands/branches.rs:150`). `git branch -m` carries the mark.

## Outside this change (existing behavior, not counted)

- `commands/workspaces_sessions.rs:1006` — Cleanup after a merge force-deletes the session's recorded branch, with no check for unshared commits. If session `docs` was opened on `nergal/docs` and its worktree is now on `feat/login`, merging the PR of `feat/login` deletes `nergal/docs` and any commits only it had. The same applies to a `nergal/<slug>` PR branch with commits that were never pushed. This contradicts "no commit is ever lost" as a promise of the whole app, so it deserves its own issue.

## Harness entropy check

- Speculative abstractions: only the unreachable `completed` branch. WHAT-comments: none. New dependencies: none. No machine paths in the versioned files checked. `openspec validate` passes.

## Verdict

FAIL — The backend order (mark, branch, registration, worktree, session, and undo with expected values) holds up, and I found no deletion path that removes a marked branch. Two Important findings remain, both in the window: an open during a session delete reports success on a session that is about to disappear, and Backspace on a draft button leaves the viewer against the spec. Both have small fixes. Contrived, not pursued: a checkout hook that commits before it fails, and a force-push between the PR read and the fetch, which gives a misleading "origin does not hold the branch" message.

---

---
type: review
feature: pr-branch-session
reviewer: security
reviewed_at: 2026-12-26T12:35:00Z
verdict: FAIL
---

# Review — pr-branch-session (FRI-762)

Trust boundary used: the author of a pull request can push to `origin` and controls the branch name, its commits and its files. The local repository, its config and its main checkout belong to the user. Probes: git 2.34.1, throwaway repositories, `GIT_CONFIG_GLOBAL=/dev/null`. No cargo run, no live Claude Code or Nergal run.

## Diff scope

- Files changed: 12 tracked plus the new `pr_branch.rs`, `pr_branch_tests.rs`, `remote_branch.rs`, `prBranchSession.test.tsx` · LOC (tracked): +399 / -136

## Pass 2 — Security

### Important

1. [Important] `src-tauri/src/worktree/local_branches.rs:420` (called from `src-tauri/src/commands/pr_branch.rs:331`) — `git worktree add` runs hooks taken from the pull request branch when `core.hooksPath` is relative. Input: the user's repo has `core.hooksPath=.githooks` (husky-style setups also use a relative path), and the PR branch adds an executable `.githooks/post-index-change` or `.githooks/reference-transaction`. Result, reproduced with the same git commands: both scripts of the BRANCH ran during `worktree add`, as the user, with only the button click; the main checkout had neither file. (`post-checkout` came from the main checkout.) Not affected: a repo with no `core.hooksPath` or an absolute one. → Fix: for this `worktree add`, pin the hooks path to the main checkout (`-c core.hooksPath=<absolute path>` when the configured value is relative). Probed: with the pin, only the main checkout's `post-checkout` ran, so the user's own hooks still work. The pin does not cover later reads: `git status` from `is_worktree_dirty` (`src-tauri/src/worktree.rs:1007`, polled through `get_session_git_info`) ran the branch's `post-index-change` again in the probe. Those reads need `core.hooksPath=/dev/null`, as the ctl read guard already does at `src-tauri/src/worktree.rs:23`. Add a test with a relative hooks path. `plan-covered: no`

2. [Important] `src-tauri/src/commands/pr_branch.rs:470` with `src/components/git/PrViewer.tsx:1303` — the click starts Claude Code in the PR author's checkout, and the user gets no warning that the branch's own agent configuration will run. Input: a PR branch whose `.claude/settings.json` defines a `SessionStart` hook command, in a repository the user already trusts. Result: the command runs on the user's machine when the session launches, before any prompt. Evidence: the Claude Code permissions page, "Project allow rules and workspace trust", says that in a worktree the trust is keyed on the main checkout's root, and that once a folder is trusted its files can run commands through hooks; settings are read from the session's working directory, here the worktree. The new session is activated as fresh and launches the agent. Established by documentation and source, not by a live run. The button's tooltip only says "Open a session on <branch>, in a new worktree if none has it". → Fix: after the fetch and before any write, compare the branch with its merge base on the default branch for `.claude/`, `.mcp.json` and the hooks folder; if they changed, ask for confirmation and name the files. Minimum: state in the button's tooltip that the branch's hooks will run. This changes the flow, so the user should choose. `plan-covered: no`

### Nits

1. [Nit] `src-tauri/src/commands/pr_branch.rs:438` — the check accepts a tip that is newer than the PR head read from GitHub, so a push made after the user read the diff is checked out without notice → show the opened commit when it differs from the head the viewer displayed. Accepting a containing tip is the plan's decision; only the silence is reported.
2. [Nit] `src-tauri/src/commands/pr_branch.rs:385` — `validate_ref` accepts invisible and bidirectional characters (`feat/a<U+202E>b` also passes `git check-ref-format`), and the name is printed raw in toasts and in the "kept" notices, so its display can be reordered → escape format characters when a name is shown. Display only: git receives the exact name.

## Probed areas with no finding

- **Git arguments and refspecs**: a leading `-`, `:`, `*`, `^`, `@{`, `..`, whitespace and control characters are refused before git; `HEAD` and `@` are refused too. The refspec writes only `refs/remotes/origin/<branch>`, with no tags and no submodules.
- **Same name as a tag**: `worktree add` with an ambiguous short name attached to the branch, at the branch's commit.
- **Config keys**: names with `"`, `=`, `]`, `'`, `#`, `;` and `$(id)` round-trip through `branch.<name>.nergalKeep` unchanged.
- **Paths**: the folder is `pr-<number>` or an ASCII slug with no `/` and no leading `.`; an existing path, symlink included, is refused. The session name has the same alphabet, so no branch text reaches the launch shell.
- **Forks and head commit**: a fork is refused before any fetch. A short, non-hex or unknown head commit is refused.
- **Overwrites**: the fast-forward is compare-and-swap on the old commit; a diverged branch is refused; undo deletes a branch only at the commit it created.
- **Prompts**: `gh` and the fetch run with terminal, askpass, GCM and `gh` prompts off, SSH in batch mode unless the user configured their own SSH command, no stdin and a new process session. Both are bounded on Linux.
- **Error text**: for an `http` remote with `user:password` in its URL, git printed the URL without them. Toast descriptions are passed as plain strings.
- **Agents**: `open_pr_branch_session` is `NotAgentFacing`, with no ctl or MCP route.

## Gate 4 — insecure defaults

PASS. No fallback secret, credential, weak crypto or permissive default in the diff. The keep mark fails closed: only git's exit 1 counts as unmarked (`src-tauri/src/worktree.rs:595`). An unknown branch state, an unreadable ancestry and a failed config read all stop the open.

## Harness entropy check

- Speculative abstractions? no · WHAT-comments? none found in the Rust diff · New deps? no

## Verdict

FAIL — the handling of names, refs, config and paths is sound. The gap is what the checkout executes: with a relative hooks path, git runs the PR branch's scripts during the open (reproduced), and Claude Code starts in the branch with the main checkout's trust (documented). Finding 1 has a small fix; finding 2 needs a product decision.
