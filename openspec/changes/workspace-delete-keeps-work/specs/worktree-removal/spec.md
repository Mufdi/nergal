## ADDED Requirements

### Requirement: Deleting a workspace loses only the work the user accepted

A worktree is at risk when at least one of these holds:

- it has uncommitted changes: modified, staged or untracked files, without the files git ignores, or changes that a paused rebase or merge saved to apply later
- a submodule folder in it, at any depth, is not empty and is not proven safe. It is proven safe only when git reads the submodule's own repository there, and that repository has no uncommitted changes and no commits missing from its remote-tracking refs
- its current commit has commits that are on no branch, tag or remote-tracking ref
- its folder exists and git cannot read its state or the state of its submodules, or git answers for another folder or another repository
- another worktree of the repository is inside its folder, at any depth, and that one is at risk

No git setting of the user, the repository or a submodule SHALL hide such a change from the check.

Deleting a workspace SHALL check each worktree again after the terminals of the workspace were told to close, just before it removes that worktree. It SHALL remove a worktree at risk only when the user accepted the loss of that worktree in the confirmation. Otherwise the worktree, its files, its branch and its session SHALL stay, and the workspace SHALL stay with its repo-root sessions, as after a failed reclaim. The other worktrees SHALL still be removed. The error SHALL name each kept session and say why it was kept.

A session created in the workspace while the deletion runs SHALL stay, and the workspace with it.

When part of the workspace is kept, the user SHALL still see the branch notices of the sessions that were deleted. The error toast SHALL also name each folder that could not be removed, so that no notice pushes another one off the screen.

#### Scenario: Accepted uncommitted changes go with the worktree

- **GIVEN** workspace `W` with session `docs`, whose worktree holds the untracked file `new.txt`, and the user accepted the loss of `docs`
- **WHEN** the deletion runs
- **THEN** the worktree of `docs` and `W` are gone

#### Scenario: Changes made after the dialog keep the worktree

- **GIVEN** workspace `W` with the repo-root session `root` and the worktree sessions `a` and `b`, both clean when the user confirmed
- **WHEN** `new.txt` appears in the worktree of `b` during the Undo window, and the deletion runs
- **THEN** the session and worktree of `a` are gone, and `W`, `root`, `b` and `new.txt` remain
- **AND** the error names `b` and contains `uncommitted changes`

#### Scenario: Changes saved by a paused rebase keep the worktree

- **GIVEN** session `docs` on `nergal/docs`, whose 2 commits are on the remote, with `f` modified, and `git rebase -i --autostash HEAD~2` stopped at an `edit` of the first commit
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** the worktree and its saved changes remain, and the error contains `uncommitted changes`

#### Scenario: Work in a worktree inside the session folder keeps it

- **GIVEN** session `docs`, clean, with a second worktree at `.claude/worktrees/x` in its folder, a path that git ignores, and `work.txt` untracked in that second worktree
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** both worktrees and `work.txt` remain, and the error contains `uncommitted changes`

#### Scenario: Commits on no branch keep an unaccepted worktree

- **GIVEN** session `docs`, whose worktree has no uncommitted changes and has a detached head with 1 commit on no branch, tag or remote-tracking ref
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** the worktree and session of `docs` remain, and the error contains `commits on no branch`

#### Scenario: A half-deleted worktree does not count as clean

- **GIVEN** session `docs`, whose worktree folder is inside the repository and holds `notes.txt` and no `.git` entry
- **WHEN** the deletion runs, first without and then with the loss of `docs` accepted
- **THEN** `notes.txt` remains after the first run, and the folder and the workspace are gone after the second

#### Scenario: A folder that git cannot open keeps the worktree

- **GIVEN** session `docs`, clean, with the untracked folder `data` that the user has no permission to open
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** the worktree and `data` remain, and the error names `docs`

#### Scenario: A repository created inside the worktree keeps it

- **GIVEN** session `docs`, whose `.git` entry was replaced by a new repository with 1 commit on `main` and no other change
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** the worktree folder and that commit remain

#### Scenario: A setting that points git at another folder keeps the worktree

- **GIVEN** session `docs` with the untracked file `new.txt`, and a worktree setting `core.worktree` that names a clean copy of the same files
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** the worktree and `new.txt` remain

#### Scenario: Git settings do not hide changes

- **GIVEN** session `a` with an untracked file and the repository setting `status.showUntrackedFiles=no`
- **AND** session `b` with a modified file inside the submodule `lib`, whose committed `.gitmodules` says `ignore = all`
- **WHEN** the deletion runs and the user accepted neither loss
- **THEN** both worktrees and their files remain

#### Scenario: Unpublished submodule commits keep the worktree

- **GIVEN** session `docs`, whose worktree has no uncommitted changes and whose submodule `lib` has 1 commit on no remote-tracking ref, recorded in the last commit of the worktree
- **WHEN** the deletion runs and the user did not accept the loss of `docs`
- **THEN** the worktree and the submodule commit remain, and the error contains `submodule`

#### Scenario: Files in an unreadable submodule folder keep the worktree

- **GIVEN** the submodule `lib` was never initialized in the worktrees of `a` and `b`, and `lib` is initialized in the worktree of `c` but its own submodule `lib/deep` is not
- **AND** `new.txt` is in `lib` of `a`, in `lib` of `b` next to a `.git` file that points to a missing folder, and in `lib/deep` of `c`
- **WHEN** the deletion runs and the user accepted no loss
- **THEN** the 3 worktrees and their `new.txt` remain, and the error names `a`, `b` and `c`

#### Scenario: Empty and published submodules are not at risk

- **GIVEN** session `a`, whose submodule `lib` was never initialized and is an empty folder
- **AND** session `b`, whose submodules `lib` and `lib/deep` are initialized, have no changes, and have every commit on `origin/main`
- **WHEN** the deletion runs and the user accepted no loss
- **THEN** both worktrees and the workspace are gone

#### Scenario: A session created during the deletion is kept

- **GIVEN** the deletion of `W` removed the worktree of `a`, its only worktree session
- **WHEN** session `late` is created in `W` before the rows are deleted, and the deletion ends
- **THEN** `a` is gone, `W` and `late` remain, and the error names `late`

#### Scenario: A partial delete shows every notice

- **GIVEN** a workspace delete that kept branch `nergal/a`, deleted branch `nergal/b` at `S`, could not remove the folder `/repo/.worktrees/nergal/c`, and kept session `d`
- **WHEN** the deletion ends
- **THEN** exactly 3 toasts show: "Branch kept", "Branch deleted" with `git branch nergal/b S`, and 1 error that contains `d` and `/repo/.worktrees/nergal/c`

#### Scenario: Branch notices survive a partial delete

- **GIVEN** a workspace delete that deleted branch `nergal/a` at `S` and kept session `b`
- **WHEN** the deletion ends
- **THEN** 1 error toast names `b`, 1 toast "Branch deleted" contains `git branch nergal/a S`, and the sidebar lists the workspace with `b` and without `a`

### Requirement: The workspace delete dialog names what would be lost

Before the user confirms, the "Remove workspace?" dialog SHALL list each worktree at risk by its session name and its folder name, grouped by the reason. A worktree with more than one reason SHALL be listed under each one. It SHALL list the name of each branch the deletion would delete. It SHALL leave out a section that has no entries. The name of the workspace and every listed name SHALL show as literal text.

The sections SHALL have these titles, in this order:

1. "Uncommitted changes will be lost"
2. "Commits on no branch will be lost"
3. "Work in submodules will be lost"
4. "Unchecked worktrees will be lost", for a worktree whose state git cannot read
5. "Branches that will be deleted"

Confirming SHALL accept the loss of the listed worktrees and of no other. While the check runs, the sidebar row of the workspace SHALL show that it is checking. From the request until the user answers the dialog, asking again to remove that workspace SHALL do nothing. When the check fails or takes more than 10 seconds, the dialog SHALL say that Nergal could not check the worktrees and that it will keep the ones with uncommitted work, and it SHALL NOT say that every worktree will be removed. Confirming that dialog SHALL accept no loss.

#### Scenario: The dialog names worktrees and branches

- **GIVEN** a workspace with 3 worktree sessions: `docs` with `new.txt` untracked and 1 local-only commit, `api` clean with its branch `nergal/api` on the remote, and `ui` clean with 1 local-only commit on `nergal/ui`
- **WHEN** the user asks to remove the workspace
- **THEN** the dialog lists `docs` under "Uncommitted changes will be lost" and `nergal/api` under "Branches that will be deleted"
- **AND** it does not contain `nergal/docs` or `nergal/ui`

#### Scenario: Each kind of loss has its own title

- **GIVEN** a check that found `s1` with uncommitted changes, `s2` with commits on no branch, `s3` with work in a submodule, `s4` unreadable, and the branch `nergal/s5` to delete
- **WHEN** the dialog shows
- **THEN** it has exactly the 5 titles above in that order, and each one is followed by its own entry

#### Scenario: A worktree with two kinds of loss is listed under both

- **GIVEN** session `docs`, whose worktree has 1 commit on no branch and the untracked file `scratch.txt`, and session `ui`, whose worktree has a modified `f` and a submodule `lib` with 1 unpublished commit
- **WHEN** the user asks to remove the workspace and confirms
- **THEN** the dialog lists `docs` and `ui` under "Uncommitted changes will be lost", `docs` under "Commits on no branch will be lost" and `ui` under "Work in submodules will be lost"
- **AND** the accepted loss names `docs` once and `ui` once

#### Scenario: Submodule work alone is listed once

- **GIVEN** session `ui`, whose only change is an untracked file inside the submodule `lib`
- **WHEN** the user asks to remove the workspace
- **THEN** the dialog lists `ui` only under "Work in submodules will be lost"

#### Scenario: Names in the workspace dialog are literal text

- **GIVEN** a workspace, a session at risk, its folder and a branch that will be deleted, each named with its own number `n` as `<img/src=x/onerror=alert(n)>`
- **WHEN** the dialog shows
- **THEN** it holds the 4 names as text and 0 `img` elements

#### Scenario: The dialog lists a branch behind a symlinked repository path

- **GIVEN** a workspace stored with the path `/link`, a symlink to `/repo`, and session `api` clean on `nergal/api`, which is on the remote
- **WHEN** the user asks to remove the workspace
- **THEN** the dialog lists `nergal/api` under "Branches that will be deleted"

#### Scenario: The dialog lists a branch whose folder is gone

- **GIVEN** session `api` on `nergal/api`, which is on the remote, and its worktree folder was deleted by hand
- **WHEN** the user asks to remove the workspace
- **THEN** the dialog lists `nergal/api` under "Branches that will be deleted" and lists no worktree at risk

#### Scenario: The sidebar shows the check

- **GIVEN** a check that takes 3 seconds
- **WHEN** the user asks to remove workspace `W`
- **THEN** the row of `W` shows "Checking worktrees" until the dialog shows, and not after it

#### Scenario: The check of the worktrees fails

- **GIVEN** the check fails, or gives no answer for 10 seconds
- **WHEN** the dialog shows, 700 ms pass, and the user presses Enter and then Ctrl+Enter
- **THEN** it says "Nergal could not check the worktrees", Enter deletes nothing, and Ctrl+Enter starts the deletion with 0 accepted worktrees

#### Scenario: Asking twice shows one dialog

- **GIVEN** the user asked to remove workspace `W`
- **WHEN** the user asks again during the check, asks again while the dialog shows, and then cancels
- **THEN** 1 dialog showed in total, and none shows after the cancel

### Requirement: Enter does not confirm a workspace delete that loses work

When the dialog lists at least 1 worktree at risk, or the check failed, plain Enter SHALL do nothing. The user SHALL confirm with the button or Ctrl+Enter, and Escape SHALL cancel. When the dialog lists no worktree at risk, Enter SHALL confirm.

No key and no click SHALL confirm in the first 700 ms after the dialog shows. A key that was already held down when the dialog showed SHALL NOT confirm it.

#### Scenario: Enter does not delete a workspace with uncommitted changes

- **GIVEN** the dialog lists `docs` under "Uncommitted changes will be lost"
- **WHEN** 700 ms pass, and the user presses Enter and then Ctrl+Enter
- **THEN** after Enter the dialog is still open and the workspace is in the sidebar, and after Ctrl+Enter the dialog is closed and the Undo toast shows

#### Scenario: Enter confirms when no work would be lost

- **GIVEN** the dialog lists no worktree at risk and 1 branch that will be deleted
- **WHEN** 700 ms pass and the user presses Enter
- **THEN** the dialog is closed and the Undo toast shows

#### Scenario: Typing in the terminal does not confirm a late dialog

- **GIVEN** the check takes 3 seconds, the focus is in the terminal, and no work would be lost
- **WHEN** the user holds Enter from before the dialog shows until 1000 ms after, and another Enter had arrived at 200 ms
- **THEN** the dialog is still open and the workspace is in the sidebar

### Requirement: A D pressed over a sidebar row belongs to that row

With the focus outside a text field, a `D` pressed while the mouse is over a workspace or session row SHALL belong to that row, whatever state the row is in. It SHALL either start the row's delete action or do nothing, and it SHALL NOT reach another panel. A `D` that repeats because it is held down SHALL do nothing. While a confirmation dialog is open, a `D` SHALL NOT drop a stash or start a branch delete in the Git panel behind it. With the focus in a text field, which includes the terminal, `D` SHALL always be text. An open menu keeps its own keys, and a `D` that follows the leader key belongs to the leader chord.

#### Scenario: D during the check stays out of the Git panel

- **GIVEN** the focus is in the Git panel on Stashes with `stash@{0}` selected, the mouse is over the row of `W`, and the check of `W` does not answer yet
- **WHEN** the user presses `D` 3 times in 1 second, and then the check answers
- **THEN** 0 stashes are dropped, 1 check ran, and 1 dialog shows

#### Scenario: A held D stays out of the Git panel

- **GIVEN** the focus is in the Git panel on Stashes with `stash@{0}` selected, the mouse is over the row of `W`, and the check takes 1 second
- **WHEN** the user holds `D` until 1 second after the dialog shows
- **THEN** 0 stashes are dropped, 1 check ran, and 1 dialog is still open

#### Scenario: D over a row that cannot be deleted does nothing

- **GIVEN** the focus is in the Git panel on Stashes with `stash@{0}` selected
- **WHEN** the user presses `D` twice in 1 second over the row of the only repo-root session of a workspace, and then twice over a session icon of the collapsed sidebar
- **THEN** 0 stashes are dropped and no dialog shows

#### Scenario: D over a row does not deny a worktree request

- **GIVEN** the focus is in the panel of worktree requests with 1 request selected, and the mouse is over the row of `W`
- **WHEN** the user presses `D`
- **THEN** the request is still pending, and 1 check of `W` starts

#### Scenario: The leader chord works over a row

- **GIVEN** the focus is in the Git panel on Stashes with `stash@{0}` selected, and the mouse is over the row of `W`
- **WHEN** the user presses the leader key and then `D`, the chord that toggles the annotations drawer
- **THEN** the drawer toggles once, no check starts, and 0 stashes are dropped

#### Scenario: D in the terminal is text

- **GIVEN** the focus is in the terminal and the mouse is over the row of `W`
- **WHEN** the user types `d`
- **THEN** the terminal receives `d`, and no check starts
