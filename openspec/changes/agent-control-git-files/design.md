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
- Workspace creation, session create, rename and delete, layout, panes and `ui.action` (FRI-688). `init_git_repo`, `set_workspace_openspec_dir` and `set_workspace_plans_dir` are covered by FRI-688 (its committed plan); the two directory getters stay here as `openspec.dirs`.
- Linear, Obsidian, browser, scratchpad and settings (FRI-690).
- A new MCP tool surface. FRI-688 exposes the whole registry through its `ctl` tool, so these commands appear there without work here.
- Changing what the UI buttons do.

## Architecture

```mermaid
flowchart LR
  CLI["nergal ctl git.commit ..."] --> EX["ctl::execute<br/>validate, authorize"]
  EX --> PC["Precheck: resolve session, confine path,<br/>validate refs, details for the dialog"]
  PC --> CF["confirm (destructive, free mode off)"]
  CF --> BL["blocking::run_read / run_effect<br/>NoPrompt guard"]
  BL --> CORE["core fn (no tauri::State)<br/>commands/git.rs, ship_pr.rs, ..."]
  CORE --> WT["worktree.rs: git, GhBin<br/>no-prompt env inside ctl"]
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
  D->>D: precheck: registration exists, pin FIFO path and plan fingerprint
  D->>U: confirm with details (plan file, session)
  U-->>D: Allow
  D->>C: submit_plan_decision_core(S1, approved, pinned path)
  C->>C: save dirty plan (abort on failure)
  C->>C: claim the pinned registration (atomic)
  C->>F: write {"approved":true} on a blocking thread, 5 s budget
  H-->>A: Claude proceeds
  C-->>D: ok
  D->>W: plan:decided {S1, approved:true}
  W->>W: review state S1 = idle
```

## Decisions

### D1. One core per operation, called by the Tauri command and by the executor

Each Tauri command in scope keeps its name and signature and becomes a wrapper. The body moves to a `pub(crate)` function that takes `&SharedDb` (and `&AgentRuntimeState`, `&SharedPlanState` or a small effects trait where it needs them). Where the command already has a `*_blocking(&SharedDb, ...)` function (`get_git_status_blocking`, `git_commit_blocking`, `git_push_blocking`, `get_pr_status_blocking`, `poll_pr_checks_blocking`, `get_pr_preview_data_blocking`), the change only widens its visibility. The commands that do their work inline with `State` (stage, unstage, stash apply, pop, drop, show, branch, create, `pull_target_into_session`, `git_rename_branch`, `create_pr`, `complete_pending_merge`, `enable_pr_auto_merge`, `gh_pr_merge`, `get_pr_diff`, `get_pr_checks`, `merge_session`, the annotation, task and plan commands, the file commands) get a new `*_core`. The pattern is `approve_worktree_core` of FRI-687. `git_ship` takes an `AppHandle` only to emit `ship:progress`; its core takes a `&dyn Fn(ShipStage, bool)` stage callback, which the wrapper builds from the handle and the executor builds from `host.emit`. `cleanup_merged_session` takes an `AppHandle` for `emit_liveness` and the thread-deleted event; its core takes a `CleanupEffects` trait with those two methods, implemented over `AppHandle` for both callers: the wrapper passes its handle and the executor reaches the core through one `CtlHost::cleanup_merged_session` method that builds the same implementation from the app (tests pass a recording implementation to the core). `submit_plan_decision_core` is synchronous (save a dirty plan, then claim the registration, then the FIFO write with its 5 s budget, in that order as `plans.rs:122-152` does today: a failed save must leave the registration for the hook, because a claimed registration strands the hook until its backstop) so `run_effect` can drive it; the Tauri command wraps it in `spawn_blocking` and keeps the `#[cfg(unix)]` and `#[cfg(windows)]` split inside the one core body, so the ctl path on Windows takes the same branch as the panel. Some commands already have cores (`get_session_git_info_blocking` at `commands/git.rs:147`, `list_prs_blocking` at `commands/ship_pr.rs:32`): those only widen visibility.

- Alternative: the executor calls `app.state::<SharedDb>()` and invokes the Tauri command function with a `State` built by hand. Rejected: `State` cannot be constructed outside Tauri without `AppHandle`, and the executors then need a live app in every test.
- Alternative: the executor shells out to `git` itself. Rejected: it would fork behavior (base-branch choice, branch-name sync after rename, plan archive on cleanup) and the ship-flow spec would then describe two implementations.
- Alternative: expose the Tauri commands to the daemon through `invoke`-style dispatch. Rejected: the daemon would depend on the webview-facing IPC layer, and `State` still needs an app.

### D2. Blocking policy: reads time out, effects run to the end

`ctl/commands/blocking.rs` has two entry points over `tokio::task::spawn_blocking`:

- `run_read(pool, f)`: `run_read_with(pool, limit, f)` with the production limit of 60 s. Two pools, each a `tokio::sync::Semaphore`: `Local` (8 permits) for git, files, tasks, annotations and plans, and `Network` (4 permits) for every `gh` read (`pr.status`, `pr.list`, `pr.checks`, `pr.diff`, `ship.preview`). A hung network read can therefore never starve a local read. The function takes a permit, runs `f` on `spawn_blocking`, and wraps the wait in the timeout; on timeout it returns `command_timeout`. The permit is released when the thread ends, not at the timeout. A ninth local read waits for a permit inside the same 60 s. The pools live in a `Pools { local, network }` value held by `CtlRuntime` (production 8 and 4), so a test builds its own and parallel tests never share permits. The pool, the limit and the semaphore are parameters of `run_read_with`, because a running `spawn_blocking` task stops tokio's paused clock from advancing (the reason `run_blocking_effect` is a dedicated thread, `mcp/mod.rs:254`), so the tests use a 150 ms limit, a 2-permit semaphore and closures gated by a channel instead of virtual time.
- Network reads also die with their deadline. `gh` calls go through one `GhBin` value (program path plus optional deadline) in `worktree.rs`: `GhBin::run(args, cwd)` without a deadline is the existing `Command::output()`. With a deadline it spawns the child with piped stdout and stderr, drains both on two reader threads while it polls `try_wait`, kills the child at the deadline and joins the readers (polling without draining would block the child at the 64 KiB pipe buffer, and every large `pr.diff` would time out). The ctl read cores pass `GhBin::with_deadline(55 s)`; the Tauri wrappers and every effect pass the default, so UI behavior and effects are unchanged. `GhBin` is also the seam for tests: `CtlRuntime.gh` holds the program path, and a stub script replaces `gh` with no change to `PATH`.
- `run_effect(f)`: runs `f` on a dedicated thread with a oneshot for the result and no timeout. It mirrors `run_blocking_effect` of FRI-687 (`mcp/mod.rs:254`, **(FRI-687, re-verify after merge)**), which exists because a tool with a side effect must not be abandoned and must not hold a blocking-pool slot for minutes. A client that gave up (`client_timeout`, or a killed CLI) does not stop it: `execute` already runs a started backend executor to the end after the close watch fires. **(FRI-687, re-verify after merge)** The activity row is written when the effect ends, with the real outcome.

Ship, push, PR create and merge are network calls. `worktree.rs` has no timeout of its own (`push`, `ship`, `create_pr` call `Command::output()`), so a hung remote holds one blocking thread and one daemon connection. This is the cost of never abandoning an effect: the alternative is an effect that may or may not have happened. Inside a ctl call, `git()` sets `GIT_TERMINAL_PROMPT=0`, `SSH_ASKPASS_REQUIRE=never` and `GCM_INTERACTIVE=never`, and on unix detaches the child from the controlling terminal (`setsid` in `pre_exec`, under `cfg(unix)` with a no-op for other targets), so ssh cannot open `/dev/tty` for a passphrase or host-key prompt. It adds `GIT_SSH_COMMAND="ssh -o BatchMode=yes"` only when neither the user nor the repository configured an SSH command: the guard decides per working directory, inside the blocking closure, from `GIT_SSH_COMMAND` and `GIT_SSH` in the process environment (read through an `EnvView` value, so tests inject it) and `git -C <cwd> config --get core.sshCommand` (which sees the repository's local config as well as global and system). When any of them is set it adds no SSH override, and the `setsid` detach alone makes a prompt fail. The `gh` calls set `GH_PROMPT_DISABLED=1`. The common hangs (an HTTPS credential prompt, an SSH passphrase or host-key prompt) fail fast instead. A configured credential helper or ssh-agent still works. The scope is a thread-local `NoPrompt` guard that `run_read` and `run_effect` hold for the duration of the closure, so the Tauri UI path keeps its behavior (a user who started Nergal from a terminal can still answer a prompt there).

- Alternative: kill the child process at a timeout for effects. Rejected: `Command::output()` hides the child; killing a `git push` mid-way leaves a lock or a half-pushed branch. Network reads are killed (above): they have no side effect.
- Alternative: set the no-prompt variables globally in `git()`. Rejected after review: it changes the UI path and the rollback story for a benefit the UI does not need.
- Alternative: run effects detached and return an operation id to poll. Rejected: it changes the one-call contract of the CLI and the confirm-then-run semantics of the foundation, for a case (hung remote) the user can see in the log.
- Alternative: a timeout for effects too, returning `command_timeout` while the thread continues. Rejected: it gives the agent a failure for something that may succeed, and it retries.

### D3. A session-scoped command defaults to the caller's own session

`resolve_session(ctx, caller, args)` returns `(session_id, cwd)`. It takes `args.session_id`, else `caller.session` **(FRI-687, re-verify after merge: `CallerInfo.session` is the resolved session id, and an `unverified:` caller also carries one)**, else `session_required`. It then loads the session with `db.find_session` and returns `unknown_session` when it is missing. The cwd is the one `resolve_session_cwd` computes. An agent inside session S1 that runs `nergal ctl git.commit message=x` therefore commits in its own worktree.

An `unverified:` caller (an agent that set `NERGAL_SESSION_ID` to a lie, found by `ancestor_session`) has the session id of the real ancestor, not the claimed one, so the default cannot be spoofed to another session. Acting on another session still needs an explicit `session_id`, which is allowed: the foundation decided that the uid wall is the boundary, and orchestration across sessions is the point of FRI-679.

`session.cleanup-merged` is the exception: `session_id` is required in its schema, and a call that names the caller's own session is refused with `self_target`, because defaulting would let a bare `nergal ctl session.cleanup-merged` delete the live worktree the agent runs in.

**Resolution happens before the dialog.** A call that cannot succeed must not ask (the rule of `check_create`, FRI-687). The commands of this change therefore use `Precheck` variants (FRI-688 adds the `PrecheckOutcome { force_destructive, details }` shape, `ctl/mod.rs` `run_call`; reuse it, **re-verify after merge**) that run before the confirm: `ResolveSession` (resolve the session, validate selector pairs and ref names, return `details`: session name, branch, worktree), `ResolvePath` (`ResolveSession` plus `resolve_confined`, `details` adds the confined relative path and, for writes, the byte count), `PlanReview` (peek the registration, refuse `no_pending_review`; `details`: session, plan file name, first heading and a fingerprint of the first 8 hex digits of the sha256 of the plan content; see "pin" below), `Cleanup` (session, branch, commits not in the target, dirty flag), `GhAvailable` (for `pr.*` except `pr.status`, and `ship.run`: refuse `gh_unavailable` when the `gh` program does not resolve; it checks the program only, never `gh auth status`) and `FrontendReady`. **Prechecks never block the connection task.** Every precheck that touches the disk or a subprocess runs through `run_read` (Local pool; the `Cleanup` git calls too, with `NoPrompt`), so a hung call times out as `command_timeout` and holds a permit, not a tokio worker. `validate_ref` is pure Rust (the `git check-ref-format --branch` rules: no empty value, no leading `-`, no control character, no space, none of `~ ^ : ? * [ \`, no `..`, no `@{`, no `//`, no component starting with `.` or ending with `.lock`, no trailing `/` or `.`), so no subprocess runs for it. `pr.status` keeps the real `gh auth status` check, run on the Network pool with a 10 s `GhBin` deadline and cached for 30 s.

**Pin.** `PrecheckOutcome` gains an opaque `pin: Option<serde_json::Value>` (this change adds it if FRI-688's final shape lacks it, same name on rebase) that `run_call` hands to `dispatch` next to the args. `ResolveSession` pins `{session_id, cwd, branch}`; `PlanReview` pins `{decision_path, plan_path, sha256}`. The executor compares what it resolves after Allow with the pin and fails with `target_changed` (for plans, `plan_changed`) on any difference; it then uses the pinned values, so `plan.approve` claims exactly the pinned FIFO (`claim_pending_plan_fifo(session, &pinned_path)`). A second review registered while the first dialog was open (decision paths are unique per review, `platform/mod.rs:334`) can therefore never be approved by an Allow given for the first. `details` appear in the dialog before the JSON arguments and free text is cut, following the FRI-687 review fixes (escalation fields first, truncated free text, Allow disabled about 700 ms, Deny cooldown for destructive calls, global auto-approve cap), so this change adds no dialog mechanism. **MCP budget (aligned with the final FRI-688, R1 and D10).** Codex gets `tool_timeout_sec` 120 in its server entry and Claude Code keeps its own tool timeout, which Nergal does not lower. Over MCP the confirmation wait is `min(90 s, budget - allowance - 5 s)`, and each command has an execution allowance. This change adds its commands to that allowance list: 20 s for local effects (commit, stage, stash, rename, plan decisions, file and OpenSpec writes, annotations, tasks), 30 s for `branch.open-session`, `git.merge`, `git.complete-merge` and `session.cleanup-merged`, 45 s for `git.push`, `git.pull-target`, `pr.create`, `pr.merge` and `pr.auto-merge`, and 60 s for `ship.run`; reads use the 60 s read limit (the Network pool deadline is 55 s). When the budget ends before the effect does, the call returns `still_running` and the effect finishes and writes its activity row; `confirmation_expired` is returned when Allow arrives too late to leave the allowance, and then nothing runs. The agent is told to read `git.info` or `pr.status` before retrying a `still_running` push or ship. There is no `call_expired` guard in FRI-688's final design, and this change does not reference one.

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
| `pr.create` | always | publishes agent-written title and body to an external service (notifications, CI, indexing); closing the PR does not undo that. Same class as `git.push`. **Decision made here** (the first plan called it reversible). |
| `plan.reject`, `git.stage`, `git.unstage`, `git.commit`, `git.rename-branch`, `git.stash.create`, `.apply`, `.pop`, `.branch`, `git.pull-target`, `branch.open-session`, `file.open-in-editor`, `annotation.add`, `annotation.delete`, reads | never | reversible with one command, or no loss. `plan.reject` only sends feedback. |

`git.stash.pop` drops the entry only after a clean apply, so it is `never`. `git.pull-target` can leave a pending merge but loses nothing; `git.complete-merge` is the commit and is destructive.

- Alternative: every mutating command destructive. Rejected: the foundation rejected it for settings, and a dialog per `git.stage` would make agents unusable with free mode off and train blind clicking.
- Alternative: `Depends` rules, for example `git.commit` destructive on a protected branch. Rejected: Nergal has no notion of protected branches.

### D5. Confinement: a second layer over `fs_guard`, only for ctl

`ctl/confine.rs` exposes `resolve_confined(root, rel, mode) -> Result<PathBuf, CtlError>` with `mode` of `Read` or `Write`. It calls `fs_guard::resolve_within_base(root, rel)` unchanged, then checks the canonical result against `protected_roots()` and, for `Write`, against the `.git` component rule. A violation is `path_denied`.

`protected_roots()` is computed once per call from `dirs`: the parent of `config::config_path()`, the Nergal data directory, `platform::ipc_dir()`, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh`, `~/.gnupg`, and the file `~/.nergal-active`. Each root is canonicalized when it exists, and kept lexically when it does not. A target is denied when its canonical path `starts_with` a root, which compares whole components, so `~/.config-backup` is not matched by `~/.config`. The rules apply to the canonical path, so a symlink inside the root that points to a protected root is caught.

`protected_roots()` is a thin wrapper over the pure `protected_roots_from(&ConfinementDirs { home, config_dir, data_dir, ipc_dir })`, and `resolve_confined` over `resolve_confined_with(&roots, ..)`, so tests pass temp directories and never touch process environment (`std::env::set_var` is unsafe in edition 2024 and races under parallel `cargo test`). `protected_roots` keeps its public name: FRI-690 calls it.

The `.git` rule is for writes only, and it evaluates the canonical target with the canonical root stripped, never the lexical path: in a session without a worktree, a symlink `hooks -> .git/hooks` makes `hooks/pre-commit` canonicalize to `.git/hooks/pre-commit` and is denied (a workspace that itself lives under a directory called `.git` is not denied, and a nested `sub/.git/x` is). `.git/hooks/*`, `.git/config` and the worktree `.git` file are code-execution and repository-corruption paths. Reading `.git/HEAD` or `.gitignore` stays allowed (the agent can read them with `cat`). The rule does not stop a repository that points `core.hooksPath` at an in-tree directory (`.husky/`, `.githooks/`): those hooks are tracked files that appear in the diff the user reviews, and are outside the claim.

**Home-rooted workspaces.** When the root is `$HOME` or an ancestor of it (`/home`, `/`), a write whose canonical target lies under `$HOME` and whose first component below `$HOME` is a dot-entry (`.bashrc`, `.zshrc`, `.profile`, `.local/bin/*`, `.agents/skills/*`, `.cargo/bin`) is denied, because each is code execution or a persistent prompt injection (Codex user skills live under `.agents/skills`). Reads of those paths stay allowed except the explicit protected roots. A root that is a dot-directory below `$HOME` (`~/.dotfiles/repo`) is unaffected, since the first component below `$HOME` is the root's own.

The OpenSpec directory is a second base. A workspace override (`set_workspace_openspec_dir`, FRI-688) may point outside the repository by design. `openspec.*` resolves its base through `resolve_openspec_dir` and then runs the same protected-root check on the base itself, so an override that names the Nergal config directory yields `path_denied` for every artifact. This is the composition risk: `workspace.set-openspec-dir` and `set-plans-dir` move where `openspec.write` and `plan.load` act. The committed FRI-688 plan makes them destructive when the value is non-blank (its design, decision on the setters), which closes the risk; this change does not edit the FRI-688 change.

The Tauri commands keep calling `fs_guard` directly, so the webview editor is unchanged. Every path argument that reaches a subprocess or a read goes through `resolve_confined`, not only the file commands: `git.diff` (`worktree::file_diff` falls back to `git diff --no-index /dev/null <path>` and an absolute path outside the worktree prints any readable file, `worktree.rs:790-833`) takes the confined path relative to the worktree, and `search.global` validates `vault_subdir`: it must be relative, free of `..`, and its joined and canonicalized result must stay inside the vault root (`Path::join` with an absolute argument replaces the base, `commands/files.rs:440-470`). The existing UI command keeps its behavior for the values the picker sends, and gains the same rejection of absolute and rooted values. The OpenSpec scope of `search.global` also uses a workspace override directory (`files.rs:413-424`), so `build_search_context` takes an optional protected-roots list: the ctl executor passes it and an override that lands in a protected root is dropped from the scope, the UI passes none. `build_search_context` also takes the transcripts directory as a parameter (the wrapper passes `Config::load().transcripts_directory`, `files.rs:474`), so tests never read the developer's config.

The activity log keeps 80 characters of `args_summary`. For `file.write`, `openspec.write`, `plan.save` and `conflict.resolve`, `redact::args_summary` replaces `content` by `***(N bytes)`, so writing a `.env` does not put a secret prefix into the database, the toast or the panel.

- Alternative: add the protected roots and the `.git` rule inside `fs_guard`. Rejected: it would change `write_file_content` for the user's own editor (a person may edit `.git/info/exclude` or a dotfile under `~/.config` in a home-rooted workspace), and the spec for `session-fs-access` says those commands keep their behavior.
- Alternative: an allowlist of writable extensions. Rejected: it blocks legitimate source files and does not stop `.git/hooks` (no extension).
- Alternative: deny reads of `.env*`. Rejected: the agent already has a shell in the same tree, so it adds friction and no safety; the secret rule (never print secrets into the session) is a rule for the model, not a path rule.

### D6. Plan decision: read the registration, reuse the FIFO core

`submit_plan_decision` takes `decision_path` from the webview, which got it from the `plan:ready` event. A ctl caller does not have it, and must not be allowed to name a path. The core therefore takes the session id only: a new `ClaudeCodeAdapter::peek_pending_plan_fifo(&self, session_id) -> Option<PathBuf>` reads the registration without consuming it, and the core then calls the existing `claim_pending_plan_fifo(session_id, &path)`. The claim is the atomic step that already stops two submits for one review. Both `plan.approve` and `plan.reject` go through `submit_plan_decision_core(deps, session_id, decision_path, approved, feedback)`, extracted from the Tauri command. The command passes the path it was given. The executor passes the peeked one.

After the write, the executor emits `plan:decided {session_id, approved}`. A listener in `stores/hooks.ts` sets `planReviewStatusMapAtom[session]` to `idle` (approve) or `submitted` (reject), the same two transitions `PlanPanel.tsx` makes after `invoke("submit_plan_decision")`. Without it the panel would keep showing `pending_review` with live buttons until `PostToolUse` emits `plan:review-closed`, and then read "Answered in the terminal", which is false.

**The plan key (verified bug).** The review registers its FIFO under the Nergal session id (`hooks/server.rs:1878`) but stores the plan with `state.get_or_create(session_id)` where `session_id` is the hook's Claude Code id (`:1904`; the earlier arm at `:1731` does the same). Nergal does not pass `--session-id` to `claude`, so the two differ (`Session.agent_internal_session_id` holds the mapping, `hooks/server.rs:1386`), while the panel sends the Nergal id from the `plan:ready` payload (`:1920`). With a Nergal id, `plan.get`, `plan.save` and `plan.diff` would read an empty `PlanManager` and the dirty-save step of the decision would be a no-op. This change fixes the key at the source: both `set_plan` sites and the `runtime_dir` lookup use `nergal_session_id.unwrap_or(session_id)`, so the plan manager and the FIFO registration share the Nergal key. The Red test registers a review through the real hook handler with two different ids and then reads, saves and decides with the Nergal id; a fixture with one id would hide the bug. The panel does not call `get_plan`, `save_plan` or `diff_plan` today (no frontend caller), so the re-key changes nothing for it.

**Two plan slots.** The re-key puts the hook's review plan and `PlanListView`'s `load_plan` (called with the Nergal id, `PlanListView.tsx:67`) into one `PlanManager`, and `PlanManager::load_plan` replaces `current_plan` (`agents/claude_code/plan.rs:109-118`). Browsing an old plan, or an agent calling `plan.load`, would then replace the plan under review: `plan.get` would show the browsed file while `pending_review` is true, the dialog would name the wrong file, and `plan.save` and the dirty-save before a decision would write to another plan file. `PlanManager` therefore gets a second field, `review_plan: Option<PlanFile>`, written only by the hook (`set_review_plan`, called from both hook sites) and cleared when the registration is released or claimed. `load_plan` keeps writing `current_plan` (the browse slot) and nothing else. `plan.get`, `plan.save`, `plan.diff`, the `PlanReview` precheck and the dirty-save of `submit_plan_decision_core` use `review_plan` when a registration is pending and `current_plan` otherwise. `plan.load` changes browse state, so it is a `run_effect` command that is not read-only (still not destructive, and it emits no domain event); the registry test asserts `read_only: false`. The Red test: the hook registers a review, `load_plan` of another file runs, then `plan.get`, the precheck details and `plan.save` still address the review plan.

**No resolved plan.** The hook can register the FIFO when it resolved no plan (the "no active plan resolved" warning). `plan.approve` then has nothing to show, so it is refused with `plan_unknown` before the dialog; `plan.reject` proceeds (feedback only) and its details say "plan content unknown".

**Unsent annotations (accepted risk).** The plan panel has no plan editor (`setPlanContentAtom`, `stores/plan.ts:67`, has no caller, and every writer of `planStateMapAtom` sets `content == original`), so there is no unsaved plan draft to guard and this change adds no `plan.draft-state` command. The user's real in-progress work is annotations not yet sent (`annotationMapAtom[session]`). A ctl approve or reject does not read them and does not clear them; they stay in the panel for the next review. Recorded here and in the spec rather than guarded.

**Reject feedback is labeled.** The reject payload frames the text as the reviewer's verdict (`plans.rs:131-137`, "YOUR PLAN WAS NOT APPROVED... You MUST revise"). When the caller is an agent, `plan.reject` prefixes the feedback with `Feedback from <caller label> (an agent, via nergal ctl, not the user):` using the bounded caller label. This is the decision for round 2 finding 5: label, not a dialog, so an orchestrating reviewer agent keeps working without a click while the receiving session can tell who wrote the text. The panel path is unchanged. A test covers the label for an in-session caller and for an external one.

`plan.reject` needs a non-empty `feedback`. The panel builds the feedback from the frontend annotation store (`serializeAnnotations`). That serializer lives in TypeScript and the annotations in the store are not always in the database, so ctl takes the text directly. Annotations the user drew stay in the panel.

- Alternative: `plan.approve` runs in the frontend and clicks the panel's handler. Rejected: it needs the plan panel mounted for that session, and the whole point of the FIFO is that it works headless.
- Alternative: take `decision_path` as a ctl argument. Rejected: the caller would name a file the daemon then writes to. The FIFO check (`O_NOFOLLOW`, `fstat` is-FIFO, claim by registered path) makes it safe, but there is no reason to offer the argument.
- Alternative: consume the registration at `plan.get`. Rejected: reading must not change state.

### D7. UI sync: one refresh event, and a precheck for the commands that need the window

Commands that change data the UI mirrors emit `ctl:domain-changed {domain, session_id?, workspace_id?}` after success, through `host.emit` **(FRI-687, re-verify after merge: `CtlHost::emit(event, payload)` is in the trait today)**. `src/lib/ctl/domainRefresh.ts` maps the domain to the refresh the panel already has: `git` runs `refreshGitInfoAtom(sessionId)` and the git panel refresh, `tasks` reloads the task store with `get_tasks`, `annotations` fetches the rows with `get_annotations` / `get_spec_annotations` and writes `annotationMapAtom` / `specAnnotationMapAtom` directly (`AnnotatableMarkdownView.tsx:566-601` loads once per key through `loadedRef`, and Revise serializes the in-memory store, not the database; the handler merges the fetched rows into the in-memory list by id, because `addAnnotation` saves without awaiting (`stores/annotations.ts:65`) and a plain replace would drop an annotation the user just typed; only a `cleared: true` event replaces the entry with `[]`, so the next Revise does not re-send feedback the agent just cleared), `plans` reloads the current plan, `branches` triggers the Branches chip reload. A failed command emits nothing.

Two commands change the session list and cannot be left stale. `branch.open-session` creates a session and must place it in a pane. It reuses `session.activate-new` and `activate_with_retry` of FRI-687, and the `Precheck` of the spawn guard (`Precheck::CreateWorktree`, **(FRI-687, re-verify after merge)**), extended with a `FrontendReady` variant for commands that only need the window. `session.cleanup-merged` deletes the session and its worktree. After the backend work it calls a new internal frontend command `session.removed` (not public, like `session.activate-new`), whose handler runs `transitionAfterCleanup`, the function the Git panel runs after the same Tauri command. Both commands check webview readiness before the dialog, so a call that cannot finish its UI half never starts the effect.

- Alternative: make them frontend executors that invoke the Tauri command from the webview. Rejected: the cleanup would not run while the webview reloads, and the confirm and activity log would split across two paths.
- Alternative: poll or watch the repository for changes. Rejected: no watcher exists for git state, and the refresh paths in the panels are already event driven.
- Alternative: leave the UI stale and rely on the next focus refresh. Rejected for cleanup and open: the session list would show a deleted session that cannot start.

### D8. `branch.open-session` is a spawn, so it uses the spawn guard and a unique id

`open_branch_session_core` builds the session id as `{ws6}-{ts}` (`commands/branches.rs:279`), the format FRI-687 found to collide in one second. It gets the same fix: the id and slug take the process-wide stamp `{ws6}-{ts}-{n}` of `BuildStamp` **(FRI-687, re-verify after merge)**. `branch.open-session` goes through the spawn guard (`worktree_limit`, `rate_limited`, free disk) because it creates a worktree, and uses `SpawnGuard::check` before any dialog and `try_acquire` before the build, as `session.create-worktree` does. **(FRI-687, re-verify after merge)** The per-repository lock of `local-branches` stays in the core.

- Alternative: no guard, since the user's UI has none. Rejected: an agent can loop; the guard exists for that.

### D9. Subprocess hygiene and result size

The no-prompt environment is scoped to ctl calls (D2); the UI path is untouched.

**Refs and names are validated.** `target`, `target_branch`, `branch_name` and `branch` reach git positionally (`git merge --no-ff --no-commit <target>`, `git worktree add --detach <tmp> <target>`, `git stash branch <name>`). Before this change a picker supplied them; an agent can send `-s<strategy>` or `--allow-unrelated-histories`, with no dialog for `git.pull-target` and `git.stash.branch`. `ctl/commands/refs.rs` `validate_ref(&str)` rejects an empty value, a leading `-`, a control character, and anything `git check-ref-format --branch` refuses, in the `ResolveSession` precheck, so `invalid_args` comes before any dialog. Commit hashes keep `resolve_commit`, already hardened (`worktree_local_branches_tests.rs:462`).

Results are cut at 1 MiB per text field with `truncated: true`. The transport frame cap is 16 MiB (`mcp/transport.rs`), but an agent that gets a 10 MiB diff in its context pays for it. `file.read` pages with `offset` and `limit` and never loads the file: it opens, checks the size, seeks to `offset` and reads at most `limit` bytes, so a multi-GB file inside the root costs 1 MiB. `file.write` refuses above 2 MiB. `session.transcript` cuts each entry at 8000 characters and returns the tail.

### D10. What stays out, and why

- `enqueue_conflict_context` stages a long prompt as pending annotations through `HookState::set_pending_annotations` and returns a seed line that the button types into the terminal. The pending-annotations file is global, so one agent could place text into the next prompt of any session. It is `not_agent_facing`. An agent that wants to hand a conflict to another session uses `conflict.prompt` (which builds the same text) and `send_to_session` or FRI-688's `session.send`, which carry sender labels.
- `set_pending_annotations` (the spec panel's "send annotations") is `not_agent_facing` for the same reason.
- `watch_openspec_for_session` retargets a file watcher for the UI. `not_agent_facing`.
- `approve_plan` and `reject_plan` (the legacy Tauri commands) have no frontend caller and do not write a decision; `not_agent_facing`.
- `init_git_repo`, `set_workspace_openspec_dir`, `set_workspace_plans_dir`: FRI-688 covers them (committed plan, design D13). This change keeps the getters: `get_workspace_openspec_dir` and `get_workspace_plans_dir` stay `Covered("openspec.dirs")`, and `search` stays here (FRI-690 agrees, its design lists `search` under FRI-689). Rows are never reordered or deleted, only edited to their most specific `Covered` value.
- The view-opening shortcut actions (`open-plan`, `open-files`, `open-diff`, `open-spec`, `open-git`, `toggle-file-picker`, `toggle-annotations`, `toggle-annotation-mode`) become `Pending("FRI-688")`: `ui.action` covers them. Shortcut actions that run an operation this change covers (`ship-session`, `push-session`, `complete-merge`, `clear-completed-tasks`, `rename-branch`, `save-file`, `open-ide`, `revise-or-resolve`) become `Covered`.

### D11. The `search` row moves from FRI-690 to this change

The foundation ledger put the global `search` command under FRI-690. The split lists "búsqueda global" in sub-issue 3. `search.global` is a read over workspace files, OpenSpec, transcripts and the vault. The Vault scope reads Obsidian notes, which is FRI-690's domain; the scope is part of one engine call, so the command passes it through and the vault root is resolved as today. The ledger entry becomes `Covered("search.global")`.

### D12. Result semantics that differ from the Tauri return value

- `git.merge`: `merge_session` returns `Ok(MergeResult { success: false, conflict: false, message })` for non-conflict errors too (worktree add or commit failed, `workspaces_sessions.rs:878`). The executor maps `success && !conflict` to `ok`, `conflict` to `ok` with `conflict: true` and the conflicted paths, and `!success && !conflict` to `failed` with the message, so the log and the agent do not read a failed merge as `ok`.
- `session.transcript`: `get_transcript` (`commands/tasks_costs.rs:81`) opens `~/.claude/projects/*/<id>.jsonl`, which is the Claude Code session id, and keeps entries typed `assistant` or `human`, while Claude Code writes `user`. The command takes the Nergal session id, resolves it through `Session.agent_internal_session_id`, answers `not_applicable` for a non-Claude-Code session (Codex rollouts are a different format and stay out) and `no_transcript` when the mapping is empty, and its core accepts both `user` and `human`. The Tauri command keeps its signature and its raw-id behavior.
- `session.cleanup-merged`: `cleanup_merged_session` deletes the worktree, branch and row whatever the merge state (`workspaces_sessions.rs:962`). The command requires an explicit `session_id` (D3), refuses its own session, and its `Cleanup` precheck puts "N commits not in <target>" and "uncommitted changes: yes/no" in the dialog `details`, so the user sees what is lost. The name keeps the Git panel's meaning; the dialog, not the name, carries the warning.

## Risks / Trade-offs

- [A hung `git push` or `gh` call holds a blocking thread and a daemon connection with no timeout] → effects cannot be abandoned by design; prompts are disabled so the usual hang fails fast; the activity row appears at the end; the CLI `client_timeout` hint says the operation may have completed.
- [A read-only `gh` hang exhausts the read pool] → separate Network (4) and Local (8) pools, and `gh` reads are killed at 55 s, so a hung `gh` can neither starve local reads nor hold a permit for long.
- [A destructive dialog or a long effect outlives the MCP budget of Codex or Claude Code] → FRI-688 R1 and D10 bound the confirmation wait by the command's execution allowance and return `still_running` or `confirmation_expired`; this change only registers allowances for its commands.
- [The dialog shows plan A and Allow approves plan B] → the precheck pins the decision path and the content fingerprint and the executor claims exactly the pinned FIFO.
- [Prechecks run subprocess or disk work on the connection task] → they run through `run_read`; `validate_ref` is pure Rust; `GhAvailable` only resolves the program.
- [Unsent annotations are bypassed by a ctl decision] → accepted and documented: they stay in the panel.
- [Plan state keyed two ways] → fixed at the source (D6) and pinned by a test through the real hook handler.
- [`plan.approve` still lets a free-mode agent approve plans of other sessions] → free mode is the user's explicit "no confirmations" choice; the log and toast still show who approved what.
- [`file.write` plus FRI-688's `workspace.set-openspec-dir` moves writes outside the repo] → `openspec.*` checks the resolved base against protected roots; FRI-688 must mark the setter destructive. Recorded as an open risk.
- [A symlink race between canonicalization and the write] → the same TOCTOU window `fs_guard` has today, now also in ctl; the paths are same-uid and the guard re-resolves on every call. Accepted, as in the existing spec.
- [The extracted cores drift from the Tauri wrapper] → there is one core and the wrapper holds no logic; the existing tests run unchanged against the wrapper, and each executor test runs against real temp state through `execute`.
- [SSH remotes with a passphrase and no agent now fail instead of prompting, inside ctl calls] → deliberate: an agent cannot answer a prompt on a terminal; a user-configured `GIT_SSH_COMMAND` or `core.sshCommand` is respected.
- [Result truncation hides data] → `truncated: true` and `next_offset` are explicit; `file.read` pages.
- [FRI-687 changes `execute`, `CtlHost` or the registry types before it merges] → every dependency is marked in implementation.md; Phase 0 of tasks re-verifies them before code starts.
- [Cores hold the database lock across file or subprocess work (`commands/files.rs:203,263,326` do today), which the `db-lock-discipline` spec forbids for new code] → the file cores take a resolved root, so the lock is dropped before any IO; the wrappers use the same cores, which fixes the webview path without changing its result.
- [The command count (74 public commands) makes `help --json` long] → help takes a command name; FRI-688's MCP `ctl_help` takes a prefix. Names share domain prefixes, so a prefix filter in `help` (`help git`) is a cheap follow-up and is not built here.

## Migration Plan

- No schema change, no config key, no migration.
- Behavior of existing Tauri commands is unchanged, except these deliberate UI-path effects: the plan manager is keyed by the Nergal session id and gains a separate review slot (the panel does not call `get_plan` or `save_plan`, so only `load_plan` shares the manager, in its own slot), `save_conflict_resolution` stages the guard-resolved path, the file commands no longer hold the DB lock across IO, `open_branch_session_core` ids carry the `-{n}` stamp, `search` rejects an absolute `vault_subdir`, and `git.diff` is unchanged for the UI.
- Rollback: turning agent control off makes the new commands unreachable. It does not revert the UI-path changes listed above; those revert only with the code.
- Ship order: land after FRI-687 merges. FRI-688 can land before or after; the shared edit is `ctl/coverage.rs` (merge conflicts there are mechanical) and `ctl/registry.rs` (both append entries).

## Open Questions

- Confirm that `plan.approve` is destructive (decision made here, not by the user). Reversible: one row of the registry.
- Confirm that `pr.create` is destructive (decision made here after review; it publishes agent-written text). Reversible: one row of the registry.
- Confirm that `plan.reject` is labeled (and not a dialog) when an agent rejects another session's plan.
