# Implementation Plan: agent-control-git-files

> Grounded in the worktree `fri-678` (branch `mufdidev/fri-678-terminal-capabilities`, base `5c302e31` plus the terminal batch and the FRI-687 work in progress), symbols verified 2026-12-13. The domain facts (Tauri commands, `worktree.rs`, plans, files, frontend) are stable. Every fact about `src-tauri/src/ctl/` and `mcp/` is read from FRI-687 files that are still being edited and is marked **(FRI-687, re-verify after merge)**. Phase 0 of tasks.md re-reads them before any code starts. Read proposal.md, specs/ and design.md first.

## Verified codebase facts (do not re-assume)

Foundation, read from the working tree **(FRI-687, re-verify after merge)**
- `src-tauri/src/ctl/registry.rs:26-36` `CommandSpec { name, summary, args_schema: fn() -> Value, destructive, read_only, executor, timeout_secs, public, precheck: Option<Precheck> }`. `:21-24` `Precheck` has one variant, `CreateWorktree`. `:230` `static REGISTRY: [CommandSpec; 16]` is a fixed-size array built with `const fn spec(...)` (`:209`). `:379` `registry() -> &'static [CommandSpec]`, `:383` `find`, `:413` `help_json`. `:179`/`:183` predicates are `fn(&Value, &AgentControlConfig) -> bool`.
- `src-tauri/src/ctl/registry_tests.rs:5-19` asserts an exact list `PUBLIC_NAMES: [&str; 14]` of public names, and `:21-32` the supported schema keywords (`type, enum, required, properties, additionalProperties, minimum, maximum, items, description, default`). Both must change here and in FRI-688.
- `src-tauri/src/ctl/schema.rs:5-65` is the validator: `type` (object, array, string, boolean, integer, number), `enum`, `minimum`, `maximum`, `required`, `properties`, `additionalProperties: false`, `items`. No `minLength`, `pattern` or `oneOf`. "Exactly one of `path` or `all`" and "non-empty after trim" are executor checks that return `invalid_args`.
- `src-tauri/src/ctl/mod.rs:139-202` `execute(ctx, caller, params, cancel)`; `:204-312` `run_call`: validate (`:212`), `authorize::decide` (`:216`), the `Precheck::CreateWorktree` branch (`:228-236`, readiness then `commands::session::check_create`), the confirm block (`:239-306`, `CONFIRM_TIMEOUT` 90 s `:30`), then `dispatch` (`:311`). `:323-359` `dispatch` is a `match spec.name` over the foundation commands, with a frontend fallback arm (`:344`) and an `internal` error arm (`:354`).
- `src-tauri/src/ctl/mod.rs:54-62` `CtlRuntime { host, config, proc_info, confirm_gate, spawn_guard, side_effects }`. `src-tauri/src/mcp/mod.rs:93` `DaemonContext { db: SharedDb, agents: AgentRuntimeState, delivery, worktree_gate, ctl }` and `:107` `CallerInfo { session: Option<String>, label, peer_pid }`. `ctx.with_db(|db| ...)` is the short DB lock helper (`ctl/commands/workspace.rs:8`). The daemon has no handle to `SharedPlanState`, `SharedPlanWatcher`, `PtyManager` or `AppHandle`.
- `src-tauri/src/ctl/host.rs:53-85` `CtlHost` trait: `frontend_ready`, `frontend_call`, `frontend_call_replay`, `confirm`, `emit(event, payload)`, `spawn_auto_approve`, `build_worktree`, `scratchpad_set_path`, `worktree_count`, `approve_request`, `resolve_request`, `record_activity`, `defer_activation`, `take_deferred`, `drain_deferred`. `NoopHost` (`:91`) and `ctl/fake_host.rs` implement it; every new method needs both.
- `src-tauri/src/ctl/app_host.rs:20-33` `AppCtlHost { app: AppHandle, bridge }`; its `build_worktree` fetches db, agents, plan watcher and `PtyManager` through `app.state()`. `:36-44` `emitter()` wraps `app.emit`.
- `src-tauri/src/ctl/commands/session.rs:101` `spawn_inputs(ctx, repo)`, `:235` `check_create`, `:259` `create_worktree` (pattern: `spawn_guard.try_acquire` → `host.build_worktree` → `drop(ticket)` → `activate_placed`), `:17` `failed(err)`, `:27` `placement(args)`, `:74` `limit_error(limit)`, `:316` `open`, `:352` `close`. Several of these are private.
- `src-tauri/src/ctl/spawn_guard.rs:102-106` `check` and `try_acquire(&SpawnRequest { caller_key, workspace_id, kind: SpawnKind::Create|Resume, free_disk, worktree_count, soft_cap, now })`.
- `src-tauri/src/mcp/mod.rs:254` `run_blocking_effect`: a dedicated `std::thread` named `ctl-effect` plus a oneshot, no timeout, "must not hold a blocking-pool slot". `ctl::execute` keeps running a started backend executor after the client closed (close watch cancels only the confirm wait).
- `src-tauri/src/ctl/coverage.rs:11-266` `TAURI_COMMANDS` and `:417-545` `SHORTCUT_ACTIONS`, flat `(&str, Coverage)` tables; `Coverage::{Covered(&str), Pending(&str), NotAgentFacing(&str), Frozen}` (`:1-6`). `coverage_tests.rs` asserts one entry per handler and that every `Covered(name)` is in `registry()`. 100 rows say `Pending("FRI-689")`. `("search", Pending("FRI-690"))` is at `:295`, `("open_in_editor", NotAgentFacing)` at `:216`, `("detect_editors", NotAgentFacing)` at `:211`.
- `src-tauri/src/lib.rs:533` opens `tauri::generate_handler![`. `lib.rs:394` builds `plan_state: SharedPlanState`, `:510` manages it, and `:977-1000` builds `DaemonContext` for the MCP server.
- `src/lib/ctl/frontend-commands.json` is the list of frontend executors; `src/lib/ctl/handlers.ts` holds the handlers; `src/lib/ctl/runRequest.ts` runs them; `handlers.ts` already imports `activateApprovedSession` and `openSessionAction`.

Git, ship and branch cores (stable)
- `src-tauri/src/commands/shared.rs:5` `blocking(work)` (`spawn_blocking`), `:58` `resolve_session_cwd(&Database, id)` (worktree path, else workspace repo path), `:39` `resolve_session_branch`, `:17` `resolve_session_base` (`main`, else `master`), `:81` `resolve_openspec_dir` (workspace override, else `<cwd>/openspec`).
- `src-tauri/src/commands/git.rs`: already `*_blocking(&SharedDb, ...)`: `get_git_status_blocking` (`:303`), `git_commit_blocking` (`:414`), `git_stash_list_blocking` (`:435`), `get_recent_commits_blocking` (`:535`), `git_push_blocking` (`:600`). Inline `State` bodies: `list_branches` (`:44`), `get_file_diff` (`:66`), `get_session_changed_files` (`:102`), `get_session_git_info` (`:139`, async), `git_rename_branch` (`:321`; syncs `worktree_branch` in the DB after the rename, `:344-356`), `git_stage_file` (`:361`), `git_unstage_file` (`:374`), `git_stage_all` (`:387`), `git_unstage_all` (`:396`), stash create, apply, pop, drop, show, branch (`:447-523`), `pull_target_into_session` (`:582`).
- `src-tauri/src/commands/ship_pr.rs`: `list_prs` (`:24`, `gh` at `:40`), `get_pr_diff` (`:96`, `gh` at `:108`), `get_pr_checks` (`:129`), `gh_pr_merge` (`:151`; strategy check `:158`; the `mergeable=false` marker `:182-184`), `get_pr_status_blocking` (`:200`), `create_pr` (`:233`; errors `session has no worktree branch` at `:251`; base is `main` else `master` `:265-270`), `complete_pending_merge` (`:276`), `has_pending_merge_blocking` (`:296`), `enable_pr_auto_merge` (`:305`), `gh_available` (`:318`), `get_pr_preview_data_blocking` (`:331`), `poll_pr_checks_blocking` (`:354`), `git_ship_blocking` (`:405`; takes `AppHandle` only to `emit("ship:progress", {session_id, stage, ok})` at `:461-470` and the `auto-merge` stage at `:482`).
- `src-tauri/src/commands/branches.rs`: `open_branch_session_core` (`:234`, `pub(crate)`), session id `format!("{}-{ts}", ...)` at `:279` (same-second collision, as FRI-687 found for worktree sessions), `delete_local_branch_core` (`:130`, `pub(crate)`), `local_branch_rows` (`:89`), `list_local_branches` (`:309`), `get_branch_commits` (`:323`), `get_scoped_commit_files` (`:348`), `get_commit_file_diff` (`:362`), `open_branch_session` (`:382`, also calls `extend_plan_watcher_for_session` and `agents.register_session`), `delete_local_branch` (`:405`). `CommitScope` at `:57` is `Session { session_id } | Workspace { workspace_id }`.
- `src-tauri/src/commands/workspaces_sessions.rs:885` `merge_session` (returns `MergeResult {success, conflict, message}`; a conflict is `Ok`), `:962` `cleanup_merged_session` (takes `AppHandle`, uses `agents.forget_session`, `crate::pty::emit_liveness(&app)` and `emit_threads_deleted(&AppBridge::new(app), ...)` at `:234`), `:572` `refuse_last_root_session`, `:593` `deleted_branches_record()` (`dirs::data_dir()/nergal/deleted-branches.log`).
- `src-tauri/src/worktree.rs:12-16` `git()` builds `Command::new("git")` with `no_window()` and no environment; `gh` is called with `Command::new("gh")` at `:1153`, `:1197`, `:1372`, `:1424`, `:1573` and in `commands/ship_pr.rs:40,108,171`. There is no timeout and no `GIT_TERMINAL_PROMPT`. `push` is at `:1233`, `ship` at `:1587`, `ShipStage` at `:1547` (`commit`, `push`, `pr`), `commit` at `:1080`.
- `src-tauri/src/commands/conflicts.rs:41` `save_conflict_resolution` writes through `fs_guard::resolve_within_base` (`:51`) but stages the raw `path` (`:53`). `:109` `enqueue_conflict_context` calls `HookState::set_pending_annotations` (global file).

Plans, annotations, tasks (stable)
- `src-tauri/src/plan_state.rs:7-33` `SharedPlanState = Arc<Mutex<PlanStateManager>>`; `get_or_create(session_id)`. `src-tauri/src/commands/plans.rs:24` `get_plan`, `:41` `save_plan`, `:53` `diff_plan`, `:75` `approve_plan` and `:85` `reject_plan` (legacy: no frontend caller, verified by grepping `"approve_plan"`, `"reject_plan"`, `"get_plan"`, `"save_plan"`, `"diff_plan"` in `src/`: no match), `:101` `save_plan_edits_if_dirty`, `:114` `submit_plan_decision(session_id, decision_path, approved, feedback, state, agent_state)`: saves a dirty plan first (`:122-125`), builds the payload (`:127-140`, deny preamble `YOUR PLAN WAS NOT APPROVED.`), claims the FIFO with `claim_pending_plan_fifo` (`:147-152`) and writes with `plan_fifo::write_plan_decision(.., 5 s)` on `spawn_blocking` (`:153-162`). `:333` `list_session_plans`, `:353` `get_session_plan_capability`, `:366` `load_plan`.
- `src-tauri/src/agents/claude_code/adapter.rs:44` `pending_plan_fifos: Arc<DashMap<String, PathBuf>>`, `:78` `register_pending_plan_fifo`, `:82` `release_pending_plan_fifo`, `:90` `claim_pending_plan_fifo(session_id, requested)` (atomic `remove_if`). There is no read-only accessor. `AgentRuntimeState.claude_code` is the adapter handle (`commands/plans.rs:148`).
- Two keys: `hooks/server.rs:1878-1889` registers the FIFO under `nergal_session_id`; `:1896-1905` stores the plan in `PlanStateManager` under the hook's `session_id`; `plan:ready` carries `nergal_session_id.unwrap_or(session_id)` (`:1915-1923`) and the panel sends that id back as `sessionId` to `submit_plan_decision`. Nergal does not pass `--session-id` to `claude`, so the two ids differ; `Session.agent_internal_session_id` (`hooks/server.rs:1382-1386`) holds the mapping. Confirmed by reading, not a maybe: with a Nergal id, `get_or_create` returns an empty manager. The fix is design D6: both `set_plan` sites (`:1731`, `:1904`) and the `runtime_dir` lookup (`:1724`, `:1897`) key by `nergal_session_id.unwrap_or(session_id)`.
- `src-tauri/src/worktree.rs:790-833` `file_diff` falls back to `git diff --no-index /dev/null <rel>` when the path exists, and an absolute path outside `cwd` skips `strip_prefix`; `worktree/local_branches.rs:186-196` `commit_file_diff` rejects rooted and `..` paths. `commands/files.rs:440-470` joins `vault_subdir` with `root.join(sub)` after rejecting only `..`. `commands/tasks_costs.rs:81-115` `get_transcript` takes the Claude Code id, filters `assistant` and `human` (`:115`). `worktree.rs:1423` `gh_available` runs `Command::new("gh")`. `worktree.rs:1433` `git merge --no-ff --no-commit <target>`. `commands/workspaces_sessions.rs:878-882` `MergeResult`.
- `src-tauri/src/ctl/redact.rs:45` `args_summary(command, args)` scrubs and cuts at `MAX_SUMMARY`; it is where `content` is masked **(FRI-687, re-verify after merge)**. FRI-688 (committed `f1821409`) adds `PrecheckOutcome { force_destructive, details }`, `DetailLine`, the `call_expired` guard and `tool_timeout_sec` / `MCP_TOOL_TIMEOUT`; FRI-690 calls `ctl::confine::protected_roots` (this change).
- `src/components/plan/PlanPanel.tsx:148-175`: Revise sets the review status `submitted`, Approve sets `idle`, then clear annotations. `src/stores/hooks.ts:340` `plan:review-closed` listener. `src/stores/plan.ts:33` `PlanReviewStatus`, `:35` `planReviewStatusMapAtom`.
- `src-tauri/src/commands/annotations.rs:10-121` annotation and spec annotation commands (lock the DB and call `db/annotations.rs:7-117`); `set_pending_annotations` (`:55`) writes the global `HookState`. Spec keys are `<change>/<artifact path>` (`src/components/spec/SpecPanel.tsx:125`). The plan annotation view reads rows once per mount (`AnnotatableMarkdownView.tsx:598`).
- `src-tauri/src/commands/tasks_costs.rs:12-48` task commands over `db/tasks_costs.rs:24,52`; `:81` `get_transcript` joins `format!("{session_id}.jsonl")` under `~/.claude/projects/*` without checking the id. `src/stores/hooks.ts:308` `tasks:update` listener sets `taskMapAtom`; `src/stores/tasks.ts:24-42` calls the delete commands.

Files, OpenSpec, search (stable)
- `src-tauri/src/fs_guard.rs:32` `resolve_within_base(base, rel)`: rejects `..`, accepts an absolute path only if it canonicalizes inside the base, canonicalizes the nearest existing ancestor for new files. It knows nothing of protected roots or `.git`.
- `src-tauri/src/commands/files.rs:165` `detect_editors`, `:186` `open_in_editor` (holds the DB lock for the whole function, `:203`), `:258` `list_directory` (holds the DB lock while reading the directory, `:263`), `:317` `search_files` (holds the DB lock across a full tree walk, `:326`; matches `.env`, skips other dotfiles, cap 500), `:371` `read_file_content`, `:383` `write_file_content` (`std::fs::write`, no size limit), `:399` `search` (global; builds `SearchContext` under the lock, runs the engine on `spawn_blocking`, `:479`). `src-tauri/src/search/mod.rs:35` `SearchQuery { text, scopes, case_sensitive, titles_only, max_results (default 50) }`, `:54` `SearchScope::{Vault, SessionTranscripts, OpenSpec, WorkspaceFiles { workspace_id }, All}` (`camelCase` tag `kind`).
- `src-tauri/src/commands/openspec.rs:114` `list_openspec_changes`, `:200` `resolve_artifact_path`, `:222` `read_openspec_artifact`, `:242` `write_openspec_artifact` (refuses `_master`, refuses a missing or archived change, `create_dir_all`s the parent), `:285` `get_workspace_openspec_dir`, `:326` `get_workspace_plans_dir`, `:365` `watch_openspec_for_session`. The openspec directory override is free text in the DB (`db/panels_misc.rs:203-260`).
- `src-tauri/src/platform/mod.rs:69` `ipc_dir()`, `src-tauri/src/config.rs:550` `Config::config_path()` (its parent is the Nergal config dir; FRI-687 moved it, re-verify), `dirs::data_dir()/nergal` for data (`commands/workspaces_sessions.rs:594`).
- `db-lock-discipline` spec: a command must not hold the database lock across file or subprocess work. `commands/files.rs:203,263,326` do. The ctl cores resolve the cwd under a short lock and drop it first.

Frontend refresh paths (stable)
- `src/stores/git.ts:56` `refreshGitInfoAtom(sessionId)`, `:328` `transitionAfterCleanupAction`. `src/components/git/GitPanel.tsx:277` and `PrViewer.tsx:551` call `cleanup_merged_session` then `transitionAfterCleanup`. `src/lib/ctl/handlers.ts` is where an internal `session.removed` handler is added.

## Execution order

0. Re-verify every **(FRI-687, re-verify after merge)** fact against the merged code. Record the diff of facts in progress notes outside the repo.
1. Registry shape: `registry()` over several arrays; the `Precheck` variants of this change; `CommandSpec: Clone`.
2. Pure helpers: `ctl/confine.rs` (pure `*_from` functions), `ctl/commands/blocking.rs` (`run_read_with`), `ctl/commands/resolve.rs`, `ctl/commands/refs.rs`, `ctl/commands/schemas.rs`, result cutting, `redact` masks.
3. `worktree.rs`: `GhBin`, the thread-scoped `NoPrompt` guard.
4. Core extraction, group by group, with the wrapper left thin and the existing tests untouched: git, ship/PR, branches, conflicts, plans (plus `peek_pending_plan_fifo`), annotations, tasks, openspec, files, search, transcript, merge and cleanup.
5. Executors and registry rows, group by group: git+stash, branch, ship/PR, cleanup, conflict, plan, annotation, task, openspec, file, search, transcript.
6. Host additions and frontend internal handler: `CtlHost` methods, `session.removed`.
7. Refresh events and frontend listeners: `ctl:domain-changed`, `plan:decided`.
8. Ledger rows.
9. Docs.

## Plan

### 1. Registry shape

- `ctl/registry.rs:230` stays as the foundation array; `registry()` (`:379`) becomes a `LazyLock<Vec<CommandSpec>>` that concatenates it with `commands::git_files::REGISTRY`. `CommandSpec` derives `Clone` (every field is `Copy`, `&'static` or a fn pointer). Whichever of FRI-688 and FRI-689 lands second adds only its slice to the concatenation.
- `Precheck` gains `FrontendReady`, `ResolveSession`, `ResolvePath`, `PlanReview`, `Cleanup` and `GhAvailable` (design D3). Each returns the `PrecheckOutcome { force_destructive: None, details }` shape FRI-688 introduces **(re-verify after merge)**; `run_call` (`ctl/mod.rs:228`) matches them next to `CreateWorktree`. If FRI-688 has not landed when this is built, this change adds `PrecheckOutcome` and `DetailLine` itself with the same field names and FRI-688 keeps its version on rebase. The dialog shows `details` before the arguments and the foundation cuts free text.
- `registry_tests.rs:5` changes from an equality check on `PUBLIC_NAMES` to a check that the foundation names are a subset and that every name matches the name regex; the 74 names of this change get their own list asserted as a subset.
- A schema helper `session_scoped(extra: Value, required: &[&str]) -> Value` in `ctl/commands/schemas.rs` adds the optional `session_id` property to an object schema and returns it, so 40 schemas do not repeat it.

### 2. Pure helpers

- `ctl/commands/resolve.rs`: `resolve_session(ctx, caller, args) -> Result<ResolvedSession { id, cwd, workspace_id, worktree_branch }, CtlError>`. Order: `args.session_id`, else `caller.session`, else `session_required`. Loads with `ctx.with_db(|db| db.find_session(id))` (`unknown_session` when `None`) and computes the cwd with `resolve_session_cwd` inside the same short lock. No subprocess runs under the lock. A workspace-scoped variant `resolve_workspace_repo(ctx, workspace_id)` uses `db.workspace_repo_path`.
- `ctl/confine.rs`: `struct ConfinementDirs { home, config_dir, data_dir, ipc_dir }`; pure `protected_roots_from(&ConfinementDirs) -> Vec<PathBuf>` (list in design D5; each existing root canonicalized, each missing one kept lexically; `~/.nergal-active` as a file root); `protected_roots()` builds the dirs from `dirs`/`config`/`platform` and calls it (public, FRI-690 uses it); pure `resolve_confined_with(&roots, &dirs, root, rel, Mode::{Read, Write})` and the thin `resolve_confined(root, rel, mode)` = `fs_guard::resolve_within_base` + `deny_protected` + for `Write` `deny_git_component` (components below the root) + `deny_home_dotfile` (root is `$HOME` and the first component below it starts with `.`). `deny_protected` compares `Path::starts_with` on canonical paths (whole components). The root itself is also checked, so a session root that is a protected root is `path_denied` for every file command. `fs_guard.rs` is not edited. No test sets a process environment variable.
- `ctl/commands/refs.rs`: `validate_ref(&str) -> Result<(), CtlError>` (empty, leading `-`, control chars, `git check-ref-format --branch`).
- `ctl/commands/blocking.rs`: `enum Pool { Local, Network }` with `static LOCAL: Semaphore (8)` and `static NETWORK: Semaphore (4)`; `run_read_with(sem, limit, f)` takes the permit, moves it into the closure so the thread drops it, and wraps the permit wait plus the call in `limit`; `run_read(pool, f)` passes 60 s. `run_effect(f)` on a dedicated thread plus oneshot like `mcp/mod.rs:254`. Both install the thread-local `NoPrompt` guard around the closure and return `Result<T, CtlError>`, mapping the closure's `String` error to `failed`. `cut_text(s, limit) -> (String, bool)` cuts on a char boundary. The timeout tests use real 150 ms limits and channel-gated closures: a running `spawn_blocking` task stops tokio's paused clock.
- `ctl/commands/mod.rs` registers a `git_files` module exposing `REGISTRY` and `dispatch(name, ctx, caller, args, authorized) -> Option<Result<Value, CtlError>>`; `ctl/mod.rs:344` calls it before the frontend fallback arm.

### 3. Subprocess environment

- `worktree.rs`: a `thread_local! NO_PROMPT: Cell<bool>` with an RAII `NoPrompt` guard (held by `run_read`/`run_effect`). While set, `git()` adds `GIT_TERMINAL_PROMPT=0` and, unless `GIT_SSH_COMMAND` is in the environment or `git config --get core.sshCommand` is non-empty (read once, `OnceLock`), `GIT_SSH_COMMAND=ssh -o BatchMode=yes`. The UI path, where the guard is not set, is unchanged.
- `worktree.rs`: `pub struct GhBin { program: PathBuf, deadline: Option<Duration> }` (`Default`: `gh`, no deadline) with `run(args, cwd) -> io::Result<Output>`: spawn, poll `try_wait` until the deadline, `kill` and return `TimedOut`. It sets `GH_PROMPT_DISABLED=1` while `NO_PROMPT` is set. It replaces the five `Command::new("gh")` calls in `worktree.rs` and the three in `commands/ship_pr.rs`; `gh_available` becomes `gh_available_with(&GhBin)`. The `gh` cores take `&GhBin`: the wrappers pass the default, ctl reads pass `GhBin::with_deadline(55 s)`, ctl effects pass the default, tests pass a stub script path. The two direct `Command::new("git")` calls in `commands/conflicts.rs:73,124` route through `git()`.

### 4. Core extraction

Rule for every row: the Tauri command keeps its signature, takes `State` values, clones what it needs and calls the core inside the same `blocking(...)` it uses today; the core takes `&SharedDb` (and `&AgentRuntimeState`, `&SharedPlanState` where listed) and never touches `State`, `AppHandle` or the DB lock across IO. Existing `*_blocking` functions become `pub(crate)` unchanged.

- `commands/git.rs`: `get_session_git_info_blocking` (`:147`) and `list_prs_blocking` (`ship_pr.rs:32`) already exist and only widen. New `git_status_core`, `changed_files_core`, `file_diff_core` (takes a confined path relative to the worktree), `stage_core(path|all)`, `unstage_core(path|all)`, `rename_branch_core`, `stash_*_core` (six), `pull_target_core`, `branches_core`; widen the five `*_blocking`.
- `commands/ship_pr.rs`: `create_pr_core`, `complete_pending_merge_core`, `enable_auto_merge_core`, `pr_list_core`, `pr_diff_core`, `pr_checks_core(workspace, number)`, `gh_pr_merge_core`; `git_ship_core(db, session_id, ..., on_stage: &dyn Fn(ShipStage, bool), on_auto_merge: &dyn Fn(bool))` replaces `git_ship_blocking`'s `AppHandle` parameter (`:406`); the wrapper builds the callbacks from `app.emit`.
- `commands/workspaces_sessions.rs`: `merge_session_core(db, session_id, target)`; `cleanup_merged_session_core(db, agents, effects: &dyn CleanupEffects, session_id)` where `trait CleanupEffects { fn session_forgotten(&self); fn threads_deleted(&self, ids: &[String]); }`, implemented once over `AppHandle` (`emit_liveness(&app)` and `emit_threads_deleted(&AppBridge::new(app), ...)`); the wrapper builds it from its handle and `AppCtlHost::cleanup_merged_session` from `self.app`. `merge_session_core` returns `MergeResult` unchanged; the executor maps it (design D12). `cleanup_preview_core(db, session_id) -> CleanupPreview { branch, target, commits_not_in_target, dirty }` backs the `Cleanup` precheck details.
- `commands/branches.rs`: the `{ws6}-{ts}` id at `:279` takes the process-wide stamp used by FRI-687's worktree builds. `open_branch_session_core` already exists; `AppCtlHost::open_branch_session(workspace_id, branch)` wraps it plus `extend_plan_watcher_for_session` and `agents.register_session` as `open_branch_session` (`:382`) does. `list_local_branches`, `get_branch_commits`, `get_scoped_commit_files` and `get_commit_file_diff` inline closures become `*_core(&SharedDb, ...)`.
- `commands/conflicts.rs`: `conflict_resolve_core(db, session_id, path, merged)` stages the guard-resolved path relative to the cwd, not the raw string. The ctl executor wraps it with `resolve_confined(.., Write)` first. Reads and `build_conflict_prompt` get cores.
- `commands/plans.rs`: `plan_get_core`, `plan_save_core`, `plan_diff_core`, `plan_load_core` over `&SharedPlanState`; `submit_plan_decision_core(plans, agents, session_id, decision_path, approved, feedback) -> Result<(), String>` holds `:122-185` and is synchronous (claim, save, FIFO write with its 5 s budget); the Tauri command wraps it in `spawn_blocking` and the executor drives it with `run_effect`. The `#[cfg(unix)]` claim-and-write branch and the `#[cfg(windows)]` branch (`:170`) stay in the one core body, so the ctl path takes the same branch as the panel. The Tauri command passes the `decision_path` it received. `hooks/server.rs` keys the plan manager by the Nergal id (design D6). `agents/claude_code/adapter.rs` gets `peek_pending_plan_fifo(&self, session_id) -> Option<PathBuf>` (`pending_plan_fifos.get(..).map(|e| e.clone())`). `list_session_plans` and `get_session_plan_capability` share `resolve_session_plan_capability` (`:312`) through a core over `&SharedDb` and `&AgentRuntimeState`.
- `commands/annotations.rs`, `commands/tasks_costs.rs`: each body becomes a core over `&SharedDb` (a one-line move).
- `commands/openspec.rs`: cores over `&SharedDb` for list, read, write and dirs. `resolve_artifact_path` (`:200`) is reused unchanged.
- `commands/files.rs`: `list_directory_core`, `search_files_core`, `read_file_core`, `write_file_core` take a resolved `&Path` root (so the caller drops the DB lock first and the ctl path can pick `resolve_confined`); `open_in_editor_core(cwd, editor_id, resolved_file)`; `detect_editors` is already pure. `search` (`:399`) splits into `build_search_context(db, active_workspace_id, vault_subdir)` and the engine call; the context builder rejects an absolute, rooted, `~` or `..` `vault_subdir` and requires the canonical joined path to stay inside the vault root. `read_file_core` opens the file, checks `metadata().len()`, seeks to `offset` and reads at most `limit` bytes through `Read::take`.
- `commands/tasks_costs.rs:81` `get_transcript` gets `transcript_core(claude_session_id, tail)` that validates the id and accepts entries typed `user` or `human`; the executor maps the Nergal id through `Session.agent_internal_session_id`.

### 5. Executors and registry rows

Columns: command, args (`*` = required, `S` = optional `session_id` added), destructive, reads or writes, reuses. All executors are `Backend`. "read" means `run_read`, "effect" means `run_effect`.

| Command | Args | Destructive | Kind | Reuses |
|---|---|---|---|---|
| `git.status` | S | never | read | `get_git_status_blocking` `git.rs:303` |
| `git.info` | S | never | read | `get_session_git_info` `git.rs:139` |
| `git.changed-files` | S | never | read | `get_session_changed_files` `git.rs:102` |
| `git.diff` | S, `file_path`* (`ResolvePath`, Read) | never | read, cut 1 MiB | `get_file_diff` `git.rs:66` |
| `git.stage` | S, `path`, `all` | never | effect | `git.rs:361`, `:387` |
| `git.unstage` | S, `path`, `all` | never | effect | `git.rs:374`, `:396` |
| `git.commit` | S, `message`* | never | effect | `git_commit_blocking` `git.rs:414` |
| `git.rename-branch` | S, `new_name`* | never | effect | `git.rs:321` |
| `git.commits` | S, `count`* (1-200) | never | read | `get_recent_commits_blocking` `git.rs:535` |
| `git.commit-files` | `scope`*, `hash`* | never | read | `branches.rs:348` |
| `git.commit-diff` | `scope`*, `hash`*, `file_path`* | never | read, cut | `branches.rs:362` |
| `git.branches` | `workspace_id`* | never | read | `git.rs:44` |
| `git.pull-target` | S, `target`* | never | effect | `git.rs:582` |
| `git.push` | S | always | effect | `git_push_blocking` `git.rs:600` |
| `git.pending-merge` | S | never | read | `ship_pr.rs:296` |
| `git.complete-merge` | S | always | effect | `ship_pr.rs:276` |
| `git.merge` | S, `target_branch`* | always | effect | `merge_session` `workspaces_sessions.rs:885` |
| `git.stash.list` | S | never | read | `git.rs:435` |
| `git.stash.create` | S, `message`* | never | effect | `git.rs:447` |
| `git.stash.apply` | S, `index`* (min 0) | never | effect | `git.rs:460` |
| `git.stash.pop` | S, `index`* | never | effect | `git.rs:473` |
| `git.stash.drop` | S, `index`* | always | effect | `git.rs:486` |
| `git.stash.show` | S, `index`* | never | read | `git.rs:499` |
| `git.stash.branch` | S, `index`*, `branch_name`* | never | effect | `git.rs:512` |
| `branch.list` | `workspace_id`* | never | read | `branches.rs:309`, `:89` |
| `branch.commits` | `workspace_id`*, `branch`* | never | read | `branches.rs:323` |
| `branch.open-session` | `workspace_id`*, `branch`*, `placement` | never (`FrontendReady` + spawn guard precheck) | effect | `open_branch_session_core` `branches.rs:234` |
| `branch.delete` | `workspace_id`*, `branch`*, `expected_sha`* | always | effect | `delete_local_branch_core` `branches.rs:130` |
| `ship.run` | S, `message`, `pr_title`*, `pr_body`*, `auto_merge`, `target_branch` | always | effect | `git_ship_blocking` `ship_pr.rs:405` |
| `ship.preview` | S | never | read | `ship_pr.rs:331` |
| `pr.create` | S, `title`*, `body`* | always (`GhAvailable`) | effect | `ship_pr.rs:233` |
| `pr.status` | S | never | read | `ship_pr.rs:200`, `:318` |
| `pr.list` | `workspace_id`* | never | read | `ship_pr.rs:24` |
| `pr.diff` | `workspace_id`*, `pr_number`* | never | read, cut | `ship_pr.rs:96` |
| `pr.checks` | S or (`workspace_id`, `pr_number`) | never | read | `ship_pr.rs:354`, `:129` |
| `pr.merge` | `workspace_id`*, `pr_number`*, `strategy` | always | effect | `ship_pr.rs:151` |
| `pr.auto-merge` | S, `pr_number`* | always | effect | `ship_pr.rs:305` |
| `session.cleanup-merged` | `session_id`* (required, not the caller's own) | always (`FrontendReady` + `Cleanup` precheck) | effect | `workspaces_sessions.rs:962` |
| `conflict.list` | S | never | read | `conflicts.rs:11` |
| `conflict.versions` | S, `path`* | never | read | `conflicts.rs:28` |
| `conflict.resolve` | S, `path`*, `merged`* | always | effect | `conflicts.rs:41` |
| `conflict.prompt` | S, `path`*, `ours`*, `theirs`*, `original_merged`*, `intent` | never | read | `conflicts.rs:58` |
| `plan.get` | S | never | read | `plans.rs:24` plus `peek_pending_plan_fifo` |
| `plan.list` | S | never | read | `plans.rs:333`, `:353` |
| `plan.load` | S, `path`* | never | read | `plans.rs:366` (path must sit in the resolved plans dir) |
| `plan.save` | S, `content`* | always | effect | `plans.rs:41` |
| `plan.diff` | S | never | read | `plans.rs:53` |
| `plan.approve` | S | always (`PlanReview`) | effect | `submit_plan_decision_core` `plans.rs:114` |
| `plan.reject` | S, `feedback`* | never (`PlanReview`) | effect | same |
| `annotation.list` | S | never | read | `annotations.rs:34` |
| `annotation.add` | S, `type`* (enum), `target`*, `content`* | never | effect | `annotations.rs:10` |
| `annotation.delete` | `id`* | never | effect | `annotations.rs:43` |
| `annotation.clear` | S | always | effect | `annotations.rs:49` |
| `spec-annotation.list` | `spec_key`* | never | read | `annotations.rs:90` |
| `spec-annotation.add` | `spec_key`*, `type`*, `target`*, `content`* | never | effect | `annotations.rs:66` |
| `spec-annotation.delete` | `id`* | never | effect | `annotations.rs:100` |
| `spec-annotation.clear` | `spec_key`* | always | effect | `annotations.rs:106` |
| `spec-annotation.counts` | `prefix`* | never | read | `annotations.rs:113` |
| `task.list` | S | never | read | `tasks_costs.rs:12` |
| `task.clear-completed` | S | always | effect | `tasks_costs.rs:22` |
| `task.delete` | S, `task_id`* | always | effect | `tasks_costs.rs:31` |
| `task.delete-all` | S | always | effect | `tasks_costs.rs:44` |
| `openspec.list` | S | never | read | `openspec.rs:114` |
| `openspec.read` | S, `change`*, `path`* | never | read, cut | `openspec.rs:222` |
| `openspec.write` | S, `change`*, `path`*, `content`* | always | effect | `openspec.rs:242` |
| `openspec.dirs` | `workspace_id`* | never | read | `openspec.rs:285`, `:326` |
| `file.list` | S, `path` (default `.`) | never | read | `files.rs:258` |
| `file.search` | S, `query`* | never | read | `files.rs:317` |
| `file.read` | S, `path`*, `offset`, `limit` | never | read, cut | `files.rs:371` |
| `file.write` | S, `path`*, `content`* | always | effect | `files.rs:383` |
| `file.editors` | none | never | read | `files.rs:165` |
| `file.open-in-editor` | S, `editor_id`*, `path` | never | effect | `files.rs:186` |
| `search.global` | `text`*, `scopes`, `case_sensitive`, `titles_only`, `max_results` (1-200), `active_workspace_id`, `vault_subdir` | never | read | `files.rs:399` |
| `session.transcript` | `session_id`* (Nergal id), `tail` (1-500) | never | read | `tasks_costs.rs:81` |

Prechecks per command: every `S` command and `git.pull-target`, `git.merge`, `git.stash.branch`, `branch.*`, `ship.run` use `ResolveSession` (session, selector pairs, `validate_ref` on `target`, `target_branch`, `branch_name`, `branch`); `git.diff`, `file.*`, `openspec.write`, `conflict.resolve`, `conflict.versions` use `ResolvePath`; `pr.*` and `ship.run` add `GhAvailable`.

That is 74 public commands. Two internal frontend commands, `session.removed` (args `{session_id, workspace_id}`) and `plan.draft-state` (args `{session_id}`, answers `{dirty}`), both `public: false`, are added to `frontend-commands.json` and `handlers.ts`.

Executor notes:
- Every session-scoped executor calls `resolve_session` first, runs the core through `run_read` or `run_effect`, echoes `session_id` in the result and, for an effect that succeeds, calls `emit_domain(host, domain, session_id)`.
- `git.stage` and `git.unstage` return `invalid_args` unless exactly one of `path` and `all: true` is present. `git.commit` trims the message and returns `invalid_args` when empty.
- `ship.run`: `host.emit("ship:progress", ...)` in the stage callback; result is the `ShipResult`. `pr.checks`: with `session_id` (or the own session) calls the poll core, with `workspace_id` and `pr_number` calls `get_pr_checks`; supplying both selectors is `invalid_args`. A missing `gh` returns `gh_unavailable` before the call (`worktree::gh_available()`, `worktree.rs:1423`), except `pr.status`, which reports `gh_available: false`.
- `git.merge`: `success` returns `ok`; `conflict` returns `ok` with `conflict: true` (`workspaces_sessions.rs:911-930`); `!success && !conflict` returns `failed` with the message.
- `branch.open-session`: `Precheck::FrontendReady` plus a spawn-guard `check` (`SpawnKind::Create`, `spawn_inputs`) before the dialog, `try_acquire` before the core, `host.open_branch_session(...)`, then `activate_placed(Create)` exactly as `create_worktree` does at `session.rs:259-312`.
- `session.cleanup-merged`: `FrontendReady` and `Cleanup` prechecks (refuse `self_target`, details: branch, commits not in target, dirty flag), then `host.cleanup_merged_session(session_id)`, then `host.frontend_call("session.removed", {session_id, workspace_id}, 10 s)`; a failure of the frontend half returns `ok` with `ui: "stale"` (the cleanup is done and must not be retried).
- `plan.get` returns `{session_id, path, content, has_edits, pending_review}`; `pending_review` is `peek_pending_plan_fifo(..).is_some()`. The `PlanReview` precheck (before any dialog) calls `peek_pending_plan_fifo`, returns `no_pending_review` on `None`, asks the webview `plan.draft-state` (a `dirty: true` answer is `plan_draft_unsaved`; an unready webview proceeds) and fills `details` with the plan file name and first heading. `plan.approve` and `plan.reject` then call `submit_plan_decision_core`, then `host.emit("plan:decided", {session_id, approved})` and `emit_domain("plans")`.
- `plan.load` canonicalizes `path` and requires it to sit inside the resolved plans directory of the session (`resolve_session_plan_capability` gives the dir); otherwise `path_denied`.
- `annotation.add`/`spec-annotation.add`: `id = uuid`, `start_meta`/`end_meta` = the JSON of `{"parentTagName":"","parentIndex":0,"textOffset":0}` (what the panel stores for a global comment, `PlanPanel.tsx:187-188`).
- `file.*` and `openspec.*` call `resolve_confined`. `file.read` uses `read_file_core`: open, size check, seek to `offset`, read at most `min(limit, 1 MiB)` bytes, `String::from_utf8` on that slice with a partial trailing sequence trimmed (`not_text` on invalid bytes), `next_offset` when more remains. `file.write` checks the 2 MiB limit before anything is created. The write-class commands show `details` with the confined relative path and the byte count; `redact::args_summary` masks `content` as `***(N bytes)` for `file.write`, `openspec.write`, `plan.save` and `conflict.resolve`.
- `file.open-in-editor`: `editor_id` must be in `KNOWN_EDITORS` (`files.rs:119`) and available; the path goes through `resolve_confined(Read)`; the process is spawned with `SpawnReaped` as `open_in_editor` does (`files.rs:242`).
- `search.global` builds `SearchQuery` from the args (serde, `scopes` default `[{"kind":"all"}]`), builds the context without holding the DB lock across the engine call, and uses `run_read`.
- `session.transcript` takes the Nergal id, loads the session, answers `not_applicable` when its agent is not Claude Code and `no_transcript` when `agent_internal_session_id` is empty, requires the internal id to match `^[A-Za-z0-9._-]{1,128}$`, then reads like `get_transcript` (types `assistant`, `user`, `human`) and returns the last `tail` entries with each content cut to 8000 chars.
- `search.global` validates `vault_subdir` (design D5); `git.diff` passes the confined path.
- Read executors that call `gh` use `run_read(Pool::Network, ..)` with `GhBin::with_deadline`; the rest use `Pool::Local`.

### 6. Host additions

- `CtlHost` gains `async fn open_branch_session(&self, workspace_id: String, branch: String) -> Result<Session, String>` and `async fn cleanup_merged_session(&self, session_id: String) -> Result<CleanupOutcome, String>`; `AppCtlHost` implements them with `app.state()` (as `build_worktree` does), `NoopHost` returns `Err("no app")`, `FakeHost` records and scripts them. The cleanup builds its `CleanupEffects` from `self.app`, so there is one implementation. `CtlRuntime` gains `plans: SharedPlanState`, built in `lib.rs:977-1000` from the existing `plan_state` clone (`lib.rs:394`).
- `ctl/commands/git_files/domain.rs`: `emit_domain(host, domain, session_id: Option<&str>, workspace_id: Option<&str>)` sends `ctl:domain-changed`.

### 7. Frontend

- `src/lib/ctl/domainRefresh.ts`: pure `refreshPlan(event) -> RefreshAction[]` plus a `bridge.ts` listener. Mapping: `git` → `refreshGitInfoAtom(session_id)` and the Git panel's refresh; `tasks` → `invoke("get_tasks")` into `taskMapAtom`; `annotations` → `invoke("get_annotations")` or `get_spec_annotations` written into `annotationMapAtom` / `specAnnotationMapAtom` (`stores/annotations.ts:34`), not through `loadedRef` (`AnnotatableMarkdownView.tsx:586-597` loads once per key); an event with `cleared: true` sets the entry to `[]`; `plans` → reload the plan state; `branches` → the Branches chip reload. Unit-tested as a pure mapping (vitest runs in node, no jsdom).
- `src/stores/hooks.ts` near `:340`: `plan:decided` listener that applies the two transitions of `PlanPanel.tsx:155-167` through a pure `applyPlanDecided(status, approved)`.
- `src/lib/ctl/handlers.ts` and `frontend-commands.json`: `session.removed` calls `transitionAfterCleanupAction` (`stores/git.ts:328`) with `{deletedSessionId, workspaceId, warnings: [], archivedPlansPath: null}`. The Rust test that compares the frontend executor names with the JSON picks it up. `plan.draft-state` returns `{dirty}` from a pure `isPlanDraftDirty(planState)` over the panel's editor state (Phase 0 locates where unsaved edits live: `planStateMapAtom` entry versus the editor component; the helper reads whichever holds them).

### 8. Ledger

Edit `ctl/coverage.rs` rows:
- `Covered`: `get_tasks` task.list, `clear_completed_tasks` task.clear-completed, `delete_task` task.delete, `delete_all_tasks` task.delete-all, `get_plan` plan.get, `save_plan` plan.save, `diff_plan` plan.diff, `submit_plan_decision` plan.approve, `list_session_plans` plan.list, `get_session_plan_capability` plan.list, `load_plan` plan.load, `save_annotation` annotation.add, `get_annotations` annotation.list, `delete_annotation` annotation.delete, `clear_annotations` annotation.clear, `save_spec_annotation` spec-annotation.add, `get_spec_annotations` spec-annotation.list, `delete_spec_annotation` spec-annotation.delete, `clear_spec_annotations` spec-annotation.clear, `count_spec_annotations_by_prefix` spec-annotation.counts, `list_branches` git.branches, `list_prs` pr.list, `get_pr_diff` pr.diff, `get_pr_checks` pr.checks, `poll_pr_checks` pr.checks, `gh_pr_merge` pr.merge, `merge_session` git.merge, `cleanup_merged_session` session.cleanup-merged, `get_transcript` session.transcript, `get_session_git_info` git.info, `get_file_diff` git.diff, `list_openspec_changes` openspec.list, `read_openspec_artifact` openspec.read, `write_openspec_artifact` openspec.write, `get_workspace_openspec_dir` and `get_workspace_plans_dir` openspec.dirs, `open_in_editor` file.open-in-editor, `detect_editors` file.editors, `get_git_status` git.status, `git_rename_branch` git.rename-branch, `git_stage_file` git.stage, `git_unstage_file` git.unstage, `git_stage_all` git.stage, `git_unstage_all` git.unstage, `git_commit` git.commit, the seven `git_stash_*` rows, `get_recent_commits` git.commits, `get_pr_status` pr.status, `gh_available` pr.status, `create_pr` pr.create, `git_push` git.push, `git_ship` ship.run, `get_pr_preview_data` ship.preview, `get_conflicted_files` conflict.list, `get_file_conflict_versions` conflict.versions, `save_conflict_resolution` conflict.resolve, `build_conflict_prompt` conflict.prompt, `pull_target_into_session` git.pull-target, `complete_pending_merge` git.complete-merge, `has_pending_merge` git.pending-merge, `enable_pr_auto_merge` pr.auto-merge, `get_session_changed_files` git.changed-files, `list_local_branches` branch.list, `get_branch_commits` branch.commits, `get_scoped_commit_files` git.commit-files, `get_commit_file_diff` git.commit-diff, `open_branch_session` branch.open-session, `delete_local_branch` branch.delete, `list_directory` file.list, `search_files` file.search, `read_file_content` file.read, `write_file_content` file.write, `search` search.global.
- `NotAgentFacing`: `approve_plan`, `reject_plan` (legacy, no frontend caller), `enqueue_conflict_context` and `set_pending_annotations` (global prompt injection; see design D10), `watch_openspec_for_session` (UI file watcher).
- Left to FRI-688 (its committed plan covers them): `init_git_repo`, `set_workspace_openspec_dir`, `set_workspace_plans_dir`. Left to FRI-690 where it already re-tagged them. Edit only this change's rows, never reorder or delete another plan's entry; keep each entry's most specific `Covered` value on rebase.
- Shortcuts: `Covered`: `save-file` file.write, `ship-session` ship.run, `push-session` git.push, `complete-merge` git.complete-merge, `clear-completed-tasks` task.clear-completed, `rename-branch` git.rename-branch, `open-ide` file.open-in-editor, `revise-or-resolve` plan.reject. `Pending("FRI-688")`: `open-plan`, `open-files`, `open-diff`, `open-spec`, `open-git`, `toggle-file-picker`, `toggle-annotations`, `toggle-annotation-mode`.
- `coverage_tests.rs` gains: no `Pending("FRI-689")` left; every public command of this change is named by a `Covered` row.

### 9. Docs

`docs/architecture.md` (Communication patterns) gets one line for `ctl:domain-changed`. `docs/patterns.md` is untouched (no new interaction pattern, no keybinding).

## Per-phase risk

- Phase 0 (foundation drift): [FRI-687 renames `CtlHost` methods, `Precheck`, `spawn_inputs` or the dispatch shape] → every dependency above is marked; the phase ends with a diff of facts and an edit of this file before code starts.
- Phase 1 (registry shape): [FRI-688 changes the same array] → the concatenation lives in one place; both changes append a slice; a conflict there is mechanical.
- Phase 2 (confine): [a protected root is missing, or `starts_with` on a lexical non-canonical root misses a symlinked home] → every root is canonicalized when it exists; a test builds a symlinked home; the test list covers one case per root.
- Phase 2 (blocking): [the permit is released at the timeout and the thread keeps running] → the permit is moved into the closure and dropped by the thread; a test with a 2-permit semaphore and a 150 ms limit holds both past their timeouts and asserts the third waits. [paused tokio time never advances while a `spawn_blocking` task runs] → limit and semaphore are parameters; no test uses `start_paused` for reads.
- Phase 3 (no-prompt env): [a test spawns a real `git push`] → tests use a local bare remote and a local TCP listener that answers `401`; none needs credentials, and none sets a process environment variable.
- Phase 4 (core extraction): [a wrapper changes behavior] → the wrapper holds no logic and existing tests run unchanged; there is one core per operation, and each executor test runs through `execute` against real temp state. [a core holds the DB lock across IO] → cores take the resolved path; `files.rs:203,263,326` are fixed in the cores only, and the wrappers use the cores too, which also fixes the UI path (behavior-preserving, documented).
- Phase 4 (plans): [the FIFO key and plan-manager key differ (`hooks/server.rs:1878` vs `:1904`)] → the hook re-keys the plan manager by the Nergal id (design D6); a test drives the real hook handler with two different ids and then reads, saves and decides with the Nergal id.
- Phase 4 (cleanup): [`cleanup_merged_session` partially fails] → the core returns the same warnings and `deleted`; the executor never retries; `ui: "stale"` is reported instead of an error after a successful backend cleanup.
- Phase 5 (effects): [a hung `git push` pins a thread] → documented residual; the no-prompt environment (HTTPS and SSH) removes the usual cause.
- Phase 5 (dialog budget): [a dialog or a long effect outlives the agent's MCP budget] → `call_expired` and the budget settings are FRI-688's; this change only relies on them and documents that `git.push` and `ship.run` finish after a client timeout.
- Phase 5 (destructive table): [a command is classified wrong] → the table is data in the registry; a test asserts the always-set explicitly, so a change shows up in review.
- Phase 5 (`plan.approve`): [it approves a plan the user never saw] → destructive; the `PlanReview` precheck puts the session name, the plan file name and its first heading in the dialog `details`, and the registry `when` text names the release of the review gate. A call with nothing pending never asks.
- Phase 6 (host trait): [a new `CtlHost` method forces edits to three implementations] → three small edits; the compiler lists them.
- Phase 7 (refresh): [the event arrives before the DB write is visible] → emit after the effect returns, never before; the refresh reads through the same commands the panel uses.
- Phase 8 (ledger): [a row is classified `Covered` with a name that does not exist] → `covered_entries_point_to_real_registry_commands` fails the build.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- `npx tsc --noEmit`
- `pnpm test`
- Manual walk rows in tasks.md group "Verification".
