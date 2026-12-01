## Context

`start_claude_session` (`src-tauri/src/pty.rs:1540`) reserves the session PTY, calls `spawn_pty` to start the user's shell, waits for the shell, resolves the agent and builds the adapter's `SpawnSpec` (`pty.rs:1713-1721`), then types `cd <cwd> && <binary> <args>` into the shell (`prepare_launch`, `pty.rs:981`). `spawn_pty` gives the shell only `TERM`, `COLORTERM`, the kitty image switch and `NERGAL_SESSION_ID` (`apply_pty_env`, `pty.rs:1202`). Nothing reads `SpawnSpec.env`, so adapter env never reaches the agent.

Claude Code 2.1.333 reads `CLAUDE_CODE_DISABLE_AGENT_VIEW` (and the managed setting `disableAgentView`); its own description: "Disable agent view (`claude agents`, `--bg`, /background, the on-demand daemon)". The per-user preference `leftArrowOpensAgents` in `~/.claude.json` only covers the left arrow.

## Goals / Non-Goals

**Goals:**
- A Nergal Claude Code session cannot leave its tab, unless the user turns the setting off.
- Adapter env reaches the agent, as the `agent-adapter` spec already requires.

**Non-Goals:**
- Handling a session already moved to the background (the switch prevents it).
- Editing the user's Claude Code config files.

## Decisions

### D1. Env var at spawn, not a Claude Code config edit

- Chosen: `CLAUDE_CODE_DISABLE_AGENT_VIEW=1` in the Claude Code launch env. It covers every exit path (left arrow, `/background`, `--bg`, daemon), only affects Nergal sessions and touches no user file.
- Alternative: write `leftArrowOpensAgents: false` to `~/.claude.json`. It only covers the left arrow and changes Claude Code outside Nergal too.
- Alternative: managed setting `disableAgentView`. Needs a system-level managed-settings file.

### D2. Apply adapter env to the session shell at creation, through a side-effect-free method

- Chosen: a trait method `launch_env(&self, session_id) -> HashMap<String, String>` with no side effects. Every adapter's `spawn()` builds `SpawnSpec.env` from it, so there is one source. `start_claude_session` resolves the agent id before `spawn_pty` (it reads the cache and the DB and re-fills the agent cache on a miss, an idempotent write that already happens today) and passes `adapter.launch_env(session_id)` as a required argument; `spawn_pty` sets it on the agent shell's `CommandBuilder` only when `agent_session` is true. The agent inherits it, nothing shows in the terminal, every shell kind works, and `adapter.spawn()` with its side effects stays after the shell (Codex `record_launch` / `spawned_at`, the Claude Code context file, OpenCode ports).
- Alternative: move the whole `adapter.spawn()` above `spawn_pty`. Rejected in iprev round 1: it moves side effects before the shell exists (Codex `spawned_at` shifts by the shell's startup time, which `rollout_resolver.rs:167-177` uses to pick the fresh rollout), and `LaunchRollback` does not remove the context file on a failed shell spawn.
- Alternative: prefix the typed launch line with assignments per shell kind. Per-shell quoting, and the variables show in every launch line.

### D3. Pure env helper for the Claude Code adapter

- Chosen: `cc_launch_env(session_id, keep_in_terminal) -> HashMap<String, String>`, called from the Claude Code `launch_env` with `Config::load().claude_keep_sessions_in_terminal`. Tests cover the helper without reading the developer's config.
- Alternative: a new `SpawnContext` field. It puts a Claude-only flag on the shared context and touches every adapter.

### D4. Default on

- The user chose "Setting, active by default" (2026-12-01): a background move silently breaks the tab, while the cost of the default is losing a Claude Code feature that Nergal's own tabs replace.

## Risks / Trade-offs

- [Agent id resolution moves before the shell] → it only reads the agents cache and the session row; reservation, rollback, the ready wait and `adapter.spawn()` keep their order. `pty_launch_prompt_tests.rs` and the Codex launch tests stay green.
- [A missing wire, like the todo-tools bug] → `spawn_pty` takes the env as a required `&HashMap` (no `Option`, no default), so the call site cannot silently pass nothing; a test checks that `spawn().env` equals `launch_env()` for every adapter.
- [A `claude` typed by hand in an old tab] → it inherits what the shell got at creation; the setting hint says it applies to sessions Nergal starts or resumes.
- [A user exported `CLAUDE_CODE_DISABLE_AGENT_VIEW` themselves] → with the setting off, Nergal does not remove it; the user's own environment wins.
- [Two config reads per launch: once for the shell, once in `spawn()`] → `SpawnSpec.env` has no runtime reader and the shell env is authoritative, so a toggle between the two reads changes nothing observable. Both reads use the side-effect-free loader.
- [The "spawn and launch_env agree" tests return early without the agent binary] → the equality is structural (`spawn()` builds its env by calling `launch_env`), and the Claude Code contract is covered by the pure `cc_launch_env` tests, which need no binary or config.
- [Claude Code renames the variable] → the release sweep (/cc-triage) watches it; the failure mode is today's behavior.

## Revision 1: iprev round 1

- `adapter.spawn()` no longer moves; a side-effect-free `launch_env()` feeds both the shell and `SpawnSpec.env` (D2).
- The PTY scenarios moved to the `agent-adapter` spec, where they apply to every adapter.
- The proposal claims only the fixed scenario of the agent-adapter requirement; `pty.rs` still sets `NERGAL_SESSION_ID` and the kitty image switch itself.

## Revision 2: iprev round 2 (approved, lows folded in)

- The agent-adapter requirement names the two variables the PTY layer still sets itself (`NERGAL_SESSION_ID` and `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`) as allowed exceptions, and its scenario names the real entry point `start_claude_session`.
- "spawn and launch_env agree" covers adapters whose env does not depend on a setting; the Claude Code contract is tested through the pure `cc_launch_env`, because `ClaudeCodeAdapter::spawn` fails without `claude` on PATH and the config is read again at spawn time.

## Revision 3: walk finding, a session held in the background

The walk found that a session moved to Claude Code's agents view (switch off) keeps running in Claude Code's background daemon after Nergal closes its tab. A later `claude --resume <id>` then refuses with "That session is running in the background". The fix runs before the resume, outside the agent shell: `claude agents --json` (about 150 ms) tells whether the conversation is a `background` entry and whether it is `busy`. The user chose (2026-12-01): an idle entry is stopped with `claude stop <id>` (the conversation is kept) and resumed in the tab without a prompt; a busy entry is never stopped, and the launch fails with an error that names the manual command. Alternatives rejected: `claude attach <id>` in the tab keeps the session under the daemon and is itself disabled by `CLAUDE_CODE_DISABLE_AGENT_VIEW`; always stopping would cut a running turn; a confirm dialog adds UI for a rare case. A listing that fails (for example when the user's own shell disables the agents view) falls back to the old resume, because then no daemon holds the session.

## Revision 4: walk finding, the background copy has a new conversation id

The walk found that "Nergal stops the idle background copy and resumes" still failed with "No conversation found with session ID: B". Claude Code moves a session to the agents view as a copy with a new id: the original transcript `A` gets a tail record `continued-in` → `B`, and `B` starts as a stub with only metadata rows (`ai-title`, `agent-name`) until the copy runs a turn. Nergal adopted `B` through the hooks, the gate stopped the idle copy `B`, and `claude --resume B` failed because `B` holds no conversation. Claude Code itself treats `A` as superseded only when its last `continued-in` comes after its last user or assistant row, and it refuses `--resume A` while `B` is listed as a background agent.

Decision: the resume target is the newest link of the continuation chain whose transcript holds conversation (a top-level `user` or `assistant` row). Forward, a stub continuation is not followed. Backward, a stored id whose transcript is a stub resumes its predecessor (the transcript in the same project directory whose last `continued-in` names it; a background copy keeps the session's cwd, so the search never leaves that directory), up to the existing hop cap; with no predecessor the stored id stays. The background gate then runs for every id of the forward chain from the target, stubs included (`continuation_ids`), so an idle stub copy `B` is stopped and `A` resumes; a busy one still refuses.

- Alternative: resume `B` and let Claude Code fail. Rejected: the session never opens and the history is unreachable.
- Alternative: read the daemon job state under the Claude Code config directory to find the copy. Rejected: it is Claude Code-internal and undocumented, while the transcripts already carry the link.

