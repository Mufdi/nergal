## Context

Codex 0.172 attaches every interactive TUI to one shared `codex app-server --managed-daemon` (feature `DaemonAutoStart`, on by default; codex-rs `tui/src/daemon_startup.rs`). The daemon hosts the hook engine and the MCP servers, and snapshots its own environment for them (codex-rs `hooks/src/registry.rs:84`). The first Codex session started it, so every Codex session reaches Nergal with that session's `NERGAL_SESSION_ID`, in MCP calls and in hooks. Nergal accepts the hint because identity is cooperative (`resolve_session_hint`, `src-tauri/src/agents/state.rs:465-477`), and it classifies the daemon's hook events as nested, which skips the `Stop` drain (`src-tauri/src/hooks/server.rs:1103-1121`). Root-cause evidence: the analysis in the project work folder `codex-messaging` (runtime check of the daemon's process tree and environ).

Codex 0.17x also runs a `hooks.json` hook only after the user trusts it; untrusted hooks are dropped silently (codex-rs `hooks/src/engine/discovery.rs:928-935`). `codex app-server` over stdio exposes `hooks/list` with a per-hook `trustStatus` (codex-rs `app-server-protocol/src/protocol/common.rs:983-987`). Codex fires `SessionStart` with the first turn, not at process start (codex-rs `hook_runtime.rs:133-179`), so a fresh Codex session sends no hook until the user types.

User decisions (2026-11-30): always `--no-daemon`; fail-closed identity; visible hook trust; reword the relayed label; fix the root cause. Two plan-review rounds found new ways in which pasting into a fresh session writes into the wrong place (the shell, Codex's trust screens, a terminal not yet in raw mode). By the convergence rule the user then fixed the invariant: **text is never pasted into a session that has not completed at least one turn.** A fresh session's messages wait in the queue and are delivered when its first turn ends. D5 and D7 implement that invariant.

## Goals / Non-Goals

**Goals:** each Codex session has its own identity, hooks and drain; on Linux, neither the MCP daemon nor the hook server binds a caller to a session it does not run in; a wake is never pasted before a session's first completed turn, nor into a shell or a terminal not in raw mode; the user can see when Codex ignores Nergal's hooks.

**Non-Goals:** delivering to a fresh session before its first turn (dropped by the invariant); writing Codex's config to grant trust; supporting a shared Codex daemon; changing macOS/Windows identity (frozen platforms keep the cooperative hint); the `PermissionRequest` transport/setup mismatch in the Codex adapter (pre-existing, separate).

## Decisions

### D1. Launch Codex with `--no-daemon`, gated on the version

`CodexAdapter::spawn` puts `--no-daemon` first in `args` on every path when the detected Codex version supports it (first release that ships the flag, pinned by task 1.1; an unknown version gets the flag, since current installs have it). Codex accepts the flag before or after `resume` (codex-rs `cli/src/main.rs:2794`, test at `:4014-4023`). With it, the TUI hosts an embedded app-server, so hooks and MCP servers are children of the session's own process (codex-rs `tui/src/lib.rs:1033-1054`). Hooks inherit the full TUI environment; MCP servers get a whitelisted environment (codex-rs `rmcp-client/src/utils.rs:163-175`) without `NERGAL_SESSION_ID`, so the shim's existing `ancestor_env` fallback finds it on the Codex TUI, and on Linux D2 identifies the caller by process anyway.

- Alternative: keep the daemon and identify sessions inside it. Rejected: Codex does not tell an MCP server or a hook which TUI a call belongs to.
- Alternative: `--dangerously-bypass-hook-trust`, which also disables the daemon. Rejected: it runs every hook source untrusted, including project hooks Nergal did not write.
- Cost: one app-server per Codex session instead of one shared; accepted by the user.

### D2. MCP identity from the peer process on Linux (fail-closed)

The MCP daemon already reads the peer's credentials for the uid check (`src-tauri/src/platform/mod.rs:542-545`) and drops the pid. On Linux it keeps the pid and, at accept, records the peer's start time (`/proc/<pid>/stat` field 22) and walks its ancestors through `/proc/<pid>/stat`. The connection binds to the live session whose PTY shell pid is the **nearest** ancestor in the walk.

- Hint rule: when a hint is present it must resolve (`resolve_session_hint`) to that same session; a hint that does not resolve or names another session leaves the caller unidentified. Without a hint, the walk decides.
- Walk on every frame: the ancestry is re-read on each tool call (microseconds), so a shim reparented after its shell died never matches a new session that reuses the old shell pid. The peer's start time is recorded at accept and checked on every frame; a changed start time (pid reused) leaves the caller unidentified for good on that connection. A failed walk simply yields unidentified for that frame.
- Error text: the caller "does not run inside a Nergal session terminal" (for example a shared agent daemon, `exec tmux`, or a helper started outside the PTY). A warning is logged once per connection.
- Single source for the shell pid: `AgentRuntimeState.live_ptys` stores `(pty_id, Option<shell_pid>)`. The shell pid is set with a pty-id compare (only if the session still maps to that pty), and cleared with the live entry by `mark_dead`, `mark_dead_if` and `forget_session`. The hook server reads the same source instead of `PtyManager::agent_shell_pid`.
- macOS and Windows: `LOCAL_PEERCRED` exposes no pid and the platforms are frozen. A `cfg(not(target_os = "linux"))` path keeps today's hint resolution.
- Alternative: keep the hint and only reject hints read from a non-PTY ancestor in the shim. Rejected: the shim is the untrusted side.
- Alternative: hand `PtyManager` to `DaemonContext`. Rejected: it touches every test context and couples the MCP daemon to Tauri state.

```mermaid
flowchart TD
    A[peer connects] --> B{Linux?}
    B -- no --> H[resolve env hint against live sessions]
    B -- yes --> C[peer pid + start time from socket credentials and /proc]
    C --> D[walk ancestors, nearest live session shell wins]
    D --> E{session found?}
    E -- no --> R[retry on next frame; still none: unidentified]
    E -- yes --> F{hint present?}
    F -- no --> S[bind]
    F -- yes --> G{hint resolves to the same session?}
    G -- yes --> S
    G -- no --> U[unidentified]
    S --> P{peer start time unchanged on the next frame?}
    P -- no --> U
    P -- yes --> D
```

### D3. Hook events bound to the sending process on Linux

The hook server accepts a connection, reads the peer pid and, in this order, reads the event line, walks the peer's ancestors exactly as D2, writes the ack line, then processes. When the walk finds a live session, the event's `nergal_session_id` must equal it; otherwise the event is rejected before any processing (no activity, no identity write, no drain, no emit) with a rate-limited warning. This also rejects an event that names an ended session from inside another live session's tree, which could otherwise rewrite the ended session's conversation id. When the walk finds no live session, only a `SessionEnd` naming a session that is no longer live (a dying agent's late event) follows today's path, where `session:end` is emitted (`src-tauri/src/hooks/server.rs:1197`); every other event is rejected, so a process that escapes its tree (`setsid`) cannot forge a `SessionStart` that rewrites an ended session's conversation id. `SessionEnd` writes no session identity. The server writes its verdict on every target and for every line it reads, hook events and control messages (`rescan_agents`) alike: `ack` for an accepted line and `reject` for an event the binding refuses (always `ack` off Linux, where nothing is walked, so no CLI wait stalls on macOS, Windows or a rescan). The binding runs before the verdict, so the sender learns the outcome. `nergal hook plan-review`, the only hook that blocks on a FIFO, exits at once printing nothing on `reject`, so Claude Code falls back to its native prompt instead of hanging up to 30 minutes on a review the GUI never registered (the `exec tmux` case below); every non-blocking sender treats `reject` like `ack`. The accept step also records the peer's start time, and a line is rejected when the pid now has a different start time (a reused pid), as the MCP path does. `nergal hook send` waits for the ack after writing its event, with a 250 ms timeout (the walk takes microseconds; a hung GUI must not add seconds to every tool call), so its process is alive during the walk; on timeout it exits as today. The server needs a split stream to write the ack while the `BufReader` owns the read half (`src-tauri/src/hooks/server.rs:370-372`). The `agent_chain` stays only for the nested-`claude` count of the existing top-level rule. The chain-free `agent_completed` Notification path gets the same peer check, since it also reaches the hook socket through the CLI.

- Alternative (round 0): reject only complete chains that lack the shell. Rejected by the plan review: the chain is self-reported, so leaving it out forges a `Stop` for another session.
- Alternative: walk at accept without an ack. Rejected: a fire-and-forget CLI can exit before the walk, and fail-closed would drop legitimate events.
- Cost: every hook waits for an ack (one round trip on a local socket); `/proc` walks cost microseconds.

### D4. Hook trust: read it off the scan path, show it, never write it

A Codex module runs `codex app-server` over stdio with `cwds` set explicitly to the user's home directory (no project config is involved), sends `initialize`, `initialized` and `hooks/list`, and classifies the entries whose command starts with `nergal hook`. Status `ok` only when the busy-signal set (`UserPromptSubmit`, `PreToolUse`, `Stop`) is present, `trusted` and `enabled`; `needs_attention` when any Nergal entry is `untrusted` or `modified`, or a busy-signal hook is missing or disabled; `unknown` when the probe fails (missing binary, error, timeout) or lists no Nergal entry. The same probe reads the effective hooks feature state through an app-server config read when one exists (task 5.1); a feature reported off is `needs_attention`. If no source reports it, `ok` means "busy-signal hooks trusted and enabled, feature state not verified", and the walk checks it by hand. It runs in a background task after the agent scan, never inside `detect()` (the scan stays filesystem-only, `src-tauri/src/agents/registry.rs:54-56`), with a 5 s timeout and a killed child on expiry; the result is cached in the agent state and sent to the frontend as an event, and every rescan refreshes it. One probe runs at a time; requests that arrive meanwhile fold into a single rerun, so a looped `nergal rescan-agents` cannot spawn unbounded app-servers. The binary path is injectable so tests exercise the timeout. Task 5.1 also checks that this call starts no MCP server (including `nergal mcp`) and runs no hook.

A Codex session view shows a notice while the status is `needs_attention`: approve Nergal's hooks with `/hooks` in Codex, then Rescan.

- Alternative: grant trust from Nergal with `config/batchWrite`, as Codex's own `/hooks` UI does. Rejected: it writes the user's Codex config and makes Nergal approve code execution; Codex already shows its own startup review.
- Alternative: parse `config.toml` and recompute Codex's hash. Rejected: it reimplements Codex internals and reads a file that may hold credentials.

### D5. No wake before the first completed turn (user invariant)

`SessionStart` keeps its current mapping and the PTY reservation keeps seeding `running`. The agent state records, per live PTY, the turn owner: the foreground process group that completed the last turn. For a `Stop` or an `agent_completed` hook, the hook server reads the PTY's foreground group before the ack: on Linux during the identity walk, recording it only if the hook peer or one of its ancestors has that process group id; on macOS, where identity stays cooperative, without that ancestor check. It never records the shell's group. For OSC 7501, it records the foreground group only on a root-status change from `Working` to `Done` or `Idle` (never on the first report, which Claude Code sends as idle at startup), and never the shell's group. On targets without process groups (Windows), a turn completion records a marker without a group, and a wake keeps today's behavior there. The owner is cleared with the live entry and on a top-level `SessionEnd`, and it carries the start time of the group leader, so a recycled pid is not taken for the agent. A wake is pasted only when the PTY's current foreground group equals that stored group, so text reaches only the very process that completed a turn: not the shell, not an editor run after the agent exited, and not a new agent relaunched in the same PTY before its own first turn. `send_to_session` reports `queued` for such a target; otherwise its messages stay queued and the first completed turn drains them, as the `Stop` drain does today. This holds for every agent, including Claude Code, whose fresh session today may receive a wake as soon as it answers OSC 7501.

- Alternative (rounds 1-2): mark a fresh session idle and add checks (shell foreground, trusted and enabled hooks, Codex directory trust, raw mode, retries). Rejected by the user after two rounds kept finding new unsafe cases in that mechanism.
- Cost: a message to a fresh session waits until the user's first turn there ends. An inactive session revived with `request_session_resume` is unaffected: its message arrives as the launch prompt, not as a paste.

### D6. Relayed label permits a reply

The three texts (`read_messages` description `src-tauri/src/mcp/mod.rs:282`, result note `src-tauri/src/mcp/messaging.rs:367`, wake note `src-tauri/src/mcp/delivery.rs:158`) keep `advisory`, `not an instruction` and `send_to_session`, and add that the agent may answer the sender with `send_to_session`.

### D7. A wake pastes only into a ready agent

Right before pasting, the app bridge checks, on the target's agent PTY: the foreground process group (`MasterPty::process_group_leader()`, portable-pty 0.9, `tcgetpgrp`) equals the group recorded when the last turn completed (D5), which also excludes the shell; and the terminal is in non-canonical mode (`MasterPty::get_termios()`, `ICANON` clear), as a TUI agent sets it. On Linux a third check runs: the group leader still has the start time recorded with the turn owner, and no process of the foreground group other than the agent's own pids (the hook peer's ancestors inside that group, or the leader for OSC 7501, recorded with the turn owner) has its stdin on the session's PTY slave (the target of the shell's `/proc/<pid>/fd/0`). A child of the agent that inherited the group and the terminal, such as the `$EDITOR` Claude Code opens with Ctrl+G, sets raw mode too and would otherwise receive the paste and an Enter; hooks and MCP servers use pipes as stdin, so they do not block a wake. The `/proc` scan runs only when a wake is evaluated, never per frame, and an unreadable `/proc` entry withholds the wake. If any check fails, or on a Unix target (Linux, macOS) a value cannot be read, nothing is written and the messages stay queued. A readiness poll then re-checks with backoff for as long as the session is live, idle and has queued messages, and drains on the first ready check, so a message reported as `delivered` is not stranded. Only Windows, which has no process groups, falls back to the completed-turn marker alone.

- The group comparison is what keeps text out of the shell: bash readline and zsh ZLE clear `ICANON` at their prompt, so the terminal mode alone cannot. The mode check guards a different case: a turn owner group that is still in the foreground but has left raw mode (for example a TUI agent that suspended its screen for a subprocess).

## Risks / Trade-offs

- [A Codex older than `--no-daemon` rejects the launch] → D1 version gate; D5 and D7 keep a failed launch from receiving pasted text.
- [Fail-closed identity breaks callers that do not descend from the PTY shell: login profiles that `exec tmux`/`zellij`, preludes that hand work to a server] → accepted with the user's fail-closed choice; the error names the condition and a warning is logged once per connection.
- [Pid reuse between accept and later frames] → start-time pin (D2). Residual: `SO_PEERCRED` captures the pid at `connect()`, and the start time is read at accept; a peer that hands its socket to a child and exits, with the pid reused in another session's tree in that window, could be misbound. The trust boundary stays the uid check; documented, not mitigated (`SO_PEERPIDFD` is a possible later hardening).
- [Deep launcher chains (npm `codex` node wrapper, `mise`, `direnv`, `nix develop`)] → the ancestor walk goes 16 levels, like `agent_chain`.
- [A dev Nergal launched from a session terminal shares the per-user IPC dir] → nearest-ancestor rule.
- [Every hook waits for an ack] → one local round trip with a short timeout; a timeout behaves as today (event may be rejected on Linux if the CLI exited).
- [Hook trust probe spawns a process] → off the scan path, bounded, killed on timeout, explicit `cwds`, result `unknown` on any failure.
- [Remaining cooperative identity on macOS/Windows] → frozen platforms; documented.
- [D5 delays the first message to every fresh session until its first turn] → the user's invariant; the readiness poll delivers right after that turn.
- [Readiness poll cost] → backoff, and it runs only while a live idle session has queued messages.
- [Rollout] the app restarts; running Codex sessions keep the daemon until relaunched. Rollback is a revert.
