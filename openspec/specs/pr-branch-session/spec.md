# pr-branch-session Specification

## Purpose

TBD - created by archiving change pr-branch-session. Update Purpose after archive.

## Requirements

### Requirement: The PR viewer offers a session on the pull request branch

A session owns the branch when it is on it and its folder exists. The PR viewer SHALL show "Open session on branch" next to "Apply with Agent" when no session of the workspace owns the pull request branch, and SHALL NOT show it otherwise. While the button can be used, `O` SHALL do the same as clicking it; a held `O`, or `O` with a modifier, SHALL do nothing. Among several owners the active one SHALL win, then the most recently updated.

#### Scenario: The button is absent when the owner was not opened since the app started
- **GIVEN** a session of the workspace is on the branch of PR #14 and was not opened since the app started
- **WHEN** the user opens PR #14
- **THEN** there is no button "Open session on branch"

#### Scenario: The O key opens the session
- **GIVEN** the PR viewer of PR #12 with the button "Open session on branch"
- **WHEN** the user presses `O` twice while the first request is running
- **THEN** one session is requested for PR #12

#### Scenario: The O key does nothing on an owned branch
- **GIVEN** a session of the workspace is on the branch of PR #12
- **WHEN** the user presses `O`
- **THEN** no session is requested

#### Scenario: The button shows when no session has the branch

- **GIVEN** PR #12 with head branch `nergal/toast`, 1 annotation, and no session on `nergal/toast`
- **WHEN** the PR viewer shows PR #12
- **THEN** "Apply with Agent (1)" is disabled and the button "Open session on branch" is next to it

#### Scenario: The button is absent when a session has the branch

- **GIVEN** PR #12 with head branch `nergal/toast`, 1 annotation, and session `S1` on `nergal/toast`
- **WHEN** the PR viewer shows PR #12
- **THEN** there is no button "Open session on branch"

#### Scenario: The active session wins among several on the branch

- **GIVEN** sessions `S1` and `S2`, in that order, both on `nergal/toast`, and `S2` is active
- **WHEN** the PR viewer shows PR #12 with 1 annotation
- **THEN** "Apply with Agent (1)" is enabled

#### Scenario: A session whose folder is gone does not own the branch

- **GIVEN** session `S1` was last read on `feat/login`, and its worktree folder was deleted since
- **WHEN** the PR viewer shows PR #12 with head `feat/login` and 1 annotation
- **THEN** the button "Open session on branch" is shown

### Requirement: Opening creates one worktree session on the branch

The system SHALL fetch the head branch from `origin` and create a worktree on it and a session in that worktree. A `nergal/<slug>` branch SHALL use the folder `.worktrees/nergal/<slug>` and the session name `<slug>`. Any other branch SHALL use `.worktrees/nergal/pr-<number>` and the session name `pr-<number>`.

#### Scenario: A branch that exists only on the remote is fetched

- **GIVEN** `origin` has `nergal/toast` at commit `C2`, and there is no local branch of that name
- **WHEN** the user opens a session for PR #12
- **THEN** local `nergal/toast` is at `C2` with upstream `origin/nergal/toast`, `.worktrees/nergal/toast` is on it, and 1 new session `toast` exists

#### Scenario: A branch outside the Nergal prefix gets a numbered folder

- **GIVEN** PR #12 with head branch `feat/login` on `origin`
- **WHEN** the user opens a session for it
- **THEN** `.worktrees/nergal/pr-12` is on `feat/login`, and the new session is named `pr-12`

#### Scenario: Two open requests make one session

- **GIVEN** PR #12 with head branch `feat/login` and no session
- **WHEN** 2 open requests for PR #12 run at the same time
- **THEN** both return the same session id, and 1 worktree exists

### Requirement: The local branch follows the pull request branch without losing commits

A local branch created by an open SHALL track `origin/<branch>`, and so SHALL an existing one with no upstream. A local branch that is only behind `origin` SHALL be fast-forwarded. A local branch that is ahead SHALL NOT move.

#### Scenario: A local branch behind the remote is fast-forwarded

- **GIVEN** local `feat/login` at `C1`, and `origin` at `C2`, a descendant of `C1`
- **WHEN** the user opens a session for it
- **THEN** local `feat/login` is at `C2`

#### Scenario: A local branch ahead of the remote is kept

- **GIVEN** local `feat/login` at `C3`, a descendant of `C2`, and `origin` at `C2`
- **WHEN** the user opens a session for it
- **THEN** the worktree is at `C3`

### Requirement: An open succeeds on the right branch or changes nothing

A request SHALL open a session on the pull request branch, or show the reason and leave local branches, their settings, worktrees and sessions unchanged. The fetch MAY update what is known about `origin`. A deleted, unlocked worktree MAY lose its registration. After a later failure the system SHALL undo only its own changes, delete no commit, and name what it could not undo.

#### Scenario: A diverged local branch is refused

- **GIVEN** local `feat/login` at `C3` and `origin` at `C4`, both children of `C2`
- **WHEN** the user opens a session for it
- **THEN** the error is `Local branch feat/login and origin/feat/login have diverged. Reconcile them, then try again.`, local `feat/login` stays at `C3`, and no session exists

#### Scenario: An occupied folder is refused

- **GIVEN** the folder `.worktrees/nergal/pr-12` exists and is no checkout of `feat/login`, and local `feat/login` is behind `origin`
- **WHEN** the user opens a session for PR #12
- **THEN** the error contains `.worktrees/nergal/pr-12 already exists`, and local `feat/login` does not move

#### Scenario: A branch that cannot be marked to be kept is not opened

- **GIVEN** the repository configuration cannot be written, and `feat/login` exists only on `origin`
- **WHEN** the user opens a session for it
- **THEN** the error contains `could not lock config file`, and no local branch, worktree or session exists

#### Scenario: A failure after the first change is undone

- **GIVEN** local `feat/login` at `C1` with no upstream, `origin` at `C2`, and a checkout hook that fails
- **WHEN** the user opens a session for it
- **THEN** the error is shown, local `feat/login` is at `C1` with no upstream, and no worktree or session exists

### Requirement: A branch in a rebase or bisect is refused

The system SHALL refuse a branch that is in a rebase or bisect in a worktree that counts, before any answer about its session or checkout. A worktree counts when its folder exists or it is locked. A rebase left in a deleted worktree without a lock SHALL NOT block the open.

#### Scenario: A branch in a rebase is refused

- **GIVEN** local `feat/login` is in the middle of a rebase in the worktree of session `docs`, which was opened on it
- **WHEN** the user opens a session for it
- **THEN** the error is `Branch feat/login is in the middle of a rebase or bisect. Finish it, then try again.` and the branch does not move

#### Scenario: A deleted worktree in a rebase does not block

- **GIVEN** a worktree on `feat/login` whose folder was deleted in the middle of a rebase, with no lock and no session
- **WHEN** an open request for that branch runs
- **THEN** a new session opens on `feat/login`

#### Scenario: A session deleted in a rebase is named

- **GIVEN** session `docs` was opened on `nergal/docs`, and its worktree folder was deleted in the middle of a rebase, with no lock
- **WHEN** an open request for `nergal/docs` runs
- **THEN** the error is `Session docs was opened on nergal/docs, but its worktree folder is gone. Delete the session, then try again.`

### Requirement: The pull request data is checked before git uses it

The system SHALL refuse a pull request from a fork, and a head branch that is not a valid ref name SHALL NOT reach git. The pull request head commit SHALL be part of the fetched branch. The pull request data SHALL be read within 30 seconds and the branch fetched within 60 seconds.

#### Scenario: A pull request from a fork is refused

- **GIVEN** PR #9 comes from a fork, and its head branch is `main`
- **WHEN** the user opens a session for it
- **THEN** the error is `PR #9 comes from a fork. Check it out by hand, for example with: gh pr checkout 9`, nothing is fetched, and no session is activated

#### Scenario: A hostile branch name never reaches git

- **GIVEN** the pull request data reports the head branch `--upload-pack=x`
- **WHEN** the user opens a session for it
- **THEN** the error contains `not a valid ref name` and no fetch runs

#### Scenario: A branch of another repository is refused

- **GIVEN** PR #12 reports head commit `C9`, which the repository does not have, and `origin` has a branch `feat/login` without it
- **WHEN** the user opens a session for it
- **THEN** the error is `origin does not hold the branch of PR #12: feat/login on origin does not contain the pull request head commit.` and no local branch changes

#### Scenario: A read of the pull request that does not answer is stopped

- **GIVEN** the read of PR #12 from GitHub never answers
- **WHEN** the time limit passes
- **THEN** the error starts with `Could not read PR #12 from GitHub:` and contains `timed out`

#### Scenario: A merged pull request whose branch is gone is refused

- **GIVEN** PR #4 is merged, and `origin` has no branch `feat/old`
- **WHEN** the user opens a session for it
- **THEN** the error is `Branch feat/old no longer exists on origin (PR #4 is merged).` and no session exists

#### Scenario: A fetch that does not answer is stopped

- **GIVEN** the fetch of `feat/login` from `origin` never answers
- **WHEN** the time limit passes
- **THEN** the error starts with `Could not fetch feat/login from origin:` and contains `timed out`, and local `feat/login` does not exist

### Requirement: Files that run on their own are confirmed first

Before it creates or changes anything local, the system SHALL compare the fetched branch with the commit it shares with the main checkout. If the branch changes the agent's project configuration (the `.claude` folder, `.mcp.json`) or a hooks folder that git reads from the worktree, the system SHALL name those files and ask. Declining SHALL leave everything as it was. An answer covers one commit: a branch that moved SHALL be asked about again. Scripts that unchanged configuration calls are not detected.

#### Scenario: A branch with agent configuration asks before any write

- **GIVEN** `feat/login` changes `.claude/settings.json`, `.mcp.json` and `src/a.sh`
- **WHEN** the user opens a session for its pull request
- **THEN** the question names `.claude/settings.json` and `.mcp.json` only, and local branches, settings and worktrees are unchanged

#### Scenario: A relative hooks folder of the branch asks and runs nothing

- **GIVEN** the repository setting `core.hooksPath` is `./.githooks`, and the branch adds `.githooks/post-index-change`
- **WHEN** the user opens a session for its pull request
- **THEN** the question names `.githooks/post-index-change`, and that script has not run

#### Scenario: An accepted commit opens and a newer one asks again

- **GIVEN** the branch changes `.claude/settings.json` and its last commit is `C2`
- **WHEN** the user accepts it for another commit, and then for `C2`
- **THEN** the first answer leads to a new question for `C2`, and the second opens the session

#### Scenario: A branch that changes no launch file opens without asking

- **GIVEN** `core.hooksPath` is not set, and the branch changes `src/a.sh` and `.githooks/post-checkout`
- **WHEN** the user opens a session for its pull request
- **THEN** the session opens with no question

#### Scenario: Declining the launch files opens nothing and frees the button

- **GIVEN** the question is on screen
- **WHEN** the user cancels
- **THEN** no session opens, the active session stays, and the button can be pressed again

### Requirement: A checked-out branch is never checked out twice

A branch is checked out when the main checkout or a worktree that counts is on it. For a checked-out branch the system SHALL create no worktree and SHALL NOT fetch. It SHALL return the session that runs there, preferring the active one and then the most recently updated, or explain where the branch is. A session whose folder is gone SHALL NOT be returned, deleted or recreated.

#### Scenario: The session that has the branch checked out is opened

- **GIVEN** session `S1` whose worktree is on `feat/login`
- **WHEN** an open request for that branch runs
- **THEN** it returns `S1`, and no worktree or session is added

#### Scenario: A session on the main checkout is opened

- **GIVEN** the main checkout is on `feat/login`, and sessions `R1` and then the newer `R2` run in it, neither active
- **WHEN** an open request for that branch runs
- **THEN** it returns `R2`

#### Scenario: A checkout with no session is explained

- **GIVEN** the main checkout at `/repo` is on `feat/login`, and no session runs in it
- **WHEN** an open request for that branch runs
- **THEN** the error is `Branch feat/login is checked out in /repo and no session uses it.`

#### Scenario: A locked worktree without its folder still counts

- **GIVEN** a locked worktree at `/mnt/usb/login` on `feat/login` whose folder is not there, and no session
- **WHEN** an open request for that branch runs
- **THEN** the error is `Branch feat/login is checked out in /mnt/usb/login and no session uses it.`

#### Scenario: A deleted worktree with no session is replaced

- **GIVEN** a worktree on `feat/login` whose folder was deleted, with no lock and no session
- **WHEN** an open request for that branch runs
- **THEN** a new session opens on `feat/login`

#### Scenario: A session whose folder is gone is named

- **GIVEN** session `docs` was opened on `nergal/docs`, and its worktree folder was deleted
- **WHEN** an open request for that branch runs
- **THEN** the error is `Session docs was opened on nergal/docs, but its worktree folder is gone. Delete the session, then try again.` and `docs` still exists

#### Scenario: A session that left its branch is named

- **GIVEN** session `docs` was opened on `nergal/docs`, and its worktree is now on `other`
- **WHEN** an open request for that branch runs
- **THEN** the error is `Session docs was opened on nergal/docs, but its worktree is now on another branch.`

### Requirement: The opened session is ready for Apply with Agent

When the open ends, the returned session SHALL be active and "Apply with Agent" SHALL be enabled without a reload. Its right panel SHALL show the pull request, also when that session had the panel hidden or a tab active, and its tabs SHALL stay. A pending plan review or merge conflicts of that session keep their own view. An existing session SHALL resume its own conversation. While an open of a pull request runs, every view of it SHALL show the button disabled with "Opening…".

#### Scenario: Apply with Agent is enabled when the open ends

- **GIVEN** the PR viewer of PR #12 with 1 annotation and the button "Open session on branch"
- **WHEN** the user clicks it and the new session `S2` opens
- **THEN** `S2` is active, its panel is open on the pull requests view, and "Apply with Agent (1)" is enabled

#### Scenario: An existing session with a hidden panel shows the pull request

- **GIVEN** the open request returns the existing idle session `S1`, which has no terminal, has its panel hidden and has a file tab active
- **WHEN** the button's action ends
- **THEN** `S1` is active and resumes its conversation, its panel is open on PR #12 with "Apply with Agent (1)" enabled, and the file tab is still there

#### Scenario: A second click does nothing while the first runs

- **GIVEN** an open for PR #12 that has not ended
- **WHEN** the user leaves the view, returns and clicks the button
- **THEN** the button reads "Opening…", it is disabled, and 1 open request was made

#### Scenario: A failed open shows the reason

- **GIVEN** the open request fails with `Branch feat/old no longer exists on origin (PR #4 is merged).`
- **WHEN** the button's action ends
- **THEN** a toast "Could not open session" shows that text, and the button is enabled

### Requirement: A full view closes before the session changes

The button SHALL NOT switch the session while a full view covers the window. After a successful open the full view SHALL close first, and then the session opens as from the right panel. While the open runs, and when it fails, the full view SHALL stay open. Saved annotations and the open annotation draft SHALL stay. Every view of the pull request SHALL show the same draft.

#### Scenario: An open from the full view closes it and shows the pull request

- **GIVEN** the full view of PR #12 with 1 annotation, opened from the list without selecting the PR
- **WHEN** the user clicks the button and session `S2` opens
- **THEN** the full view is closed, `S2` is active, and its right panel shows PR #12 with "Apply with Agent (1)" enabled

#### Scenario: A failed open keeps the full view

- **GIVEN** the full view of PR #12
- **WHEN** the open fails
- **THEN** the full view is still open, the toast "Could not open session" shows the reason, and the button is enabled

#### Scenario: A draft typed while the open runs stays

- **GIVEN** the full view of PR #12 with 1 saved annotation, and an open on the button that has not ended
- **WHEN** the user types `rename the flag` in a draft on another chunk and the open succeeds
- **THEN** the right panel shows PR #12 with 1 annotation and the open draft `rename the flag`

#### Scenario: Saving or cancelling a draft during the open keeps its result

- **GIVEN** an open that has not ended and a draft `keep` on chunk 1
- **WHEN** the user saves `keep` with Ctrl+Enter, writes the chunk 2 draft, cancels it with Esc, and the open succeeds
- **THEN** the right panel shows the annotation `keep`, no annotation on chunk 2 and no open draft

### Requirement: An open draft does not take the keyboard

A key pressed on a control of the draft (text field, Save, Esc) SHALL belong to that control. With the focus elsewhere the viewer keys SHALL work, except `M`, which SHALL do nothing while the shown pull request has an open draft; the Merge button stays available. A draft belongs to one chunk and SHALL show only there. Annotate on that chunk SHALL focus it. Annotate on another chunk SHALL first save a draft with text as its annotation, and drop an empty one.

#### Scenario: The viewer keys work with an unfocused draft

- **GIVEN** the PR viewer mounts with a draft `keep me` on chunk 1 of `a.ts`, chunk 2 below it, and `b.ts`
- **WHEN** the user presses `j`, `Escape` and `Ctrl+ArrowRight`
- **THEN** chunk 2 became active, `b.ts` shows with no draft, and the draft still reads `keep me`

#### Scenario: The file picker works with an open draft

- **GIVEN** the PR viewer mounts with the file picker open on `a.ts` and `b.ts`, and a draft
- **WHEN** the user presses `j` and `Enter`
- **THEN** `b.ts` shows and the draft keeps its text

#### Scenario: Annotate keeps the text of a draft

- **GIVEN** a draft `keep me` on chunk 1, not focused
- **WHEN** the user presses `a` on chunk 1, leaves the field, moves to chunk 2 and presses `a`
- **THEN** the first `a` focused the draft, chunk 1 has the annotation `keep me`, and an empty draft is open on chunk 2

#### Scenario: M does nothing while a draft is open

- **GIVEN** open PR #12 with a draft `keep me` that is not focused
- **WHEN** the user presses `m`
- **THEN** no merge confirmation opens, the draft keeps its text, and the Merge button is enabled

#### Scenario: Space on the Save button saves the draft

- **GIVEN** a draft `keep me` with the focus on its Save button
- **WHEN** the user presses `Space`
- **THEN** the chunk has the annotation `keep me` and is not collapsed

### Requirement: Nergal keeps a branch outside its own prefix

A session opened on a pull request branch outside `nergal/` SHALL never cause the deletion of that branch. This SHALL hold for session delete, workspace delete and cleanup after a merge, also after all its commits are on the remote.

#### Scenario: Deleting the session keeps the branch

- **GIVEN** a session opened on `feat/login`, with all commits on `origin`
- **WHEN** the session is deleted
- **THEN** the worktree is gone, `feat/login` still exists, and a notice reads `Branch feat/login kept: Nergal did not create it`

#### Scenario: Cleanup after a merge keeps the branch

- **GIVEN** the same session
- **WHEN** the cleanup after a merge runs
- **THEN** the worktree is gone, `feat/login` still exists, and the warnings contain `feat/login kept`

#### Scenario: Deleting the workspace keeps the branch

- **GIVEN** a session on `feat/login` with 1 commit on no remote, and a session on `feat/done` with all commits on `origin`, both opened from pull requests
- **WHEN** the workspace is deleted
- **THEN** both branches still exist at their commits
