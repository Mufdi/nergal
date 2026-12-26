# Plan: ctl-wait-and-focus-notices

## Decisions

### The daemon reports the dialog with an opt-in notification frame

The CLI adds `"notices": true` to the params of `nergal/ctl`. Only then, and only on the CLI transport, the daemon writes `{"jsonrpc":"2.0","method":"nergal/ctl-notice","params":{"kind":"confirmation","timeout_secs":90}}` before the answer. `timeout_secs` is the `wait` of that dialog.

```mermaid
sequenceDiagram
  participant C as nergal ctl
  participant D as daemon
  C->>D: nergal/ctl {command, args, notices: true}
  D-->>C: nergal/ctl-notice {timeout_secs: 90}
  Note over C: print the line on stderr
  D-->>C: result (id 2)
```

Alternatives:

- Client timer ("no answer after 2 s"): rejected. A slow command without a dialog would print a false line.
- Always send the frame: rejected. An older CLI reads exactly one frame and would take the notice as a failed answer.
- A second connection that polls for pending dialogs: rejected. It needs a new method and call ids.
- Countdown frames every 30 s: rejected. The first line already gives the time, and agents read stderr after the fact.

### Cooldown entries keep the outcome

`ConfirmGate` stores the `ConfirmOutcome` next to each cooldown instant. `admit` builds the message from the outcome and `until - now`, rounded up to whole seconds. Alternative: one generic text with the seconds. It does not tell a killed command apart from a denial.

### `note` in the webview result

`quakeSet` and the `palette.set` handler read the open state before they write it. They add `note` only for closed to open. Alternative: a boolean `focus_taken: false`. It does not tell the caller how the user takes focus. No result schema exists for ctl commands, and the daemon passes the webview value through.

## Verified codebase facts (do not re-assume)

- The CLI reads exactly one frame per request: `src-tauri/src/ctl/client.rs:193`. The `nergal/ctl` call is built at `src-tauri/src/ctl/client.rs:241` and read at `src-tauri/src/ctl/client.rs:244`.
- `run_invocation` (`src-tauri/src/ctl/client.rs:278`) wraps the whole exchange in the `--timeout` timer. `client_tests.rs` is hash-locked by an archived change, so keep this signature.
- `run` prints the envelope: `src-tauri/src/ctl/client.rs:348`.
- The dialog waits in `host.confirm` (`src-tauri/src/ctl/mod.rs:589`). The CLI wait is `CONFIRM_TIMEOUT`, 90 s (`src-tauri/src/ctl/mod.rs:33`).
- `confirm` returns `Unavailable` with nothing shown when the window is not ready (`src-tauri/src/ctl/bridge.rs:147`). `CtlHost::frontend_ready` exists (`src-tauri/src/ctl/host.rs:71`).
- `run_ctl_call` owns the stream while the call runs and reads one probe byte to detect a close (`src-tauri/src/mcp/mod.rs:1250`, `src-tauri/src/mcp/mod.rs:1270`).
- `ctl_route` picks the transport from the method; for `nergal/ctl` the params are the request params (`src-tauri/src/mcp/mod.rs:292`). For the `ctl` tool they are the model's arguments.
- The MCP shim also reads one frame per request (`src-tauri/src/mcp/shim.rs:204`). The MCP transport must never get a notice.
- Deny, timeout and cancel start a cooldown (`src-tauri/src/ctl/confirm_gate.rs:123`); 60 s for switches, 30 s per caller otherwise (`src-tauri/src/ctl/confirm_gate.rs:9`). The two messages are built in `admit` (`src-tauri/src/ctl/confirm_gate.rs:67`).
- `quakeSet` (`src/lib/ctl/layoutHandlers.ts:330`) and `palette.set` (`src/lib/ctl/layoutHandlers.ts:431`) return the webview result.
- The command summaries are at `src-tauri/src/ctl/registry.rs:756` and `src-tauri/src/ctl/registry.rs:805`.

## Execution order

1. `confirm_gate.rs`: the outcome and the message.
2. `ctl/mod.rs`: add `execute_notifying`, which takes an `mpsc::UnboundedSender<Value>`; `execute_over` calls it with none. Pass the sender to `run_call` inside its transport tuple (clippy argument limit). Send right before `host.confirm`, only when `frontend_ready()`.
3. `mcp/mod.rs`, `run_ctl_call`: create the channel only for the CLI transport with `params.notices == true`. Add `AsyncWrite` to the bound and loop on a `biased` select: notice (`Some(..) = rx.recv()`), call, probe. A failed write cancels the call like a closed connection. The signature does not change.
4. `client.rs`: send `notices`; read frames until one carries an `id`; skip every frame without one. Add `run_invocation_with_notices(.., &mut dyn FnMut(&str))`; `run_invocation` passes a no-op. `run` passes `eprintln`. Seconds left = `timeout_secs` minus whole elapsed seconds; use the `--timeout` text only when that is below the dialog's `timeout_secs`.
5. `layoutHandlers.ts`: the `note` field.
6. `registry.rs` summaries (append `; does not take keyboard focus`), `SKILL.md`, `docs/architecture.md:71`.

Put new tests in new files: several ctl test files are hash-locked (`openspec/changes/archive/*/handoff/.red-tests`).

Edge cases:

- A dialog queued behind another one in the window gets the same notice. Its time already runs.
- The user answers at once: the notice may be skipped. The answer is what counts.
- The `agent-control.set` and `browser.access-set` dialogs use the same path.

## Builder coordination

One builder. No shared piece with the other changes of the batch is known; `ctl/mod.rs` and `mcp/mod.rs` are the files to check before a merge.
