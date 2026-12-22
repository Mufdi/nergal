---
status: archived
implemented: 2026-04-04
archived: 2026-04-04
files:
  - src/components/session/SessionIndicator.tsx
  - src/styles/globals.css
  - src/components/session/SessionRow.tsx
  - src/components/layout/Sidebar.tsx
  - src/components/layout/Workspace.tsx
  - src/components/layout/TopBar.tsx
  - src/components/layout/StatusBar.tsx
  - src/stores/hooks.ts
  - src-tauri/src/hooks/server.rs
---

## Purpose

Provide polymorphic session indicators that communicate session state at a glance via color and motion type, using a shared `SessionIndicator` component across sidebar, TopBar, and collapsed sidebar.

## Implementation Notes

Original spec proposed shape-shifting (circle→squircle→square→diamond). Implemented as circle-only with motion layers instead — more modern, legible at small sizes. Thinking state uses color-only (no animation) per user feedback. During implementation, discovered and fixed a critical session routing bug: all event payloads used Claude CLI session ID instead of nergal session ID, causing cross-session state contamination.

## Requirements

### Requirement: Polymorphic indicator resolves visual state from session data
The system SHALL render a polymorphic indicator for each session that derives its visual state from the session's reported root status (OSC 7501, see `program-status-protocol`), its `modeMap` value, `planReviewStatus`, `askUser` state, and pending `Notification` attention. Attention SHALL take priority over every other state; attention is pending when a plan review is `pending_review`, an ask-user question is pending, notification attention is pending, or the root status is `blocked`. The pending tint on the session tab and sidebar row SHALL follow the same attention sources, root status `blocked` included; the root status SHALL NOT send desktop notifications, because the hooks already notify for permission prompts and questions. Completed SHALL come next. When the session has a root status, the remaining state SHALL come from it: `error` → error, `done` → done, `idle` → idle, and `working` → working when the mode is a tool name, thinking when the mode is `"active"`, and working otherwise (for example after `Stop` while background work runs). When the session has no root status, the remaining resolution SHALL be: idle (mode `"idle"`) > thinking (mode `"active"`) > working (mode is a tool name). Notification attention SHALL be set by the `permission_prompt` and `agent_needs_input` notification types. The `agent_completed` notification type SHALL NOT set attention; it SHALL clear pending notification attention for its session only when that attention came from `agent_needs_input`, because a background agent is answered in agent view and fires no other clearing event. Attention from `agent_needs_input` SHALL survive PostToolUse and Stop of the foreground session, and SHALL clear on `agent_completed`, UserPromptSubmit, and SessionEnd. Other notification attention SHALL clear on PostToolUse, Stop, UserPromptSubmit, and SessionEnd.

#### Scenario: Idle session shows static circle
- **WHEN** a session's mode is `"idle"`, it has no root status, and it has no pending plan review, ask-user, or notification attention
- **THEN** the indicator renders as a static circle with muted gray color and no animation

#### Scenario: Thinking session shows blue circle
- **WHEN** a session's mode is `"active"` (between tool calls) and it has no root status
- **THEN** the indicator renders as a static circle with sky-blue color and no animation

#### Scenario: Working session shows circle with orbital ring
- **WHEN** a session's mode is a tool name (e.g., `"Read"`, `"Edit"`, `"Bash"`) and it has no root status
- **THEN** the indicator renders as a green circle with a rotating orbital ring (0.8s cycle)

#### Scenario: Attention session shows circle with ripple ping
- **WHEN** a session has `planReviewStatus === "pending_review"` OR has a pending `askUser` question OR has pending notification attention
- **THEN** the indicator renders as an orange circle with expanding ripple/ping animation (1.2s cycle)
- **AND** the attention state takes priority over any mode-derived or status-derived state

#### Scenario: Blocked root status shows attention
- **WHEN** session 4 has root status `blocked` with no `kind` (for example the folder-trust prompt) and no hook attention
- **THEN** the indicator renders the attention state
- **AND** session 4's tab and sidebar row carry the same pending tint as an AskUserQuestion
- **AND** no desktop notification is sent for the root status

#### Scenario: Working root status after Stop shows working
- **WHEN** session 4's mode is `"idle"` after a `Stop` hook and its root status is `working`
- **THEN** the indicator renders the working state

#### Scenario: Working root status between tools shows thinking
- **WHEN** session 4's mode is `"active"` and its root status is `working`
- **THEN** the indicator renders the thinking state

#### Scenario: Done root status shows done
- **WHEN** session 4's root status is `done`, its mode is `"Read"` from a late PostToolUse, and it has no attention
- **THEN** the indicator renders the done state: a static green ring with a transparent center and no animation

#### Scenario: Error root status shows error
- **WHEN** session 4's root status is `error` and it has no attention
- **THEN** the indicator renders the error state: a static red X icon with no animation, so it differs from attention and working by shape and not only by color

#### Scenario: Idle root status shows idle
- **WHEN** session 4's root status is `idle` and its mode is `"active"`
- **THEN** the indicator renders the idle state

#### Scenario: Removed root status falls back to hooks
- **WHEN** session 4's root status is removed and its mode is `"Bash"`
- **THEN** the indicator renders the working state

#### Scenario: Background agent needing input sets attention
- **WHEN** a `Notification` hook with `notification_type: "agent_needs_input"` arrives for session 4
- **THEN** session 4 gets pending notification attention
- **AND** its session tab and sidebar row carry the same pending tint as an AskUserQuestion
- **AND** the MCP descriptor reports session 4 as `needs_attention`

#### Scenario: Background agent completion does not set attention
- **WHEN** a `Notification` hook with `notification_type: "agent_completed"` arrives for session 4, which has no pending attention and MCP mode `running`
- **THEN** session 4 SHALL NOT get pending notification attention
- **AND** the MCP descriptor mode of session 4 SHALL stay `running`

#### Scenario: Background agent completion clears a pending input wait
- **WHEN** `agent_needs_input` arrives for session 4, then `agent_completed` arrives for session 4
- **THEN** session 4 SHALL have no pending notification attention
- **AND** the MCP descriptor SHALL report session 4 as `idle` with no `waiting_for`

#### Scenario: Foreground activity keeps a background agent wait
- **WHEN** `agent_needs_input` attention is pending for session 4, then PreToolUse, PostToolUse and Stop arrive for session 4
- **THEN** session 4 SHALL keep its pending notification attention
- **AND** the MCP descriptor SHALL still report session 4 as `needs_attention` with a `waiting_for` that starts with `background agent`

#### Scenario: Prompt submit clears a background agent wait
- **WHEN** `agent_needs_input` attention is pending for session 4 and the user submits a prompt in session 4
- **THEN** session 4 SHALL have no pending notification attention

#### Scenario: Background agent completion keeps a main-session permission wait
- **WHEN** `permission_prompt` attention is pending for session 4, then `agent_completed` arrives for session 4
- **THEN** session 4 SHALL keep its pending notification attention
- **AND** the MCP descriptor SHALL still report session 4 as `needs_attention` with the permission `waiting_for`

#### Scenario: Completed session shows check icon
- **WHEN** a session's status is `"completed"`
- **THEN** the indicator renders as a static check icon with dim color and no animation

### Requirement: Indicator renders in sidebar, TopBar, and collapsed sidebar
The system SHALL use the same `SessionIndicator` component in expanded `SessionRow` (xs: 6px), TopBar session tabs (xs: 6px), and `CollapsedSidebar` (md: 10px).

#### Scenario: Consistent behavior across locations
- **WHEN** a session is in working state
- **THEN** the orbital ring animation appears identically in all three locations at the appropriate size

### Requirement: CSS-only GPU-compositable animations
All indicator animations SHALL use only CSS `@keyframes` with GPU-compositable properties (`transform`, `opacity`). Orbital ring and ripple use `::after` pseudo-elements.

#### Scenario: No layout thrash during animation
- **WHEN** multiple sessions are animating simultaneously
- **THEN** no CSS properties that trigger layout recalculation are animated

### Requirement: Reduced motion accessibility
The system SHALL respect the `prefers-reduced-motion: reduce` media query. When active, all animations MUST be disabled. Color MUST still differ per state.

#### Scenario: Reduced motion preference active
- **WHEN** the user's system has `prefers-reduced-motion: reduce` enabled
- **THEN** all indicators display static circles with state-appropriate colors but no animation

### Requirement: Collapsed sidebar width accommodates indicators
The collapsed sidebar width SHALL be 32px to accommodate 10px indicators with animation overshoot clearance.

#### Scenario: Collapsed sidebar at 32px
- **WHEN** the sidebar is collapsed
- **THEN** it renders at 32px width with `SessionIndicator` at md size for each session

### Requirement: Event payloads use nergal session ID
All Tauri event payloads (`plan:ready`, `cost:update`, `cwd:changed`, `file:changed`, `statusline:update`, `ask:user`, `permission:denied`) SHALL use `nergal_session_id` (falling back to Claude CLI session ID) in the `session_id` field. Frontend listeners SHALL use `payload.session_id` to route state to the correct session.

#### Scenario: Plan ready routed to correct session
- **WHEN** session 4 generates a plan while session 3 is active in the UI
- **THEN** the plan state is associated with session 4, not session 3

#### Scenario: Session switch opens pending plan
- **WHEN** user switches to a session with `pending_review` plan status
- **THEN** the plan tab opens and the right panel expands automatically

### Requirement: Bell glow on an inactive session row
A bell alert from a terminal SHALL make the sidebar row of the owning session glow (the owner of `S1::x1` is `S1`; a free shell has no owner and no glow) for 10 seconds when that session is not the active session. The glow SHALL reuse the row glow markup of the conversation blink and SHALL use the neutral session color. A bell for the active session SHALL change nothing. A new bell during the glow SHALL restart the 10 seconds. Activating the session SHALL clear the glow at once. The glow SHALL NOT change the indicator state and SHALL NOT set attention. Under reduced motion the glow SHALL be static.

#### Scenario: Bell in a background session
- **GIVEN** session `A` is active and session `B` is not
- **WHEN** a bell signal arrives for `B`
- **THEN** the row of `B` SHALL show the glow
- **AND** the glow SHALL be gone 10 seconds later

#### Scenario: Bell in the active session
- **GIVEN** session `A` is active
- **WHEN** a bell signal arrives for `A`
- **THEN** no glow SHALL show on any row

#### Scenario: Second bell restarts the timer
- **GIVEN** a bell for `B` arrived 6 seconds ago
- **WHEN** another bell for `B` arrives
- **THEN** the glow SHALL last until 10 seconds after the second bell

#### Scenario: Activating the session clears the glow
- **GIVEN** the row of `B` glows from a bell
- **WHEN** the user activates `B`
- **THEN** the glow SHALL be gone

#### Scenario: Bell in an auxiliary shell
- **GIVEN** session `A` is active and session `B` has an auxiliary shell `B::x1`
- **WHEN** a bell alert arrives for terminal `B::x1`
- **THEN** the row of `B` SHALL show the glow

#### Scenario: Bell in a free shell
- **WHEN** a bell alert arrives for terminal `free::x9`
- **THEN** no glow SHALL show on any row

#### Scenario: Bell does not set attention
- **WHEN** a bell signal arrives for background session `B` with no other attention source
- **THEN** the indicator of `B` SHALL keep the state its hooks and root status give
- **AND** `B` SHALL carry no pending tint

### Requirement: Terminal progress bar
Progress SHALL be kept per terminal key under its owning session (`free::<shell>` terminals under the key `free`). The pane header of an agent pane or a free shell pane SHALL show a thin progress bar for that terminal's own progress only. The tab of an auxiliary shell in the quake tab strip SHALL show the bar for that shell's terminal key `<session>::<shell>`. A bar SHALL never show another terminal's progress. The sidebar row of a session SHALL show the progress of its agent terminal, or when it has none the most recently updated progress of its auxiliary shells. The bar SHALL be 2 px high. A normal state SHALL fill the percent of the width in the primary color. An error state SHALL use the destructive color and the stored percent. A paused state SHALL use the yellow warning color and the stored percent. An indeterminate state SHALL show a moving stripe animated with CSS keyframes. The bar SHALL carry `role="progressbar"` with `aria-valuenow` for determinate states. A progress state SHALL clear on a removal alert for that terminal or 15 seconds after the last progress alert for that terminal; the 5-second heartbeat of an unchanged state restarts the 15 seconds. Closing a session SHALL clear its progress and stop its timers.

#### Scenario: Normal bar
- **GIVEN** a progress alert `normal`, percent 40, for terminal `S1`
- **THEN** the row of `S1` and the pane header of terminal `S1` SHALL show a bar filled to 40 percent with `aria-valuenow` 40

#### Scenario: Auxiliary shell progress stays on its own quake tab
- **GIVEN** a progress alert `normal`, percent 70, for terminal `S1::x1` and none for `S1`
- **THEN** the quake tab of shell `x1` SHALL show the bar at 70 percent
- **AND** the row of `S1` SHALL show the same bar
- **AND** the pane header of `S1` and the tab of shell `x2` SHALL show no bar

#### Scenario: Free shell progress has no row
- **GIVEN** a progress alert for terminal `free::x9`
- **THEN** the pane header of `free::x9` SHALL show the bar
- **AND** no sidebar row SHALL show a bar

#### Scenario: Error and paused colors
- **WHEN** the state is `error` with percent 60
- **THEN** the bar SHALL be 60 percent wide in the destructive color
- **AND** with state `paused` the bar SHALL use the warning color

#### Scenario: Indeterminate stripe
- **WHEN** the state is `indeterminate`
- **THEN** the bar SHALL show the moving stripe and carry no `aria-valuenow`

#### Scenario: Removal clears the bar
- **GIVEN** the state is normal with percent 80
- **WHEN** a removal alert arrives
- **THEN** no bar SHALL show

#### Scenario: Silence clears the bar after 15 seconds
- **GIVEN** the last progress alert for terminal `S1` arrived at 10:00:00
- **WHEN** no alert arrives until 10:00:15
- **THEN** the bar SHALL be cleared at 10:00:15

#### Scenario: A heartbeat keeps a steady bar alive
- **GIVEN** a program stays at 99 percent and repeats the sequence, so heartbeat alerts arrive at 10:00:00, 10:00:05 and 10:00:10
- **THEN** the bar SHALL still show at 10:00:20 and clear at 10:00:25

#### Scenario: A removal from another terminal or an older pty does not clear the state
- **GIVEN** terminal `S1` set a normal state
- **WHEN** a removal alert arrives for terminal `S1::x1`
- **THEN** the state of `S1` SHALL stay

#### Scenario: A removal from a replaced pty is ignored
- **GIVEN** the agent of `S1` was restarted: pty `P2` set a normal state for terminal `S1`
- **WHEN** the removal alert of the old pty `P1` for terminal `S1` arrives late
- **THEN** the state of `S1` SHALL stay

#### Scenario: Late alerts after the session closed
- **GIVEN** session `S1` was pruned
- **WHEN** a removal alert, a progress update and a bell alert for `S1` arrive
- **THEN** no entry for `S1` SHALL exist in the progress or bell state

#### Scenario: Late alerts after a tab close
- **GIVEN** session `S1` was closed with its tab, `finalizeSessionCloseAction` ran, and `S1` is still in the workspace list
- **WHEN** a progress update and a bell alert for `S1` arrive late from its killed PTY
- **THEN** no entry for `S1` SHALL exist in the progress or bell state

#### Scenario: The first alert of a live session creates its entry
- **GIVEN** session `S1` is live and has no progress or bell state
- **WHEN** `ESC ] 9 ; 4 ; 1 ; 40 BEL` and a bell arrive for `S1`
- **THEN** the progress state of `S1` SHALL hold 40 percent and the bell state of `S1` SHALL hold an expiry when `S1` is not the active session

#### Scenario: A removal never creates an entry
- **GIVEN** session `S1` is live and has no progress state
- **WHEN** a removal alert for `S1` arrives
- **THEN** no entry for `S1` SHALL exist in the progress state

#### Scenario: A resumed session accepts alerts again
- **GIVEN** session `S1` was pruned and then resumed in a new terminal
- **WHEN** a bell alert for `S1` arrives
- **THEN** the bell state SHALL be created

#### Scenario: Closing the session clears progress and timers
- **GIVEN** terminals `S1` and `S1::x1` have progress states with running timers
- **WHEN** session `S1` is pruned
- **THEN** both states SHALL be gone and no timer SHALL fire later
