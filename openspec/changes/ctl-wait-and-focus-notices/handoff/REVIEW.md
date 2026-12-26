---
type: review
feature: ctl-wait-and-focus-notices
reviewer: adversarial
reviewed_at: 2026-12-26T07:10:00-03:00
verdict: FAIL
---

# Review — ctl-wait-and-focus-notices

Method: code reading of the diff against `da0535ea`, the delta spec, the plan and the main spec. No cargo command was run. The socket-buffer behaviour behind finding 1 was measured with a standalone script on a unix socket pair. The full path through the daemon was not executed.

## Diff scope

- Files changed: 14 (tests and artifacts included) · LOC: +692 / -65

## Important

1. [Important] `src-tauri/src/mcp/mod.rs:1281` — the notice write is awaited inside the select arm, so the pinned `call` is not polled while the write is blocked. `ctl/mod.rs:606-616` queues the notice and opens the dialog in the same poll, so the dialog is already on screen at that point. If the client's receive side is full, `write_frame` blocks without limit. The 90 s sleep in `ctl/bridge.rs:165` then never fires, the gate permit stays held, and an "Allow" click sits in the oneshot until the client drains the socket. Only then does the command run. A caller can therefore use `notices: true` to keep a dialog open past 90 s, or to bank an approval and choose when it runs. A blocked `agent-control.set` also holds `switch_pending`, so every other switch request gets `confirmation_pending`. How to reach it: pipeline N `help` requests without reading the replies, then send the flagged call. With the daemon's header-plus-payload write pattern, the measured buffer was exactly full after whole replies of 200 B, 1 kB, 5 kB and 20 kB, and the next 4-byte header blocked. The normal CLI cannot trigger this, because it reads its `initialize` reply first; it takes a crafted client of the same user. Before this change nothing was written during the call, so the timeout always ran. Breaks the main spec "No answer within 90 seconds SHALL return `confirmation_timeout` and SHALL close the dialog". → Keep polling `call` while the notice is written, or bound the write with a short timeout and cancel the call when it expires. Add a test with a full duplex buffer and paused time. plan-covered: no

## Nits

2. [Nit] `src-tauri/src/ctl/client.rs:412` — `eprintln!` panics when stderr is a pipe whose reader has closed, and the release profile has `panic = "abort"` (`src-tauri/Cargo.toml:179`). A `--json` caller that closed its stderr pipe used to get its envelope, since `--json` wrote nothing to stderr. It now aborts at the waiting line, which also closes the dialog and starts a cooldown. The delta spec says stdout and the exit code stay as without the line. → Use `writeln!(std::io::stderr(), ..)` and ignore the error.
3. [Nit] `src-tauri/src/ctl/client.rs:205` — every frame without an `id` is skipped, but the daemon's parse-error answer also has none (`mcp/mod.rs:1150` with `skip_serializing_if` at `mcp/mod.rs:191`). An `--args` object nested close to the JSON recursion limit parses in the CLI, then fails in the daemon once it is wrapped in `params.args`. The CLI used to report `failed` with the daemon's text at once; it now waits the whole `--timeout` and reports `client_timeout`. → Skip only frames that carry a `method`.
4. [Nit] `src-tauri/src/ctl/confirm_gate.rs:108` — all external terminals share the key `external` (`mcp/mod.rs:150`). A second terminal that never raised a dialog can be told that "the last confirmation dialog of this caller was denied". The sharing predates this change and the delta spec fixes the wording, so the fix belongs in the spec. It discloses only how the other dialog ended. → For the shared keys, say "of a caller outside a Nergal session", or record the wording as accepted.

## Compliance

- [x] Waiting line, default and short timeout — `client.rs:212`, `client.rs:272`, `client.rs:412`; seconds come from `timeout_secs` minus whole elapsed seconds, as planned.
- [x] Answer unchanged by the line — the line goes to stderr only and `client.rs:205` returns the frame with the `id`; see nit 2 for a closed stderr.
- [x] No line without a dialog, or when the window is not ready — `ctl/mod.rs:566`, `ctl/mod.rs:606-608`.
- [x] New CLI with an older app — the flag is an ignored param and the first frame has an `id`.
- [x] Older CLI with a new app, MCP tool call — `mcp/mod.rs:1262-1263` needs both the CLI transport and the flag.
- [x] Caller leaves after the line — `mcp/mod.rs:1286-1291`.
- [x] Cooldown refusal, six combinations — `confirm_gate.rs:34`, `confirm_gate.rs:137`.
- [x] Focus note and help text — `layoutHandlers.ts:338-341`, `layoutHandlers.ts:439-442`, `registry.rs:757`, `registry.rs:806`.
- [.] Tasks 6.1 (Rust gates) and 6.3 (walk) are still open in `tasks.md`.

Checked, no finding:

- Rounding: `now < until` holds whenever a refusal is built, so it never says 0 s. `Allow` and `Unavailable` start no cooldown.
- The gate lock is never held across an await.
- Each call raises at most one dialog and one notice. A notice queued in the same poll as the answer is dropped, never sent after it.
- The notice goes only to the connection that made the call and carries only the dialog length.
- The quake and palette shortcuts take the focus of a surface opened through ctl instead of closing it (`stores/shortcuts.ts:91`, `stores/shortcuts.ts:335`), so the note is true. With no active session `quake.set` refuses before any note.
- `docs/architecture.md` and `SKILL.md` match the code.

## Harness entropy check

- Speculative abstractions? · WHAT-comments? · New deps without user confirm? → no

## Verdict

FAIL — one Important finding. The happy path, version compatibility in both directions, the MCP exclusion, the cooldown text and the focus note match the spec. The blocking notice write removes the 90 s bound of the dialog for a client that does not read. It needs a deliberately crafted same-user client, but it weakens the confirmation gate and the fix is small.
