Linear: FRI-691

## Why

The user wants the agent of a session (Claude Code or Codex) to use Nergal's browser panel the way a person would, as completely as the engine allows: open pages, read them, click, type, upload files, answer dialogs and run scripts. Today the agent needs an outside browser or a separate tool. The agent must do this without taking the mouse or keyboard of the user's computer, so the user keeps working in other applications.

Phase 2 of 2. It depends on `browser-child-webview` (phase 1), which gives every tab a child webview with an isolated profile that Nergal can run code in, and on `agent-control-foundation` (FRI-687), which gives agents `nergal ctl` and a one-click confirmation.

Ceremony: **deep**. The change adds a page-script runtime, eighteen MCP tools, engine hooks for screenshots, file choosers and page dialogs, a permission model for untrusted web content, and an indicator and stop control in the UI.

Decisions of the user (2026-12-13): full control; one authorization (the permission), then no prompts at all; `browser_evaluate` included.

## What Changes

- A page runtime script injected into every child webview. It builds a snapshot of the page (roles, names, values, text, element refs), runs actions that return `{ok, error}` synchronously, and records console messages. Nergal calls it through the engine's own script API (`evaluate_javascript` and `call_async_javascript_function` on the WebKitGTK view), not through wry's `eval`, so exceptions and Promises reach Rust and nothing runs before the first load commit.
- A backend mirror of each session's browser tabs (which tab the user views, the tab list), pushed by the frontend, so the tools resolve their target tab without a round trip.
- Eighteen MCP tools in Nergal's MCP server: `browser_snapshot`, `browser_navigate`, `browser_history`, `browser_click` (left, double, right, middle), `browser_hover`, `browser_type`, `browser_fill` (many fields), `browser_select`, `browser_press_key` (keys and combinations), `browser_scroll`, `browser_wait` (text, element or navigation), `browser_tabs` (list, open, close, switch), `browser_screenshot` (page or element, as an MCP image), `browser_upload` (answers the engine's file chooser), `browser_dialog` (read, accept, dismiss `alert`, `confirm`, `prompt`), `browser_drag`, `browser_console` and `browser_evaluate`. They act on the calling session's browser only and never send OS-level input.
- A per-session permission, **off by default**, in memory. It is the only authorization. It turns on from the browser toolbar toggle, or when an agent runs `nergal ctl browser.access-set enabled=true`, which always shows FRI-687's one-click confirmation (also in free mode). Turning it off never asks. After it is on, no action asks: no approval for new origins, form submits, passwords, payments, uploads or scripts. The MCP tool path never raises a dialog; with the permission off a tool returns `browser_access_disabled` with a hint that names the ctl command.
- An indicator while the agent acts (pill, strip above the page, status-bar chip) and a stop control (pill and chip button, `leader k`, an OS-level chord registered only while an action runs). Stop turns the permission off, cancels the action, and dismisses held page dialogs.
- Engine hooks added to the `browser_webview` module of phase 1: a `Parked` visibility so a hidden or never-shown tab still lays out, creation of a tab's webview while the panel is closed, the `script-dialog` and `run-file-chooser` signal handlers, and the main-thread web view snapshot.
- `browser_evaluate` runs free JavaScript, only inside the isolated child webview (no capability, per-workspace profile). It is logged like every action, with the code truncated.
- Page content is untrusted. Tool results mark it so and bound its size, and the tool descriptions tell the agent to treat it as data. The residual prompt-injection risk is stated in `design.md`: with the permission on, a hostile page can steer the agent anywhere the permission reaches.
- Every tool call is written to the Agent activity log of FRI-687. Typed text, filled values and dialog answers are logged as length only (so a password is never written); evaluate code is logged truncated. Browser calls do not raise toasts.
- The tool annotations table of `nergal-mcp-server` gains the eighteen tools, and `tools/call` results can carry an image item.
- **Removed from the first version of this plan:** the sensitive-action approval dialog, its pending map, `browser_approval_respond`, the origin-approval model and the page-initiated navigation guard.

## Capabilities

### New Capabilities

- `browser-agent-access`: the per-session permission and its two ways on, the ctl command, the eighteen tools, the target tab and tab management, the page runtime, screenshots, uploads, page dialogs, console capture, evaluate, the indicator and stop control, the untrusted-content rules, and the activity log entries.

### Modified Capabilities

- `nergal-mcp-server`: the "Every MCP tool declares its annotations" requirement lists the eighteen browser tools in its table (the registry grows from 15 to 33 tools), and a scenario states that an image result is carried as an MCP image item.

## Impact

- Rust: new module `src-tauri/src/browser_agent/` (access state, result shaping, redaction, errors, host trait, runner, tab rules, dialog slot, upload rules, screenshot shaping, runtime script, Linux engine hooks and a stub), new `src-tauri/src/mcp/browser_tools.rs` (tool definitions and dispatch), `mcp/mod.rs` (`tool_definitions`, `dispatch` arm, `DaemonContext` field, an image-capable result helper), `lib.rs` (state, commands, wiring), `browser.rs` (stop chord), `browser_webview/` (runtime injection, `agent_hooks.rs`, `Parked` visibility, `ensure_live`), `ctl/` of FRI-687 (the `browser.access-set` entry, `reachable_while_off`, a `SwitchContext` for `decide`, two internal frontend commands, ledger entries), `Cargo.toml` (Linux-only `cairo-rs 0.18` and `javascriptcore-rs 1.1`, both already in the lock).
- Frontend: new `src/stores/browserAgent.ts`, `src/lib/browser/agentIndicator.ts`, tab handlers in `src/lib/ctl/handlers.ts`, changes in `BrowserToolbar.tsx`, `StatusBar.tsx`, `BrowserPanel.tsx`, `stores/shortcuts.ts`, `docs/shortcuts.md`, `docs/patterns.md`, `docs/architecture.md`.
- Specs: new `browser-agent-access`; `nergal-mcp-server` modified.
- Dependencies: two Linux-only direct dependencies that the lock already holds (`cairo-rs`, `javascriptcore-rs`), no new crate in the lock; one dev dependency, `happy-dom`, for the runtime tests (the repo has no DOM test environment today). No migration: the activity log table comes from FRI-687 and this change only inserts rows.
- Order: builds after `browser-child-webview` and after `agent-control-foundation` land. The overlap (shared `mcp/mod.rs`, `lib.rs`, the ctl registry and authorize code, the activity recorder, `browser_webview/` files) is named in `implementation.md`.
- Sizing: tier L, at the upper edge. Delivery is split into slice A (core, engine eval, action tools, tabs, wait, console, evaluate, ctl command, indicator, Stop, log) and slice B (the other engine hooks: screenshot, upload, dialogs, parked layout, behind gates G1 to G3). If review prefers, slice B becomes its own sub-issue.
- Out of scope: trusted (`isTrusted`) native input through GDK (needs GTK focus), CAPTCHAs, rich-text editors beyond a plain `contenteditable`, cross-origin iframe refs, closed shadow roots, native pop-ups of the engine (date pickers, select lists, print, HTTP auth, permission prompts), a per-action approval of any kind, a tool that turns the permission on without the user's click.
