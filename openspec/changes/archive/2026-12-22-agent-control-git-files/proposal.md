Linear: FRI-689 (parent FRI-679)

## Why

`agent-control-foundation` (FRI-687) gives agents one door into Nergal: `nergal ctl`, a command registry, two switches, a confirmation gate and an activity log. It ships 14 commands. An agent still cannot stage a file, commit, push, open a PR, approve a plan or edit a file through Nergal. The coverage ledger lists these as `Pending("FRI-689")`. This change adds them, so the git, ship, plan, task, OpenSpec and file surfaces of the app are reachable from the CLI.

Ceremony: **deep**. It adds 74 commands, extracts a dozen cores from Tauri commands, spawns `git` and `gh` from the daemon, and lets agents write files. Risk is high.

## What Changes

- 74 new `nergal ctl` commands in these groups, each one a registry entry with an args schema, a destructive rule and an executor:
  - git panel: status, info, changed files, diff, stage, unstage, commit, rename branch, recent commits, commit files and diffs, full stash (list, create, apply, pop, drop, show, branch), pull target, push, workspace branches, merge state, complete merge.
  - local branches: list, commits, open a session on a branch, delete.
  - ship and PR: ship, preview, create PR, PR status, PR list, PR diff, checks, merge, auto-merge, squash-merge into a target, cleanup of a merged session.
  - conflicts: list, versions, save a resolution, build the resolve prompt.
  - plans: get, list, load, save, diff, approve and reject through the same plan-review FIFO as the panel.
  - plan and spec annotations: list, add, delete, clear, counts.
  - tasks: list, clear completed, delete, delete all.
  - OpenSpec: list changes, read and write artifacts, show the directories.
  - files: list, search, read, write, editors, open in editor.
  - global search and session transcript read.
- Destructive commands raise the existing confirmation unless free mode is on: stash drop, delete branch, push, ship, PR merge, auto-merge, local merge, complete merge, merged-session cleanup, plan approve, plan save, file write, OpenSpec artifact write, conflict resolution save, task deletion and annotation clear.
- A caller may omit `session_id` on session-scoped commands. It then defaults to the caller's own session. External callers must pass it.
- Cores without `tauri::State` are extracted from the Tauri commands, so the command and the executor run the same code. The Tauri command becomes a thin wrapper. The pattern is `approve_worktree_core`.
- Blocking work: `git`, `gh` and filesystem work run on `spawn_blocking`. Reads have a timeout and a permit cap. Mutating commands are awaited to the end and never abandoned.
- A new `ctl/confine.rs` confines file and artifact paths. It builds on `fs_guard::resolve_within_base` and adds protected roots (Nergal config and data, agent config dirs, `.git`).
- Inside a ctl call, `git` and `gh` run without prompts (`GIT_TERMINAL_PROMPT=0`, SSH `BatchMode`, `GH_PROMPT_DISABLED=1`), scoped to ctl so the UI path is unchanged, and `gh` reads are killed at a deadline. A prompt can never hang an agent call.
- Plan decisions emit `plan:decided`, and git, task, annotation and plan writes emit `ctl:domain-changed`. The frontend refreshes the open panels from these events.
- `branch.open-session` and `session.cleanup-merged` need the webview. They use the foundation precheck, bridge and activation helper.
- The coverage ledger moves every `Pending("FRI-689")` entry to `Covered`, `NotAgentFacing` or `Pending("FRI-688")` (view-opening shortcuts that `ui.action` covers). The search entry moves from FRI-690 to this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-control` (created by FRI-687, not yet archived): ADDED requirements for the git, branch, ship and PR, conflict, plan, annotation, task, OpenSpec, file and search commands, for path confinement and for the refresh events.
- `ship-flow`: ADDED requirement that ctl push, ship, PR create, merge and cleanup use the same cores, the same stages and the same progress event as the dialog.
- `local-branches`: ADDED requirement that ctl open and delete keep the delete guards, the restore record and the per-repository lock.
- `plan-panel-multi-agent`: ADDED requirement that a ctl plan decision uses the plan-review FIFO and keeps the save-before-decision rule.
- `session-fs-access`: ADDED requirement for the extra confinement of agent-driven file and artifact writes.

## Impact

- Rust: `src-tauri/src/ctl/commands/` gains `git.rs`, `branch.rs`, `ship.rs`, `conflict.rs`, `plan.rs`, `annotation.rs`, `task.rs`, `openspec.rs`, `file.rs`, `search.rs`, `blocking.rs`, `resolve.rs`; `ctl/confine.rs` and `ctl/registry.rs` change; `ctl/host.rs` gains narrow methods. Cores are extracted in `commands/git.rs`, `ship_pr.rs`, `branches.rs`, `conflicts.rs`, `plans.rs`, `annotations.rs`, `tasks_costs.rs`, `files.rs`, `openspec.rs` and `workspaces_sessions.rs`. `worktree.rs` sets the no-prompt environment. `agents/claude_code/adapter.rs` gains a read-only FIFO peek. `ctl/coverage.rs` changes.
- Frontend: `src/lib/ctl/domainRefresh.ts` (new), `stores/hooks.ts` (`plan:decided`), `src/lib/ctl/frontend-commands.json` and `handlers.ts` (one internal handler for the session-removed transition).
- Also: `hooks/server.rs` keys the plan manager by the Nergal session id and keeps the review plan in its own slot (stored before the FIFO registers), extracts `handle_plan_review` so the plan arms are testable without an `AppHandle`, refuses ctl writes to project-local agent config (`.claude/` except `plans/`, `.codex/`, `.agents/`, `AGENTS.md`, `CLAUDE.md`, `.mcp.json`), (so the ctl plan commands see it and `load_plan` cannot replace it), `worktree.rs` gains `GhBin` and a thread-scoped no-prompt guard, and new `Precheck` variants (run through the read pools) resolve the target, pin it and fill the dialog details before any confirmation.
- No new crate, no migration, no new keybinding, no change to the hook socket.
- Depends on FRI-687 (registry, `CtlHost`, bridge, confirm gate, spawn guard, activity log, ledger). It is being built now, so every foundation fact below is marked for re-verification after the merge. FRI-688 adds `session.*` mutations, layout and `ui.action`. This change does not duplicate them.
- Security posture: the uid wall stays the only hard boundary. File and artifact writes are confined to the session root. Plan approval is destructive because it releases the human review gate of an agent.
