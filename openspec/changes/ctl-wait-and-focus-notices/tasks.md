Read `plan.md` first.

## 1. CLI waiting line

- [x] 1.1 Test (Red): in a new client test file with a fake daemon, "Waiting line with the default timeout", "Waiting line with a short timeout", "The answer is unchanged by the line"
- [x] 1.2 `client.rs`: send `notices: true`, skip frames without `id`, print the line through `run_invocation_with_notices` (plan step 4)
- [x] 1.3 Test (Red): "New CLI with an older app" (fake daemon that answers with no notice)

## 2. Daemon notice

- [x] 2.1 Test (Red): in a new `mcp` test file over a duplex stream with a blocked dialog, "Older CLI with a new app", "MCP tool call with a dialog"; a CLI request with the flag gets the notice with `timeout_secs` 90 before the answer
- [x] 2.2 Test (Red): "No line without a dialog", "No line when the window is not ready"
- [x] 2.3 Test (Red): "The caller leaves after the waiting line" (CLI transport, `notices: true`: read the notice, drop the client)
- [x] 2.4 `ctl/mod.rs`: `execute_notifying` and the send before `host.confirm` (plan step 2)
- [x] 2.5 `mcp/mod.rs`: `run_ctl_call` writes the notices (plan step 3)

## 3. Cooldown message

- [x] 3.1 Test (Red): in a new gate test file with injected instants, "Cooldown after a denied destructive call", "Cooldown after the caller stopped waiting", "Cooldown after an unanswered switch dialog"; as unit cases, the six combinations of dialog and ending
- [x] 3.2 `confirm_gate.rs`: store the outcome with each cooldown and build the message

## 4. Focus note

- [x] 4.1 Test (Red): in a new `src/lib/ctl` test file, "Opening the palette", "Opening the quake terminal", "No note when nothing opens"
- [x] 4.2 `layoutHandlers.ts`: add `note` only for closed to open
- [x] 4.3 Test (Red): "Help says that focus stays"
- [x] 4.4 `registry.rs`: append `; does not take keyboard focus` to both summaries

## 5. Docs

- [x] 5.1 `src-tauri/resources/agent-skill/nergal/SKILL.md`, under Rules: the stderr line, the cooldown message, and that `palette.set` and `quake.set` leave the focus where it is
- [x] 5.2 `docs/architecture.md:71`: the opt-in `nergal/ctl-notice` frame, CLI transport only

## 6. Verification

- [x] 6.1 `env -C src-tauri cargo clippy -- -D warnings`, `env -C src-tauri GIT_CONFIG_GLOBAL=/dev/null cargo test`, `rtk proxy cargo fmt --check` in `src-tauri`
- [x] 6.2 `npx tsc --noEmit` and the frontend tests of `src/lib/ctl`
- [ ] 6.3 Walk on the dev build: run a destructive command with `--timeout 10`, read the stderr line, run it again and read the cooldown message
