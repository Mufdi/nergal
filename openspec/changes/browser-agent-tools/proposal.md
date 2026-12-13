Linear: FRI-691

## Why

The user wants the agent of a session (Claude Code or Codex) to use Nergal's browser panel the way a person would: open a page, read it, click and fill a form. Today the agent needs an outside browser or a separate tool. The agent must do this without taking the mouse or keyboard of the user's computer, so the user keeps working in other applications.

Phase 2 of 2. It depends on `browser-child-webview` (phase 1), which gives every tab a child webview with an isolated profile that Nergal can run code in.

Ceremony: **deep**. The change adds a page-script runtime, eight MCP tools, a permission and approval model for untrusted web content, and an indicator and stop control in the UI.

## What Changes

- A page runtime script injected into every child webview. It builds a snapshot of the page (roles, names, values, element refs) and runs actions (click, type, select, scroll) that return `{ok, error}` synchronously.
- Eight MCP tools in Nergal's MCP server: `browser_snapshot`, `browser_navigate`, `browser_click`, `browser_type`, `browser_select`, `browser_scroll`, `browser_wait`, `browser_history`. They act on the calling session's browser only. They never send OS-level input.
- A per-session permission, **off by default**. The user turns it on in the browser toolbar. It lives in memory, so it is off again after a restart. No agent command can turn it on, including `nergal ctl` (FRI-687) and its Agent control switch.
- An indicator while the agent acts: a pill and a colored strip next to the page in the browser panel, and a status-bar chip that shows even when the panel is hidden.
- A stop control: a button in the pill and the chip, an in-app shortcut (`leader k`), and an OS-level chord that is registered only while an agent action is running, so it works from other applications. Stop turns the permission off and cancels the running action.
- Approval on sensitive actions through a dialog: navigating to a new origin, submitting a form, and typing into a password or payment field, always outside `localhost`. A navigation the page starts during an agent action to an unapproved origin is blocked.
- Page content is untrusted. Tool results mark it so, bound its size, and the tool descriptions tell the agent to treat it as data. There is no tool that runs free JavaScript.
- Every tool call is written to the Agent activity log of FRI-687 (`agent_activity`), with typed text redacted. Browser calls do not raise toasts, because the indicator already shows them.
- The tool annotations table of `nergal-mcp-server` gains the eight tools.

## Capabilities

### New Capabilities

- `browser-agent-access`: the per-session permission, the page runtime and the eight tools, the indicator and stop control, the approval rules for sensitive actions, the untrusted-content rules, and the activity log entries.

### Modified Capabilities

- `nergal-mcp-server`: the "Every MCP tool declares its annotations" requirement lists the eight browser tools in its table (the registry grows from 15 to 23 tools).

## Impact

- Rust: new `src-tauri/src/mcp/browser_tools.rs` (tool definitions and dispatch), new module `src-tauri/src/browser_agent/` (access state, sensitivity classifier, origin approvals, result shaping, host trait, runtime script), `mcp/mod.rs` (`tool_definitions`, `dispatch` arms, `DaemonContext` field), `lib.rs` (state, commands, wiring), `browser.rs` (stop chord), `browser_webview/` (runtime injection through `initialization_script_for_all_frames`).
- Frontend: new `src/stores/browserAgent.ts`, `src/lib/browser/agentIndicator.ts`, `src/lib/browser/approvalCopy.ts`, changes in `BrowserToolbar.tsx`, `StatusBar.tsx`, `BrowserPanel.tsx`, `stores/shortcuts.ts`, `docs/shortcuts.md`, `docs/patterns.md`.
- Specs: new `browser-agent-access`; `nergal-mcp-server` modified.
- Dependencies: none new beyond phase 1. No migration: the activity log table comes from FRI-687 and this change only inserts rows.
- Order: builds after `browser-child-webview` and after `agent-control-foundation` land. The overlap (shared `mcp/mod.rs`, `lib.rs`, the activity recorder) is named in `implementation.md`.
- Out of scope: screenshots, file upload, CAPTCHAs, rich-text editors beyond a plain `contenteditable`, cross-origin iframes, a free JavaScript tool, driving a tab the agent does not own on another session.
