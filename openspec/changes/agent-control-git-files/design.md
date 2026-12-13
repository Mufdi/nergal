## Context

`agent-control-foundation` (FRI-687) builds the door: `nergal ctl`, the registry, `ctl::execute`, the confirmation gate, the activity log and the coverage ledger. This change fills in the git, ship, plan, task, OpenSpec and file domains. FRI-679 asks that an agent controls all of Nergal from the CLI, so a command that exists in the UI must exist in `ctl` or be classified as not agent-facing.

State of the foundation today: it is being built in the working tree of the worktree `fri-678`. Every statement below about `ctl/` is read from those files and may still change. Each one is marked **(FRI-687, re-verify after merge)** where this change leans on it.

The surfaces in scope are Tauri commands that take `tauri::State<SharedDb>` and call `worktree.rs` (`git`, `gh` subprocesses), the plan manager, the annotation tables and the file system. About half of them already delegate to a `*_blocking(&SharedDb, ...)` function. The daemon holds the same `SharedDb` (`DaemonContext.db`), so those functions can be called as they are, once they are `pub(crate)`.

Three facts shape the design:

1. `ctl::execute` runs a backend executor inline on the connection task. Blocking work such as `git push` must not run there. **(FRI-687, re-verify after merge)**
2. The UI reads its git, task and annotation state from its own atoms and refreshes them when it acts. A change made through `ctl` is invisible until something refreshes it, so the backend must say what changed.
3. File commands are an escalation path. A workspace OpenSpec directory override can point anywhere, `.git/hooks` runs code, and a workspace can be the home directory. The existing guard `fs_guard::resolve_within_base` confines to a base but knows none of that.

## Goals / Non-Goals

**Goals:**
- Every pending FRI-689 ledger row becomes `Covered` or `NotAgentFacing`, or moves to FRI-688 when it only opens a view.
- One implementation per operation: the Tauri command and the ctl executor call the same core.
- No subprocess blocks the daemon, and no started side effect is abandoned.
- File and artifact writes cannot leave the session root, cannot touch Nergal or agent config, and cannot plant a git hook.
- The open panels stay in step with what an agent did.

**Non-Goals:**
- Workspace creation, session create, rename and delete, layout, panes and `ui.action` (FRI-688). `init_git_repo`, `set_workspace_openspec_dir` and `set_workspace_plans_dir` go to FRI-688, as its scope in the split names them.
- Linear, Obsidian, browser, scratchpad and settings (FRI-690).
- A new MCP tool surface. FRI-688 exposes the whole registry through its `ctl` tool, so these commands appear there without work here.
- Changing what the UI buttons do.

## Architecture

```mermaid
flowchart LR
  CLI["nergal ctl git.commit ..."] --> EX["ctl::execute<br/>validate, authorize, confirm"]
  EX --> RS["resolve_session<br/>own session or session_id"]
  RS --> BL["blocking::run_read / run_effect"]
  BL --> CORE["core fn (no tauri::State)<br/>commands/git.rs, ship_pr.rs, ..."]
  CORE --> WT["worktree.rs: git, gh<br/>GIT_TERMINAL_PROMPT=0"]
  CORE --> DB["SharedDb, plan state, FS"]
  EX --> LOG["activity::record"]
  BL --> DC["host.emit ctl:domain-changed"]
  DC --> FE["domainRefresh.ts<br/>refreshGitInfoAtom, tasks, annotations"]
  TAURI["Tauri command (webview)"] --> CORE
```

```mermaid
sequenceDiagram
  participant A as agent
  participant D as daemon (execute)
  participant U as user dialog
  participant C as plan core
  participant F as plan-review FIFO
  participant H as nergal hook plan-review
  participant W as webview
  H->>F: block on read (registered by PlanReview)
  A->>D: plan.approve session_id=S1
  D->>U: confirm (destructive, free mode off)
  U-->>D: Allow
  D->>C: submit_plan_decision_core(S1, approved)
  C->>C: save dirty plan (abort on failure)
  C->>C: claim registration of S1 (atomic)
  C->>F: write {"approved":true} on a blocking thread, 5 s budget
  H-->>A: Claude proceeds
  C-->>D: ok
  D->>W: plan:decided {S1, approved:true}
  W->>W: review state S1 = idle
```

## Decisions

### D1. One core per operation, called by the Tauri command and by the executor

Each Tauri command in scope keeps its name and signature and becomes a wrapper. The body moves to a `pub(crate)` function that takes `&SharedDb` (and `&AgentRuntimeState`, `&SharedPlanState` or a small effects trait where it needs them). Where the command already has a `*_blocking(&SharedDb, ...)` function (`get_git_status_blocking`, `git_commit_blocking`, `git_push_blocking`, `get_pr_status_blocking`, `poll_pr_checks_blocking`, `get_pr_preview_data_blocking`), the change only widens its visibility. The commands that do their work inline with `State` (stage, unstage, stash apply, pop, drop, show, branch, create, `pull_target_into_session`, `git_rename_branch`, `create_pr`, `complete_pending_merge`, `enable_pr_auto_merge`, `gh_pr_merge`, `get_pr_diff`, `get_pr_checks`, `merge_session`, the annotation, task and plan commands, the file commands) get a new `*_core`. The pattern is `approve_worktree_core` of FRI-687. `git_ship` takes an `AppHandle` only to emit `ship:progress`; its core takes a `&dyn Fn(ShipStage, bool)` stage callback, which the wrapper builds from the handle and the executor builds from `host.emit`. `cleanup_merged_session` takes an `AppHandle` for `emit_liveness` and the thread-deleted event; its core takes a `CleanupEffects` trait with those two methods, implemented over `AppHandle` in the wrapper and over `CtlHost` in the executor.

- Alternative: the executor calls `app.state::<SharedDb>()` and invokes the Tauri command function with a `State` built by hand. Rejected: `State` cannot be constructed outside Tauri without `AppHandle`, and the executors then need a live app in every test.
- Alternative: the executor shells out to `git` itself. Rejected: it would fork behavior (base-branch choice, branch-name sync after rename, plan archive on cleanup) and the ship-flow spec would then describe two implementations.
- Alternative: expose the Tauri commands to the daemon through `invoke`-style dispatch. Rejected: the daemon would depend on the webview-facing IPC layer, and `State` still needs an app.

### D2. Blocking policy: reads time out, effects run to the end

`ctl/commands/blocking.rs` has two entry points over `tokio::task::spawn_blocking`:

- `run_read(f)`: takes one of 8 permits from a `tokio::sync::Semaphore`, runs `f`, and wraps the wait in a 60 s timeout. On timeout it returns `command_timeout`. The blocking thread keeps running until its subprocess exits, but a read has no side effect, so abandoning the result is safe. The permit is released when the thread ends, not at the timeout, so hung `gh` calls count against the 8 and cannot exhaust the blocking pool. A ninth read waits for a permit inside the same 60 s.
- `run_effect(f)`: runs `f` on a dedicated thread with a oneshot for the result and no timeout. It mirrors `run_blocking_effect` of FRI-687 (`mcp/mod.rs:254`, **(FRI-687, re-verify after merge)**), which exists because a tool with a side effect must not be abandoned and must not hold a blocking-pool slot for minutes. A client that gave up (`client_timeout`, or a killed CLI) does not stop it: `execute` already runs a started backend executor to the end after the close watch fires. **(FRI-687, re-verify after merge)** The activity row is written when the effect ends, with the real outcome.

Ship, push, PR create and merge are network calls. `worktree.rs` has no timeout of its own (`push`, `ship`, `create_pr` call `Command::output()`), so a hung remote holds one blocking thread and one daemon connection. This is the cost of never abandoning an effect: the alternative is an effect that may or may not have happened. `git()` sets `GIT_TERMINAL_PROMPT=0` and the `gh` calls set `GH_PROMPT_DISABLED=1`, so the common hang (a credential prompt on the launcher's terminal) fails fast instead. A configured credential helper still works.

- Alternative: kill the child process at a timeout. Rejected for effects: `Command::output()` hides the child; killing a `git push` mid-way leaves a lock or a half-pushed branch. Reads could be killed, but that needs a `worktree.rs` refactor to hold the `Child`, and the permit cap bounds the damage.
- Alternative: run effects detached and return an operation id to poll. Rejected: it changes the one-call contract of the CLI and the confirm-then-run semantics of the foundation, for a case (hung remote) the user can see in the log.
- Alternative: a timeout for effects too, returning `command_timeout` while the thread continues. Rejected: it gives the agent a failure for something that may succeed, and it retries.

### D3. A session-scoped command defaults to the caller's own session

`resolve_session(ctx, caller, args)` returns `(session_id, cwd)`. It takes `args.session_id`, else `caller.session` **(FRI-687, re-verify after merge: `CallerInfo.session` is the resolved session id, and an `unverified:` caller also carries one)**, else `session_required`. It then loads the session with `db.find_session` and returns `unknown_session` when it is missing. The cwd is the one `resolve_session_cwd` computes. An agent inside session S1 that runs `nergal ctl git.commit message=x` therefore commits in its own worktree.

An `unverified:` caller (an agent that set `NERGAL_SESSION_ID` to a lie, found by `ancestor_session`) has the session id of the real ancestor, not the claimed one, so the default cannot be spoofed to another session. Acting on another session still needs an explicit `session_id`, which is allowed: the foundation decided that the uid wall is the boundary, and orchestration across sessions is the point of FRI-679.

- Alternative: always require `session_id`. Rejected: every call from inside a session would carry an id the agent has to look up first, and agents that guess wrong act on the wrong tree.
- Alternative: default to the focused session of the UI. Rejected: the focus changes while the agent works.

### D4. Destructive rule per command

The user fixed the list: stash drop, delete branch, merge, merged-session cleanup, push, and writing files and artifacts. The rule applied to the rest follows one test: does the call lose data that cannot be recovered with one more command, run or publish code, or release a human gate?

| Command | Rule | Why |
|---|---|---|
| `git.push`, `ship.run` | always | publishes; ship includes push (user list) |
| `pr.merge`, `pr.auto-merge`, `git.merge`, `git.complete-merge` | always | merge class (user list). Auto-merge merges later without a human. |
| `git.stash.drop`, `branch.delete`, `session.cleanup-merged` | always | data loss (user list) |
| `file.write`, `openspec.write`, `conflict.resolve`, `plan.save` | always | file writes (user list). Conflict resolve overwrites a file. A plan is a file the agent executes later. |
| `plan.approve` | always | releases the human plan review of an agent. A prompt-injected agent could otherwise approve its own proposal on another session. Not on the user's list: **decision made here**. |
| `task.clear-completed`, `task.delete`, `task.delete-all` | always | tombstones; the split already marks `clear-completed-tasks` destructive for `ui.action` |
| `annotation.clear`, `spec-annotation.clear` | always | bulk data loss. Single deletes and adds are not. |
| `pr.create`, `plan.reject`, `git.stage`, `git.unstage`, `git.commit`, `git.rename-branch`, `git.stash.create`, `.apply`, `.pop`, `.branch`, `git.pull-target`, `branch.open-session`, `file.open-in-editor`, `annotation.add`, `annotation.delete`, reads | never | reversible with one command, or no loss. `pr.create` is public but reversible by closing the PR; `plan.reject` only sends feedback. |

`git.stash.pop` drops the entry only after a clean apply, so it is `never`. `git.pull-target` can leave a pending merge but loses nothing; `git.complete-merge` is the commit and is destructive.

- Alternative: every mutating command destructive. Rejected: the foundation rejected it for settings, and a dialog per `git.stage` would make agents unusable with free mode off and train blind clicking.
- Alternative: `Depends` rules, for example `git.commit` destructive on a protected branch. Rejected: Nergal has no notion of protected branches.

### D5. Confinement: a second layer over `fs_guard`, only for ctl

`ctl/confine.rs` exposes `resolve_confined(root, rel, mode) -> Result<PathBuf, CtlError>` with `mode` of `Read` or `Write`. It calls `fs_guard::resolve_within_base(root, rel)` unchanged, then checks the canonical result against `protected_roots()` and, for `Write`, against the `.git` component rule. A violation is `path_denied`.

`protected_roots()` is computed once per call from `dirs`: the parent of `config::config_path()`, the Nergal data directory, `platform::ipc_dir()`, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh`, `~/.gnupg`, and the file `~/.nergal-active`. Each root is canonicalized when it exists, and kept lexically when it does not. A target is denied when its canonical path `starts_with` a root, which compares whole components, so `~/.config-backup` is not matched by `~/.config`. The rules apply to the canonical path, so a symlink inside the root that points to a protected root is caught.

The `.git` rule is for writes only. `.git/hooks/*`, `.git/config` and the worktree `.git` file are code-execution and repository-corruption paths. Reading `.git/HEAD` or `.gitignore` stays allowed (the agent can read them with `cat`).

The OpenSpec directory is a second base. A workspace override (`set_workspace_openspec_dir`, FRI-688) may point outside the repository by design. `openspec.*` resolves its base through `resolve_openspec_dir` and then runs the same protected-root check on the base itself, so an override that names the Nergal config directory yields `path_denied` for every artifact. This is the composition risk: a future `workspace.set-openspec-dir` in FRI-688 must be destructive, because it moves where `openspec.write` writes. This change records the dependency in the open risks and does not edit the FRI-688 change.

The Tauri commands keep calling `fs_guard` directly, so the webview editor is unchanged.

- Alternative: add the protected roots and the `.git` rule inside `fs_guard`. Rejected: it would change `write_file_content` for the user's own editor (a person may edit `.git/info/exclude` or a dotfile under `~/.config` in a home-rooted workspace), and the spec for `session-fs-access` says those commands keep their behavior.
- Alternative: an allowlist of writable extensions. Rejected: it blocks legitimate source files and does not stop `.git/hooks` (no extension).
- Alternative: deny reads of `.env*`. Rejected: the agent already has a shell in the same tree, so it adds friction and no safety; the secret rule (never print secrets into the session) is a rule for the model, not a path rule.

### D6. Plan decision: read the registration, reuse the FIFO core

`submit_plan_decision` takes `decision_path` from the webview, which got it from the `plan:ready` event. A ctl caller does not have it, and must not be allowed to name a path. The core therefore takes the session id only: a new `ClaudeCodeAdapter::peek_pending_plan_fifo(&self, session_id) -> Option<PathBuf>` reads the registration without consuming it, and the core then calls the existing `claim_pending_plan_fifo(session_id, &path)`. The claim is the atomic step that already stops two submits for one review. Both `plan.approve` and `plan.reject` go through `submit_plan_decision_core(deps, session_id, decision_path, approved, feedback)`, extracted from the Tauri command. The command passes the path it was given. The executor passes the peeked one.

After the write, the executor emits `plan:decided {session_id, approved}`. A listener in `stores/hooks.ts` sets `planReviewStatusMapAtom[session]` to `idle` (approve) or `submitted` (reject), the same two transitions `PlanPanel.tsx` makes after `invoke("submit_plan_decision")`. Without it the panel would keep showing `pending_review` with live buttons until `PostToolUse` emits `plan:review-closed`, and then read "Answered in the terminal", which is false.

`plan.reject` needs a non-empty `feedback`. The panel builds the feedback from the frontend annotation store (`serializeAnnotations`). That serializer lives in TypeScript and the annotations in the store are not always in the database, so ctl takes the text directly. Annotations the user drew stay in the panel.

- Alternative: `plan.approve` runs in the frontend and clicks the panel's handler. Rejected: it needs the plan panel mounted for that session, and the whole point of the FIFO is that it works headless.
- Alternative: take `decision_path` as a ctl argument. Rejected: the caller would name a file the daemon then writes to. The FIFO check (`O_NOFOLLOW`, `fstat` is-FIFO, claim by registered path) makes it safe, but there is no reason to offer the argument.
- Alternative: consume the registration at `plan.get`. Rejected: reading must not change state.

### D7. UI sync: one refresh event, and a precheck for the commands that need the window

Commands that change data the UI mirrors emit `ctl:domain-changed {domain, session_id?, workspace_id?}` after success, through `host.emit` **(FRI-687, re-verify after merge: `CtlHost::emit(event, payload)` is in the trait today)**. `src/lib/ctl/domainRefresh.ts` maps the domain to the refresh the panel already has: `git` runs `refreshGitInfoAtom(sessionId)` and the git panel refresh, `tasks` reloads the task store with `get_tasks`, `annotations` reloads the annotation atoms for the session or spec key, `plans` reloads the current plan, `branches` triggers the Branches chip reload. A failed command emits nothing.

Two commands change the session list and cannot be left stale. `branch.open-session` creates a session and must place it in a pane. It reuses `session.activate-new` and `activate_with_retry` of FRI-687, and the `Precheck` of the spawn guard (`Precheck::CreateWorktree`, **(FRI-687, re-verify after merge)**), extended with a `FrontendReady` variant for commands that only need the window. `session.cleanup-merged` deletes the session and its worktree. After the backend work it calls a new internal frontend command `session.removed` (not public, like `session.activate-new`), whose handler runs `transitionAfterCleanup`, the function the Git panel runs after the same Tauri command. Both commands check webview readiness before the dialog, so a call that cannot finish its UI half never starts the effect.

- Alternative: make them frontend executors that invoke the Tauri command from the webview. Rejected: the cleanup would not run while the webview reloads, and the confirm and activity log would split across two paths.
- Alternative: poll or watch the repository for changes. Rejected: no watcher exists for git state, and the refresh paths in the panels are already event driven.
- Alternative: leave the UI stale and rely on the next focus refresh. Rejected for cleanup and open: the session list would show a deleted session that cannot start.

### D8. `branch.open-session` is a spawn, so it uses the spawn guard and a unique id

`open_branch_session_core` builds the session id as `{ws6}-{ts}` (`commands/branches.rs:279`), the format FRI-687 found to collide in one second. It gets the same fix: the id and slug take the process-wide stamp `{ws6}-{ts}-{n}` of `BuildStamp` **(FRI-687, re-verify after merge)**. `branch.open-session` goes through the spawn guard (`worktree_limit`, `rate_limited`, free disk) because it creates a worktree, and uses `SpawnGuard::check` before any dialog and `try_acquire` before the build, as `session.create-worktree` does. **(FRI-687, re-verify after merge)** The per-repository lock of `local-branches` stays in the core.

- Alternative: no guard, since the user's UI has none. Rejected: an agent can loop; the guard exists for that.

### D9. Subprocess hygiene and result size

`git()` in `worktree.rs` sets `GIT_TERMINAL_PROMPT=0`; the `gh` call sites set `GH_PROMPT_DISABLED=1`. This applies to the UI too. A GUI-launched app has no terminal for a prompt, so the UI path only changes when Nergal was started from a terminal, where a prompt was an accidental hang.

Results are cut at 1 MiB per text field with `truncated: true`. The transport frame cap is 16 MiB (`mcp/transport.rs`), but an agent that gets a 10 MiB diff in its context pays for it. `file.read` pages with `offset` and `limit`. `file.write` refuses above 2 MiB. `session.transcript` cuts each entry at 8000 characters and returns the tail.

### D10. What stays out, and why

- `enqueue_conflict_context` stages a long prompt as pending annotations through `HookState::set_pending_annotations` and returns a seed line that the button types into the terminal. The pending-annotations file is global, so one agent could place text into the next prompt of any session. It is `not_agent_facing`. An agent that wants to hand a conflict to another session uses `conflict.prompt` (which builds the same text) and `send_to_session` or FRI-688's `session.send`, which carry sender labels.
- `set_pending_annotations` (the spec panel's "send annotations") is `not_agent_facing` for the same reason.
- `watch_openspec_for_session` retargets a file watcher for the UI. `not_agent_facing`.
- `approve_plan` and `reject_plan` (the legacy Tauri commands) have no frontend caller and do not write a decision; `not_agent_facing`.
- `init_git_repo`, `set_workspace_openspec_dir`, `set_workspace_plans_dir`: FRI-688 names them in its scope. The ledger rows move to `Pending("FRI-688")`.
- The view-opening shortcut actions (`open-plan`, `open-files`, `open-diff`, `open-spec`, `open-git`, `toggle-file-picker`, `toggle-annotations`, `toggle-annotation-mode`) become `Pending("FRI-688")`: `ui.action` covers them. Shortcut actions that run an operation this change covers (`ship-session`, `push-session`, `complete-merge`, `clear-completed-tasks`, `rename-branch`, `save-file`, `open-ide`, `revise-or-resolve`) become `Covered`.

### D11. The `search` row moves from FRI-690 to this change

The foundation ledger put the global `search` command under FRI-690. The split lists "búsqueda global" in sub-issue 3. `search.global` is a read over workspace files, OpenSpec, transcripts and the vault. The Vault scope reads Obsidian notes, which is FRI-690's domain; the scope is part of one engine call, so the command passes it through and the vault root is resolved as today. The ledger entry becomes `Covered("search.global")`.

## Risks / Trade-offs

- [A hung `git push` or `gh` call holds a blocking thread and a daemon connection with no timeout] → effects cannot be abandoned by design; prompts are disabled so the usual hang fails fast; the activity row appears at the end; the CLI `client_timeout` hint says the operation may have completed.
- [A read-only `gh` hang exhausts blocking threads] → 8-permit semaphore; the permit is held until the thread ends.
- [`plan.approve` still lets a free-mode agent approve plans of other sessions] → free mode is the user's explicit "no confirmations" choice; the log and toast still show who approved what.
- [`file.write` plus FRI-688's `workspace.set-openspec-dir` moves writes outside the repo] → `openspec.*` checks the resolved base against protected roots; FRI-688 must mark the setter destructive. Recorded as an open risk.
- [A symlink race between canonicalization and the write] → the same TOCTOU window `fs_guard` has today, now also in ctl; the paths are same-uid and the guard re-resolves on every call. Accepted, as in the existing spec.
- [The extracted cores drift from the Tauri wrapper] → the wrapper holds no logic; the existing tests run unchanged against the wrapper, and a parity test per group calls the core twice (wrapper path and executor path).
- [`GIT_TERMINAL_PROMPT=0` changes the UI when Nergal runs from a terminal] → the prompt could only appear on that terminal and could not be answered from the UI; the change turns a hang into an error.
- [Result truncation hides data] → `truncated: true` and `next_offset` are explicit; `file.read` pages.
- [FRI-687 changes `execute`, `CtlHost` or the registry types before it merges] → every dependency is marked in implementation.md; Phase 0 of tasks re-verifies them before code starts.
- [Cores hold the database lock across file or subprocess work (`commands/files.rs:203,263,326` do today), which the `db-lock-discipline` spec forbids for new code] → the file cores take a resolved root, so the lock is dropped before any IO; the wrappers use the same cores, which fixes the webview path without changing its result.
- [The command count (74 public commands) makes `help --json` long] → help takes a command name; FRI-688's MCP `ctl_help` takes a prefix. Names share domain prefixes, so a prefix filter in `help` (`help git`) is a cheap follow-up and is not built here.

## Migration Plan

- No schema change, no config key, no migration.
- Behavior of existing Tauri commands is unchanged, except the no-prompt environment of `git` and `gh`.
- Rollback: turn agent control off. The new commands are unreachable; the extracted cores are behavior-preserving. A full revert of this change restores the old bodies.
- Ship order: land after FRI-687 merges. FRI-688 can land before or after; the shared edit is `ctl/coverage.rs` (merge conflicts there are mechanical) and `ctl/registry.rs` (both append entries).

## Open Questions

- FRI-688 owns `workspace.set-openspec-dir`, `workspace.set-plans-dir` and `workspace.init-git`. Confirm it marks the two setters destructive (they redirect where `openspec.write` and `plan.load` act). Not decided here.
- Confirm that `plan.approve` is destructive (decision made here, not by the user). Reversible: one row of the registry.
- Confirm that `pr.create` is not destructive. It publishes a PR but one close undoes it.
