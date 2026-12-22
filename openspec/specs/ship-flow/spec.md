# ship-flow Specification

## Purpose
TBD - created by archiving change ship-flow. Update Purpose after archive.

## Requirements

### Requirement: Ship action composes commit, push, and PR atomically
The system SHALL expose a single Ship action that, given a session context, performs (conditionally) commit of staged changes, push to remote, and creation of a pull request in one atomic operation. Ship SHALL be implemented as a single Tauri command that emits progress events per stage.

#### Scenario: Ship with staged changes, no existing PR
- **WHEN** session has staged files, `ahead > 0` or `dirty`, and no existing PR
- **THEN** Ship commits the staged files with the provided message, pushes the branch, creates a PR with the provided title and body, and returns the created PR info

#### Scenario: Ship skips commit when nothing staged
- **WHEN** session has no staged files but `ahead > 0` and no existing PR
- **THEN** Ship skips the commit stage, pushes, creates the PR, and returns PR info

#### Scenario: Ship fails partway and surfaces the failing stage
- **WHEN** commit succeeds but push fails (e.g., network or auth)
- **THEN** Ship returns an error identifying the failed stage (`push`), leaving the local commit intact; no PR is created

#### Scenario: Ship emits progress events per stage
- **WHEN** Ship executes
- **THEN** the backend emits `ship:progress` events with `{ stage, ok }` for each of commit, push, pr as they complete

### Requirement: Explicit Push action
The system SHALL expose an explicit Push action that pushes the current branch of the active session to its remote without creating a PR or committing.

#### Scenario: Push from git panel button
- **WHEN** `ahead > 0 && !prInfo` and user clicks the Push button in the git panel
- **THEN** the system pushes the current branch and refreshes `ahead` to 0

#### Scenario: Push via keyboard shortcut
- **WHEN** user presses the Push shortcut from any focus zone and the active session has `ahead > 0`
- **THEN** the system pushes without showing a dialog and refreshes git state

#### Scenario: Push no-op when nothing ahead
- **WHEN** `ahead === 0`
- **THEN** the Push button is hidden and the Push shortcut shows a toast "Nothing to push"

### Requirement: Ship-it badge surfaces after any commit
The git panel SHALL display a prominent "Ship it" badge in its header whenever the active session has `ahead > 0 && !prInfo && !committing`, regardless of whether the preceding commit was made manually via the git panel or autonomously by Claude via the `/commit` skill.

#### Scenario: Badge appears after manual commit
- **WHEN** user commits via the git panel textarea and the push has not yet happened
- **THEN** the git panel header shows the "Ship it" badge with a Ship button and a Push button

#### Scenario: Badge appears after Claude-driven commit
- **WHEN** Claude runs `/commit` and creates a commit in the session's worktree, and the `files:modified` listener triggers a refresh
- **THEN** the same badge appears with the same actions

#### Scenario: Badge hidden when PR already exists
- **WHEN** `prInfo !== null` for the session
- **THEN** the badge is hidden regardless of `ahead` value; PR status indicator is shown instead

### Requirement: PR preview dialog before create
Before creating a pull request (via Ship or explicit PR action), the system SHALL render a preview dialog with editable title, editable body, and a read-only commit list preview. The user SHALL confirm via Enter or a Ship button, or cancel via Escape.

#### Scenario: Dialog prefills from last commit and range diffstat
- **WHEN** dialog opens for a session with commits in `base..HEAD`
- **THEN** title is set to the subject of the most recent commit, body is populated with the commit subjects list + a diffstat summary, and the commits list preview shows each commit's short hash and subject

#### Scenario: Dialog loads project template
- **WHEN** `.nergal/pr-template.md` exists in the workspace repo root
- **THEN** the template content is appended to the body prefill after the commits list and diffstat

#### Scenario: Enter confirms, Escape cancels
- **WHEN** dialog is open with a non-empty title and user presses Enter on the confirm button
- **THEN** Ship proceeds with the current title and body
- **WHEN** user presses Escape at any time
- **THEN** dialog closes and no action is taken

#### Scenario: Inline warning when gh CLI not authenticated
- **WHEN** dialog mounts and `gh_available` returns false (not installed or not authenticated)
- **THEN** dialog shows an inline warning and disables the Ship button, with a link to `gh auth login` instructions

### Requirement: PR preview data endpoint
The system SHALL expose a `get_pr_preview_data` Tauri command that returns the structured data needed to prefill the Ship/PR dialog: base branch, commits in `base..HEAD` (hash + subject), diffstat totals (added, removed, files), and optional project template contents.

#### Scenario: Returns commits newest-first, deduplicated by subject
- **WHEN** the session has 5 commits in `base..HEAD` with 2 sharing the same subject
- **THEN** the returned commits list has 4 entries ordered newest-first, duplicates removed by subject

#### Scenario: Returns null template when file absent
- **WHEN** `.nergal/pr-template.md` does not exist
- **THEN** the response's template field is null (or empty)

### Requirement: CI status polling for active session
When a session has an open PR and its git panel is mounted, the frontend SHALL poll `gh pr checks` for that PR every 20 seconds and display a status indicator (✓ passing, ✗ failing, ⏳ pending) in the git panel header near the PR badge. Polling SHALL stop on session switch or panel unmount.

#### Scenario: Poll starts on mount when PR is open
- **WHEN** git panel mounts for a session with `prInfo.state === "OPEN"`
- **THEN** a polling interval starts and triggers `poll_pr_checks` every 20 seconds

#### Scenario: Indicator reflects latest result
- **WHEN** `poll_pr_checks` returns `{ passing: 3, failing: 1, pending: 0 }`
- **THEN** the indicator renders the failing state (✗) with tooltip showing counts

#### Scenario: Poll stops on session switch
- **WHEN** user switches to a different session
- **THEN** the polling interval for the previous session is cleared

#### Scenario: Poll stops when PR merges or closes
- **WHEN** polling result includes a PR state transition to MERGED or CLOSED
- **THEN** the interval is cleared and the indicator is hidden

### Requirement: Ship via global shortcut
The system SHALL bind a global keyboard shortcut that opens the Ship preview dialog for the active session from any focus zone (terminal, sidebar, panel), subject to the existing focus-zone gating (terminal-zone bypass does not apply to `Ctrl+Shift+*` combinations).

#### Scenario: Ship shortcut from terminal zone
- **WHEN** focus is in terminal and user presses the Ship shortcut
- **THEN** the Ship preview dialog opens for the active session

#### Scenario: Ship shortcut without active session
- **WHEN** no session is active and user presses the Ship shortcut
- **THEN** a toast "No active session" is shown and no dialog appears

### Requirement: Ship via contextual textarea shortcut
When the git panel commit textarea is focused, an additional shortcut SHALL trigger Ship directly using the current textarea contents as the commit message, skipping the preview dialog if both the message is non-empty and there are staged files.

#### Scenario: Ship-Enter with message and staged files
- **WHEN** commit textarea is focused with a non-empty message and there are staged files, and user presses the contextual shortcut
- **THEN** Ship proceeds directly (commit with that message, push, open preview dialog for PR title/body confirmation only)

#### Scenario: Ship-Enter with empty message falls back to dialog
- **WHEN** commit textarea is focused with an empty message and user presses the contextual shortcut
- **THEN** the full Ship preview dialog opens (same as global shortcut path)

### Requirement: PR Viewer is embedded in the PRs chip
The PR Viewer SHALL render inside the `PRs` chip's body when a PR is selected from the picker. It is no longer wrapped in a document tab.

#### Scenario: Embedded viewer mounts on PR select
- **WHEN** the user picks a PR in `PrsChip` (Enter on focused row)
- **THEN** the chip swaps to viewer mode showing a back-strip ("All PRs" with `Backspace`) and the `<PrViewer>` body fills the rest

#### Scenario: PrViewer keyboard ownership via isActive
- **WHEN** `PrViewer` mounts inside a chip
- **THEN** it relies on its `isActive` prop (default true) to gate the body keydown listener; the previous `activeTabAtom`/`tabId` checks are removed

### Requirement: Apply-with-Claude tooltip explains the disabled state
The Apply-with-Agent button SHALL surface its disabled-state reason via a Tooltip component (not a native browser title). The button label SHALL include the annotation count inline (`Apply with Agent (N)`).

#### Scenario: Tooltip on no matching session
- **WHEN** no local session has a worktree branch matching the PR's `head_ref_name`
- **THEN** the button is disabled and the tooltip reads "No local session matches this PR's branch (`<headRefName>`). Open a session whose worktree is on this branch to apply."

#### Scenario: Tooltip on wrong active session
- **WHEN** an owning session exists but is not the active session
- **THEN** the tooltip reads "Switch to the session on branch `<headRefName>` — its terminal will receive the prompt."

#### Scenario: Tooltip on enabled state
- **WHEN** the owning session is active
- **THEN** the tooltip reads "Send N annotation(s) as a structured prompt to the session terminal."

### Requirement: PR failed-merge routes to Conflicts chip
When `gh_pr_merge` returns `mergeable=false`, PrViewer SHALL flip the workspace's `gitChipModeAtom` entry to `"conflicts"` instead of opening a Conflicts tab. The owning session's `selectedConflictFileMapAtom` entry is cleared so ConflictsPanel falls back to the first conflicted file from the new state.

#### Scenario: Failed merge with owning session
- **WHEN** `gh_pr_merge` returns an error containing `mergeable=false`
- **AND** the PR has an owning session in this workspace
- **THEN** the workspace's `gitChipModeAtom` is set to `"conflicts"`, the owning session's `selectedConflictFileMapAtom` entry is cleared, and a toast informs the user

#### Scenario: Failed merge without owning session
- **WHEN** `gh_pr_merge` returns `mergeable=false`
- **AND** no local session matches the PR's `head_ref_name`
- **THEN** no chip transition fires; an error toast surfaces the message verbatim

### Requirement: Merge temp worktrees are per-call unique

`squash_merge` SHALL create its temporary detached worktree at a per-call unique path (pid + process-local sequence suffix), SHALL remove its own temp worktree on both success and error exits, and SHALL NOT remove another in-flight call's temp worktree. Stale leftovers from crashed runs SHALL be cleaned opportunistically without touching live ones.

#### Scenario: two concurrent merges do not interfere

- **GIVEN** two ship operations targeting the same repository run concurrently
- **WHEN** both reach `squash_merge`
- **THEN** each uses its own temp worktree path and both merges complete with the correct per-branch content

#### Scenario: temp worktree is cleaned on exit

- **WHEN** a `squash_merge` completes (success or error)
- **THEN** its temp worktree directory is removed and `git worktree list` does not accumulate `_merge_tmp` entries

#### Scenario: crashed leftover does not block the next merge

- **GIVEN** a previous process died leaving a `_merge_tmp.*` worktree
- **WHEN** a new merge runs
- **THEN** the stale leftover is swept (it belongs to no live merge) and the new merge proceeds

### Requirement: Agent control runs the ship flow through the same cores

The ctl commands `git.push`, `ship.run`, `pr.create`, `pr.merge`, `pr.auto-merge`, `git.merge`, `git.complete-merge` and `session.cleanup-merged` SHALL call the same backend functions as the Tauri commands `git_push`, `git_ship`, `create_pr`, `gh_pr_merge`, `enable_pr_auto_merge`, `merge_session`, `complete_pending_merge` and `cleanup_merged_session`. The Tauri command SHALL be a thin wrapper over a core that takes no `tauri::State`. A fix to the ship flow SHALL therefore reach both entry points. `ship.run` SHALL emit `ship:progress` with `{session_id, stage, ok}` for each stage, and SHALL emit the `auto-merge` stage when auto-merge was requested, exactly as `git_ship` does.

#### Scenario: Ctl and dialog resolve the same base branch

- **GIVEN** a repository whose branches are `master` and `nergal/a-1` (no `main`)
- **WHEN** `pr.create` runs through ctl, and `create_pr` runs through the webview, for the same session
- **THEN** both SHALL open the PR against `master`

#### Scenario: Target branch override in ship

- **WHEN** `ship.run target_branch=develop pr_title="t" pr_body="b"` runs
- **THEN** the PR SHALL be created against `develop`, as the target picker of the ship dialog does

#### Scenario: Auto-merge stage

- **GIVEN** `ship.run auto_merge=true` creates PR number 12
- **WHEN** the stages finish
- **THEN** `ship:progress` SHALL be emitted last with `stage: "auto-merge"`

#### Scenario: The executor passes the core's failure through

- **GIVEN** `git push` fails with `rejected`
- **WHEN** the push core runs and the ctl executor reports it
- **THEN** the core error and the ctl error message SHALL both hold the text `git push failed:` followed by the git message
