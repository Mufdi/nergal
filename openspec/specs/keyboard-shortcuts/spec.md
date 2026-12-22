---
status: archived
implemented: 2026-03-25
archived: 2026-04-04
files:
  - src/stores/shortcuts.ts
  - src/hooks/useKeyboardShortcuts.ts
  - src/stores/layout.ts
---

## Purpose

Define focus zone tracking, terminal bypass, and a central shortcut registry for navigation, session switching, tab management, and panel actions.

## Implementation Notes

All requirements implemented. Known deviations:
- **Terminal bypass**: Shortcuts still fire when terminal is focused (no focusZone gate in handler). Only Ctrl+Ñ/Ctrl+; are explicitly handled via `attachCustomKeyEventHandler`. Practical impact minimal since xterm.js `attachCustomKeyEventHandler` returns false for nergal shortcuts.
- **Ctrl+K in terminal**: No explicit terminal zone check — toggle happens regardless of focus zone.

## Requirements

### Requirement: Focus zone tracking
The system SHALL track the current focus zone as one of: sidebar, terminal, panel. A Jotai atom SHALL hold the current zone. Focus zone SHALL update when user clicks in a zone or uses zone-switching shortcuts.

#### Scenario: Click in terminal sets zone
- **WHEN** user clicks inside the terminal area
- **THEN** focusZoneAtom is set to "terminal"

#### Scenario: Click in right panel sets zone
- **WHEN** user clicks inside the right panel
- **THEN** focusZoneAtom is set to "panel"

### Requirement: Terminal focus bypass
Keyboard ownership between nergal and the agent CLI SHALL be governed by the `keyboard_ownership` switch (see *Keyboard ownership switch*), not by a blanket terminal bypass. In both modes, keys not bound by nergal reach the PTY untouched, and the focus-terminal binding (default `Ctrl+Ñ`, physical `Semicolon`; rebindable) focuses the terminal from any zone. The which-key/leader pending state is the only situation where unbound keys are withheld from the PTY.

#### Scenario: Unbound key reaches the PTY
- **WHEN** focus is in the terminal and the user presses `Ctrl+G` (unbound in nergal)
- **THEN** the keystroke reaches the PTY (agent external-editor)

#### Scenario: Ctrl+Ñ escapes to terminal from any zone
- **WHEN** focus is in any zone and the user presses `Ctrl+Ñ`
- **THEN** focus moves to the terminal

### Requirement: Navigation shortcuts
The system SHALL provide: `Ctrl+B` toggle sidebar (`scope: "app"`), `leader Shift+B` toggle sidebar (leader alias — keeps the sidebar reachable from any zone in both ownership modes, since agent mode yields `Ctrl+B` to the PTY in terminal focus), `Ctrl+Shift+B` toggle right panel (global), `Alt+←/→` cycle focus zones (global), `Ctrl+Ñ` focus terminal (default binding; rebindable), `Ctrl+{` focus right panel (`focus-panel`, default binding; rebindable), `Ctrl+}` quake terminal (dual key/code match), `Ctrl+Enter` fullscreen terminal, `Ctrl+,` settings, `leader o` toggle ports popover, `leader h` notification history, and `leader ←` / `leader →` focus the session pane left or right of the focused pane.

`Alt+←/→` SHALL walk the session panes before it leaves the terminal zone. With the terminal zone focused, `Alt+→` SHALL focus the pane to the right of the focused pane, and `Alt+←` the pane to its left. At the last pane, `Alt+→` SHALL move to the next zone. At the first pane, `Alt+←` SHALL move to the previous zone. Entering the terminal zone from another zone SHALL keep the focused pane. With one pane, `Alt+←/→` SHALL cycle the zones exactly as before. `leader ←/→` SHALL work from any zone, SHALL set the zone to `terminal`, and SHALL change nothing at the first or last pane.

#### Scenario: Sidebar via leader in agent mode
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the terminal, and the user presses `Ctrl+Space` then `Shift+B`
- **THEN** the sidebar toggles (while plain `Ctrl+B` reaches the PTY)

#### Scenario: Toggle sidebar in default mode
- **WHEN** `keyboard_ownership` is `"nergal"` and the user presses `Ctrl+B` from any zone
- **THEN** the sidebar toggles

#### Scenario: Sidebar yields to the agent in agent mode
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the terminal, and the user presses `Ctrl+B`
- **THEN** the PTY receives `Ctrl+B` (Claude Code background command) and the sidebar does not toggle

#### Scenario: Ports popover via leader
- **WHEN** dev servers are detected and the user presses `Ctrl+Space` then `o`
- **THEN** the ports popover toggles

#### Scenario: Alt+Right walks to the next pane
- **GIVEN** three panes hold sessions `s1`, `s2` and `s3`, pane 1 (`s1`) is focused, and the terminal zone has focus
- **WHEN** the user presses `Alt+→`
- **THEN** pane 2 is the focused pane and `activeSessionIdAtom` is `s2`
- **AND** `focusZoneAtom` stays `"terminal"`

#### Scenario: Alt+Right at the last pane leaves the zone
- **GIVEN** two panes hold `s1` and `s2`, pane 2 is focused, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"panel"` and pane 2 stays the focused pane

#### Scenario: Alt+Left at the first pane leaves the zone
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the terminal zone has focus
- **WHEN** the user presses `Alt+←`
- **THEN** `focusZoneAtom` is `"sidebar"` and pane 1 stays the focused pane

#### Scenario: Entering the zone keeps the focused pane
- **GIVEN** two panes hold `s1` and `s2`, pane 2 is focused, and the sidebar zone has focus
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"terminal"` and pane 2 stays the focused pane

#### Scenario: One pane cycles zones as before
- **GIVEN** one pane holds `s1`, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"panel"`

#### Scenario: Leader Right from another zone
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the panel zone has focus
- **WHEN** the user presses `Ctrl+Space` then `→`
- **THEN** pane 2 is the focused pane and `focusZoneAtom` is `"terminal"`

#### Scenario: Leader Left at the first pane changes nothing
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+Space` then `←`
- **THEN** pane 1 stays the focused pane and `focusZoneAtom` stays `"terminal"`

### Requirement: Session switching shortcuts
The system SHALL provide `Ctrl+1..9` to switch to session N (locked). The target workspace SHALL prefer the sidebar-focused workspace when the sidebar owns focus (existing `numericTargetWorkspace` behavior), falling back to the active session's workspace. A `Ctrl+digit` that switches to, or resumes, a session SHALL set the focus zone to `terminal`, as a click on the session does. The system SHALL provide `Ctrl+Shift+1..9` to jump to project/workspace N (was `Ctrl+Alt+1..9`); jumping SHALL leave focus in the sidebar so a following `Ctrl+digit` targets the jumped-to workspace. The `focused-session-*` entries (`Ctrl+Shift+1..9` old semantics) are removed as redundant.

#### Scenario: Jump to project then pick a session
- **WHEN** the user presses `Ctrl+Shift+3` (project 3) and then `Ctrl+2`
- **THEN** session 2 of project 3 becomes active

#### Scenario: Ctrl+digit from terminal focus
- **WHEN** focus is in the terminal and the user presses `Ctrl+2`
- **THEN** session 2 of the active workspace becomes active

#### Scenario: First Ctrl+digit of a run moves the halo to the terminal
- **GIVEN** Nergal just started, no session is active, and the focus zone is `sidebar`
- **WHEN** the user presses `Ctrl+1` and session 1 resumes
- **THEN** the focus zone is `terminal`

#### Scenario: Ctrl+digit to the session that is already active
- **GIVEN** session 2 is active with a live terminal and the focus zone is `sidebar`
- **WHEN** the user presses `Ctrl+2`
- **THEN** the focus zone is `terminal` and the terminal has DOM focus

#### Scenario: Ctrl+digit to a live session from the sidebar
- **GIVEN** session 2 has a live terminal and the focus zone is `sidebar`
- **WHEN** the user presses `Ctrl+2`
- **THEN** session 2 becomes active and the focus zone is `terminal`

### Requirement: Tab navigation shortcuts
The system SHALL provide shortcuts for navigating and managing tabs in the right panel.

#### Scenario: Next tab
- **WHEN** user presses Ctrl+Tab (outside terminal)
- **THEN** the next tab in the tab bar becomes active

#### Scenario: Previous tab
- **WHEN** user presses Ctrl+Shift+Tab (outside terminal)
- **THEN** the previous tab in the tab bar becomes active

#### Scenario: Close active tab
- **WHEN** user presses Ctrl+W (outside terminal)
- **THEN** the active tab is closed (with unsaved confirmation if needed)

#### Scenario: Reopen closed tab
- **WHEN** user presses Ctrl+Shift+T (outside terminal)
- **THEN** the most recently closed tab reopens

### Requirement: Panel opening shortcuts
Daily surfaces SHALL keep `Ctrl+Shift+letter` (mnemonic = initial): `P` plan, `G` git, `D` diff, `S` spec, `K` file picker, `T` reopen last closed, `H` toggle annotation mode, `R` revise/resolve/apply (contextual), `B` right panel, `O` Obsidian panel (was `Ctrl+Shift+Q`; keeps the `obsidianEnabledAtom` gate). Long-tail surfaces SHALL move to the leader layer: `leader a` activity drawer, `leader b` browser, `leader c` ClickUp, `leader l` Linear, `leader o` ports popover, `leader x` cross-session, `leader s` scratchpad, `leader d` annotations drawer, `leader 0` zen (expand active panel), `leader Shift+F` files panel (moved from `Ctrl+Shift+F`, which now opens the in-terminal find bar). The system MUST NOT bind `Ctrl+Shift+U` (IBus), `Ctrl+Shift+C` (terminal copy), or `Ctrl+Shift+A`/`Ctrl+Shift+E` (OpenCode select-line).

#### Scenario: Integration panel via leader
- **WHEN** the user presses `Ctrl+Space` then `l`
- **THEN** the Linear panel toggles (gated on API key as today)

#### Scenario: Zen via leader 0
- **WHEN** a panel is active and the user presses `Ctrl+Space` then `0`
- **THEN** the active panel expands to Zen (same contextual routing as the old `Ctrl+Shift+0`)

#### Scenario: Files panel via leader
- **WHEN** the user presses `Ctrl+Space` then `Shift+F`
- **THEN** the Files panel toggles, as `Ctrl+Shift+F` did before

#### Scenario: Ctrl+Shift+F no longer opens Files
- **WHEN** the user presses `Ctrl+Shift+F` while the Files panel is closed
- **THEN** the Files panel stays closed and the find bar opens over the focused terminal

### Requirement: Action shortcuts
The system SHALL provide: `Ctrl+Shift+Enter` Ship (was `Ctrl+Shift+Y`), `leader p` push, `leader m` complete merge, `leader r` rename branch, `leader q` Obsidian quick capture, `leader v` vault search, `leader n` new session, `leader w` close session (soft-close), `leader Shift+W` add workspace, `leader e` open in IDE, `leader t` clear completed tasks. The stale `Ctrl+Shift+M` (merge modal) and `Ctrl+Shift+C` (commit modal) bindings no longer exist (merge/commit live in the Git panel; `Ctrl+Shift+C` is never-bind).

#### Scenario: Ship from any zone
- **WHEN** the user presses `Ctrl+Shift+Enter` with an active git-workspace session
- **THEN** the Ship preview dialog opens (same pre-checks as today: nothing-to-ship toast when empty)

#### Scenario: New session via leader
- **WHEN** the user presses `Ctrl+Space` then `n`
- **THEN** a new session flow starts (the agent CLI recovers bare `Ctrl+N` history-next)

### Requirement: Shortcut registry
All shortcuts SHALL be defined in the central registry (`stores/shortcuts.ts`) as action objects containing: id, label, keys (combo, chord `"leader <key>"`, or `""` for palette-only), category, `scope` (`"global"` default | `"app"`), optional `group` (which-key family), keywords, and handler. The command palette and the dispatcher SHALL consume the same override-resolved registry.

#### Scenario: Registry drives dispatcher, palette and which-key
- **WHEN** the app initializes
- **THEN** the dispatcher, the command palette, and the which-key popover all render from the same resolved registry (no hardcoded duplicate lists)

### Requirement: Ship action shortcut (global)
The system SHALL bind `Ctrl+Shift+Enter` to the Ship action. From any focus zone, pressing it SHALL open the Ship preview dialog for the active session (with the existing nothing-to-ship pre-check). The registry entry keeps `id: "ship-session"`.

#### Scenario: Ship shortcut fires from terminal zone
- **WHEN** focus is in the terminal and the user presses `Ctrl+Shift+Enter`
- **THEN** the Ship preview dialog opens

#### Scenario: Ctrl+Enter neighbor misfire is recoverable
- **WHEN** the user intended `Ctrl+Enter` (fullscreen) but pressed `Ctrl+Shift+Enter`
- **THEN** the Ship dialog (or nothing-to-ship toast) appears and `Esc` dismisses it without side effects

### Requirement: Push action shortcut (global)
The system SHALL bind `leader p` to the explicit Push action (push-only, no commit, no PR), replacing `Ctrl+Alt+P`. Behavior is unchanged: push when there is work to push, toast otherwise.

#### Scenario: Push via leader
- **WHEN** the user presses `Ctrl+Space` then `p` with commits ahead
- **THEN** the system pushes and shows the result toast

### Requirement: Ship-Enter contextual shortcut (git panel textarea)
Within the git panel commit textarea, `Ctrl+Shift+Enter` SHALL trigger Ship using the textarea contents. This binding is local to the textarea and does NOT appear in the global shortcut registry.

#### Scenario: Ship-Enter with message and staged
- **WHEN** commit textarea has a non-empty message, there are staged files, and user presses `Ctrl+Shift+Enter`
- **THEN** Ship proceeds (commit + push + PR preview) using the textarea message

#### Scenario: Ship-Enter with empty message opens dialog
- **WHEN** commit textarea is empty and user presses `Ctrl+Shift+Enter`
- **THEN** the global Ship preview dialog opens (same as `Ctrl+Shift+Y`)

### Requirement: Scratchpad toggle shortcut
The system SHALL bind `leader s` to toggle the scratchpad floating panel (was `Ctrl+Alt+L` — the `Ctrl+Alt` tier is removed). `Ctrl+L` remains governed by the app-scope rules (browser URL bar focus outside the terminal; the terminal's clear-screen reachable per ownership mode / passthrough).

#### Scenario: Toggle scratchpad via leader
- **WHEN** the user presses `Ctrl+Space` then `s`
- **THEN** the scratchpad floating panel opens or closes

### Requirement: Context-scoped tab shortcuts inside scratchpad
When the scratchpad panel is open AND focus is contained within the panel subtree, the system SHALL hijack tab-management shortcuts (`Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+T`, `Ctrl+W`, `Ctrl+Shift+T`) so they operate on scratchpad tabs, scoped via DOM containment — unchanged from today. Other shortcuts keep their global behavior while the scratchpad is focused; the example set updates to the new map (`Ctrl+B`, `Ctrl+1..9`, `leader s`).

#### Scenario: Other shortcuts remain global while scratchpad is focused
- **WHEN** the scratchpad is focused and the user presses `Ctrl+B`, `Ctrl+1..9`, or `Ctrl+Space` then `s`
- **THEN** those fire with their global behavior (sidebar toggle, session switch, scratchpad toggle)

### Requirement: Obsidian quick capture shortcut
The registry entry `obsidian-quick-capture` SHALL be bound to `leader q` (was `Ctrl+Alt+Q`), keeping the `obsidianEnabledAtom` gate and its toast behavior.

#### Scenario: Quick capture via leader
- **WHEN** Obsidian is configured and the user presses `Ctrl+Space` then `q`
- **THEN** the quick-capture panel opens

### Requirement: Vault search shortcut
The registry entry `obsidian-vault-search` SHALL be bound to `leader v` (was `Ctrl+Alt+O`; the historical `ctrl+alt+v` in this spec was already stale), keeping the `obsidianEnabledAtom` gate.

#### Scenario: Vault search via leader
- **WHEN** Obsidian is configured and the user presses `Ctrl+Space` then `v`
- **THEN** the vault-search modal opens

### Requirement: Leader key and pending state machine
The system SHALL provide a leader key bound to `Ctrl+Space` (physical `event.code === "Space"`, layout-independent). Pressing the leader SHALL enter a *pending* state that waits for one continuation keystroke. The interaction is two discrete presses (press and release the leader, then press one key) — no key needs to be held.

While the leader is pending:
- ALL keydown events SHALL be consumed by the dispatcher (nothing reaches the PTY) until the state resolves or cancels.
- The state SHALL cancel without side effects on `Esc`, on a second leader press (re-tap), or after a 2000 ms timeout.
- A valid continuation SHALL fire its registered action and clear the state.

The leader binding SHALL be rebindable from the keymap editor like any other row (post-walk revision 2026-07-03: originally UI-locked; the user opted for rebind + validation). Combo validation SHALL reject declared OS/DE-reserved combos with the reservation named in the message (the `RESERVED_COMBOS` ban list — IBus unicode input, GNOME open-terminal / lock-screen / workspace-switch). The leader row SHALL carry a platform-conditional hint — shown ONLY on the OSes where `Ctrl+Space` is actually contested (macOS: input-source switch; Windows: CJK IME toggles), naming `Ctrl+.` as the suggested alternative; on Linux no hint is shown (nothing about other systems).

#### Scenario: Leader rebind honored
- **WHEN** the user rebinds the leader row to `Ctrl+.` (or config contains `keymap_overrides: { "leader": "ctrl+." }`)
- **THEN** `Ctrl+.` activates the leader and `Ctrl+Space` does not

#### Scenario: OS-reserved combo rejected with reason
- **WHEN** the user tries to record `Ctrl+Alt+T` for any shortcut
- **THEN** validation rejects it and the message names the reservation (GNOME open-terminal)

#### Scenario: Leader then continuation fires the action
- **WHEN** the user presses and releases `Ctrl+Space`, then presses `p`
- **THEN** the Push action fires and the pending state clears

#### Scenario: Timeout cancels cleanly
- **WHEN** the user presses `Ctrl+Space` and presses nothing for 2000 ms
- **THEN** the pending state clears, no action fires, and no keystroke is sent to the PTY

#### Scenario: Esc cancels
- **WHEN** the leader is pending and the user presses `Esc`
- **THEN** the pending state clears and the `Esc` is NOT forwarded to the PTY

#### Scenario: Leader works from terminal focus
- **WHEN** focus is in the terminal and the user presses `Ctrl+Space` then `c`
- **THEN** the ClickUp panel toggles and neither keystroke reaches the PTY

### Requirement: Which-key popover
On leader press the system SHALL show a which-key popover listing the valid continuations with their labels, grouped by family (surfaces, git, vault, session, terminal). The popover:
- SHALL appear after a configurable delay (default 150 ms) so fluent users never see it.
- SHALL be derived from the resolved shortcut registry (labels + effective keys + a `group` metadata field on registry entries), never from a popover-local hardcoded list.
- SHALL disappear when the pending state resolves or cancels.

While the leader is pending, the status bar SHALL show a `Ctrl+Space …` breadcrumb.

#### Scenario: Hesitant user sees the menu
- **WHEN** the user presses `Ctrl+Space` and waits 200 ms
- **THEN** the popover is visible and lists every leader continuation with its label and key

#### Scenario: Fluent user never sees it
- **WHEN** the user presses `Ctrl+Space` then `c` within 150 ms
- **THEN** the ClickUp panel opens and the popover never rendered

#### Scenario: Popover reflects remaps
- **WHEN** a leader continuation has been remapped via keymap overrides
- **THEN** the popover shows the effective (overridden) key, not the default

### Requirement: Passthrough to the agent (send-to-terminal)
The system SHALL guarantee that every agent-CLI shortcut remains reachable even when nergal shadows it. With the leader pending:
- `.` SHALL enter *raw mode*: the next keystroke (any combination, including bare keys) is forwarded verbatim to the active PTY (respecting the active session and the quake zone), then the state clears. Raw mode shares the 2000 ms timeout.
- `Ctrl+<key>` where `<key>` is a registered continuation SHALL be tolerated as that continuation (sloppy chording — the user kept Ctrl held from the leader press).
- `Ctrl+<key>` where `<key>` is NOT a continuation SHALL be a safe no-op that keeps the which-key open with a hint pointing at `.` (send to terminal). It MUST NOT be forwarded to the PTY implicitly — an accidental `Ctrl+Z`/`Ctrl+D` must never reach the agent by mistake.

#### Scenario: Shadowed agent shortcut delivered via raw mode
- **WHEN** the user presses `Ctrl+Space`, then `.`, then `Ctrl+K`
- **THEN** `Ctrl+K` is written to the active PTY (Claude Code kill-to-EOL) and the command palette does NOT open

#### Scenario: Sloppy chording tolerated
- **WHEN** the user presses `Ctrl+Space` and, with Ctrl still held, presses `p` (producing `Ctrl+P`)
- **THEN** the Push action fires (same as plain `p`)

#### Scenario: Non-continuation Ctrl combo is safe
- **WHEN** the leader is pending and the user presses `Ctrl+Z`
- **THEN** nothing is sent to the PTY, no action fires, and the which-key shows the send-to-terminal hint

#### Scenario: Raw mode respects the quake zone
- **WHEN** focus is in the quake terminal and the user sends a combo via `leader` → `.`
- **THEN** the keystroke is forwarded to the quake shell's PTY, not the agent session

### Requirement: Keyboard ownership switch
The system SHALL provide a config setting `keyboard_ownership: "nergal" | "agent"` (default `"nergal"`), frontend-owned in `config.json` and editable from Settings → Keymap. The binding map SHALL be identical in both modes; the switch only decides who wins the disputed keys:

- **`nergal`**: every registry binding is claimed globally, including the app-scope entries. Agent shortcuts are reached via passthrough.
- **`agent`**: entries with `scope: "app"` only claim the key when the focus zone is not terminal/quake; with focus in the terminal the keydown reaches the PTY untouched.

#### Scenario: Default mode claims disputed keys globally
- **WHEN** `keyboard_ownership` is `"nergal"` (default), focus is in the terminal, and the user presses `Ctrl+W`
- **THEN** the session soft-closes (nergal behavior); the PTY does not receive the key

#### Scenario: Agent mode passes disputed keys through
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the terminal, and the user presses `Ctrl+W`
- **THEN** the keydown reaches the PTY (agent delete-word) and no nergal action fires

#### Scenario: Agent mode still claims app-scope keys outside the terminal
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the right panel, and the user presses `Ctrl+W`
- **THEN** the active panel tab closes

### Requirement: Shortcut scopes
Registry entries SHALL carry a `scope: "global" | "app"` field (default `"global"`). The app-scope set is: `Ctrl+B` (toggle sidebar), `Ctrl+W` (close tab), `Ctrl+S` (save file), `Ctrl+L` (focus browser URL bar), `Alt+↑/↓` (navigate items). When an app-scope entry declines to claim a key (agent mode + terminal focus), the dispatcher MUST return without `preventDefault` so the event genuinely reaches the PTY — handlers that would no-op MUST NOT swallow the event.

Two deliberate exceptions sit outside this gate and remain nergal-owned in BOTH ownership modes (documented in `docs/shortcuts.md`):
- the quake tab-management overrides (`Ctrl+W` close shell / `Ctrl+Shift+T` new shell while quake owns focus) — quake shell tabs are nergal UI, and their PTY hosts a plain shell, not the agent;
- the browser panel's Tauri-level reserved chords (`Ctrl+T/W/Tab/Shift+Tab/R/F5` and `Ctrl+Shift+0` toggle-mode), which fire only while the embedded cross-origin iframe holds focus — the iframe traps ordinary keydown, so registry shortcuts (including leader chords) structurally cannot fire there and these OS-level chords are the only escape hatches. `Ctrl+Shift+0` therefore survives *iframe-focus only* even though the global zen binding moves to `leader 0`.

#### Scenario: No swallowed no-ops
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the terminal, and the user presses `Alt+↑`
- **THEN** the event is not prevented and the PTY receives it (pi dequeue), instead of a silent nergal no-op

#### Scenario: Quake tab management is mode-independent
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the quake terminal, and the user presses `Ctrl+W`
- **THEN** the active quake shell tab closes (deliberate exception; the shell's delete-word remains reachable via `leader .`)

### Requirement: Palette-only registry entries
The registry SHALL support entries with `keys: ""` — actions with no key binding that still appear in the command palette (and can later be bound via the keymap editor). The provider-status popover SHALL be exposed as TWO palette-only entries, one per status page ("Provider status: Claude", "Provider status: OpenAI"), so both are reachable regardless of which agent the active session runs (post-walk revision 2026-07-03: a single agent-inferred entry only ever surfaced one provider).

#### Scenario: Provider status reachable from the palette
- **WHEN** the user opens the command palette and types "status"
- **THEN** both "Provider status: Claude" and "Provider status: OpenAI" entries appear without key badges, and selecting one opens the provider-status popover for that provider

#### Scenario: Unbound entries never match keydown
- **WHEN** an entry has `keys: ""`
- **THEN** the dispatcher skips it for every keydown

### Requirement: Keymap editor supports the layer model
Settings → Keymap SHALL group shortcuts by layer (Core / Surfaces / Leader / App-scope), record two-step chords for leader continuations (first the prefix, then the continuation), and display chords as `Ctrl+Space` + key in `Kbd` chips. `LOCKED_SHORTCUT_IDS` SHALL contain `command-palette` and `session-1..9`; `leader` and `focus-terminal` SHALL be rebindable (protected by the declared reservation bans, `focus-panel` SHALL be rebindable too, with helper hints under the leader, focus-terminal and focus-panel rows — the focus-terminal hint explains the physical-key identity: Ñ on Spanish layouts, `;` elsewhere, adapted via the Keyboard API where available; the focus-panel hint names the key two keys right of L: `{` on LatAm layouts, `´` on Spanish (Spain), `'` elsewhere; both physical-key hints are hidden while the row is rebound). Combo validation SHALL allow leader continuations without a Ctrl/Alt modifier (the prefix already isolates them from terminal typing) and SHALL check collisions within the leader namespace separately from the global namespace.

#### Scenario: Recording a leader continuation
- **WHEN** the user records a new binding for "ClickUp panel" and presses `Ctrl+Space` then `u`
- **THEN** the editor captures the chord `leader u` and validates it against other leader continuations only

#### Scenario: Bare-letter global rejected, bare-letter continuation accepted
- **WHEN** the user tries to bind a plain `g` as a global shortcut
- **THEN** validation rejects it (terminal typing interference)
- **WHEN** the user binds plain `g` as a leader continuation
- **THEN** validation accepts it

### Requirement: Keymap overrides migration
On startup after the restructure, `keymap_overrides` SHALL be cleaned in one pass:
- entries referencing removed shortcut ids (e.g. `focused-session-*`) SHALL be dropped;
- surviving overrides whose combo now collides (same signature, same namespace) with a NEW default binding SHALL also be dropped — under first-match-wins dispatch a pre-restructure override to e.g. `ctrl+shift+enter` or `ctrl+shift+o` (both free when it was validated) would otherwise silently shadow Ship / the Obsidian panel.

The user SHALL see a one-time notice in Settings → Keymap listing every dropped entry and why. Non-colliding overrides for surviving ids remain in effect over the new defaults.

#### Scenario: Stale override cleaned
- **WHEN** config contains an override for `focused-session-3` and the app starts after the restructure
- **THEN** the override is removed from config and the one-time notice mentions it

#### Scenario: Colliding override cleaned
- **WHEN** config contains `{"open-ide": "ctrl+shift+enter"}` (valid pre-restructure) and the app starts after the restructure
- **THEN** the override is dropped (it collides with the new Ship default), `open-ide` falls back to `leader e`, and the notice explains the collision

### Requirement: One-shot shortcut signals
The new-session, add-workspace and jump-to-project signals SHALL be cleared by the component that consumes them, at the moment it acts. A component that unmounts and mounts again SHALL NOT act on a signal it already consumed. A signal whose consumer cannot act yet because no workspaces are loaded SHALL NOT be cleared by that attempt. Once workspaces are loaded, a jump to an index with no workspace SHALL be cleared without acting. A press made while the sidebar is collapsed SHALL act once, at the press. A new-session press (and a project pick from the workspace picker) while the sidebar is collapsed SHALL expand the sidebar, show the name input and set the focus zone to the sidebar in the same step, so the input holds the keyboard and the app agrees. The input and its text SHALL survive a collapse and expand until the user submits or cancels.

#### Scenario: Re-expanding the sidebar does not open the folder picker
- **GIVEN** the user pressed `leader shift+w` earlier in the run and the folder picker opened
- **WHEN** the user collapses and re-expands the sidebar with `leader shift+b`
- **THEN** the workspace folder picker does not open

#### Scenario: Re-expanding the sidebar does not repeat a jump
- **GIVEN** the user jumped to a project with `Ctrl+Shift+1` and then focused the terminal
- **WHEN** the user collapses and re-expands the sidebar
- **THEN** the focus stays in the terminal

#### Scenario: A jump past the last workspace is dropped
- **GIVEN** three workspaces are loaded
- **WHEN** the user presses `Ctrl+Shift+5`, then adds two workspaces and collapses and re-expands the sidebar
- **THEN** no jump happens

#### Scenario: A press while collapsed acts once on expand
- **GIVEN** the sidebar is collapsed
- **WHEN** the user presses `leader shift+w`, then re-expands the sidebar twice
- **THEN** the folder picker opens once

#### Scenario: A new press still fires
- **GIVEN** the add-workspace signal was consumed once
- **WHEN** the user presses `leader shift+w` again
- **THEN** the folder picker opens

#### Scenario: A new-session press while collapsed expands the sidebar and focuses the input
- **GIVEN** the sidebar is collapsed and one workspace is loaded
- **WHEN** the user presses `leader shift+n`
- **THEN** the sidebar expands, the new-session name input is shown and focused, the focus zone is the sidebar, and `Escape` closes the input as in the expanded sidebar

#### Scenario: Picking a project while collapsed expands the sidebar and focuses the input
- **GIVEN** the sidebar is collapsed and two workspaces are loaded
- **WHEN** the user presses `leader shift+n` and picks a project in the picker
- **THEN** the sidebar expands, the new-session name input of that project is shown and focused, and the focus zone is the sidebar

### Requirement: Keys yielded to the agent reach the PTY
When `keyboard_ownership` is `"agent"` and the event target is inside the terminal or quake zone, the dispatcher SHALL yield an app-scope key to the agent CLI: it SHALL mark the event, stop scanning the registry, and leave the event unprevented. The terminal SHALL send a marked key to the PTY, even when the combination is on its list of keys it leaves to Nergal. Keys that are not marked SHALL keep the current terminal behavior.

#### Scenario: Ctrl+B in agent mode reaches Claude Code
- **GIVEN** `keyboard_ownership` is `"agent"` and the focus is in the terminal
- **WHEN** the user presses `Ctrl+B`
- **THEN** the PTY receives `Ctrl+B` and the sidebar does not toggle

#### Scenario: Ctrl+B in nergal mode toggles the sidebar
- **GIVEN** `keyboard_ownership` is `"nergal"` and the focus is in the terminal
- **WHEN** the user presses `Ctrl+B`
- **THEN** the sidebar toggles and the PTY does not receive the key

#### Scenario: A target outside every zone is not yielded
- **GIVEN** `keyboard_ownership` is `"agent"`, the stored focus zone is `terminal`, and DOM focus is on `<body>`
- **WHEN** the user presses `Ctrl+B`
- **THEN** the sidebar toggles

#### Scenario: The event target decides the zone
- **GIVEN** `keyboard_ownership` is `"agent"`, the stored focus zone is `terminal`, and the event target is inside the right panel
- **WHEN** the user presses `Ctrl+W`
- **THEN** the key is not yielded and the active panel tab closes

### Requirement: Focus right panel shortcut
The system SHALL provide the rebindable action `focus-panel` ("Focus Right Panel") bound to `Ctrl+{` (`event.code` `Quote`, Ctrl only). The action SHALL act only when the right panel is visible to the user and DOM focus is not already inside it. It SHALL then set `focusZoneAtom` to `"panel"` and move focus to the panel zone's focus target. Otherwise it SHALL change nothing. It SHALL NOT open the panel or change the focused pane.

#### Scenario: Focus the panel from the terminal
- **GIVEN** three panes hold `s1`, `s2` and `s3`, pane 2 is focused, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` is `"panel"`, the panel zone's focus target receives DOM focus, and pane 2 stays the focused pane

#### Scenario: Focus the panel from the sidebar
- **GIVEN** the sidebar zone has focus and the right panel is open
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` is `"panel"`

#### Scenario: Closed panel is not opened
- **GIVEN** the terminal zone has focus and the right panel is closed
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` stays `"terminal"`, no element receives focus, and `expandRightPanelAtom`, `toggleRightPanelAtom` and `activePanelViewAtom` keep their values

#### Scenario: Panel covered by terminal fullscreen
- **GIVEN** the right panel is open, `terminalFullscreenAtom` is true, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` stays `"terminal"` and no element receives focus

#### Scenario: Panel covered by a Zen or full view
- **GIVEN** the right panel is open and one of `zenModeAtom.open`, `conflictsZenOpenAtom` or a non-null `prZenAtom` holds, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` stays `"terminal"` and no element receives focus

#### Scenario: Already in the panel zone
- **GIVEN** the right panel is open and DOM focus is inside the panel zone
- **WHEN** the user presses `Ctrl+{`
- **THEN** no element receives focus and no `data-nav-selected` attribute changes

#### Scenario: Focus inside the annotations drawer
- **GIVEN** the right panel is open and DOM focus is inside the plan/spec annotations drawer, which sits outside the panel zone element
- **WHEN** the user presses `Ctrl+{`
- **THEN** no element receives focus and `focusZoneAtom` keeps its value

#### Scenario: Stale panel zone with focus outside every zone
- **GIVEN** the right panel is open, `focusZoneAtom` is `"panel"`, and DOM focus is outside every focus zone
- **WHEN** the user presses `Ctrl+{`
- **THEN** the panel zone's focus target receives DOM focus

#### Scenario: Keymap parses the token
- **WHEN** the keymap parses `ctrl+{`
- **THEN** it yields `ctrl: true`, `shift: false`, `alt: false` and code `Quote`
- **AND** capturing Ctrl plus the Quote key records `ctrl+{`

#### Scenario: Rebind in Settings
- **WHEN** the user rebinds `focus-panel` to `ctrl+shift+j` in Settings, Keymap
- **THEN** `validateCombo` accepts `ctrl+shift+j` for `focus-panel`
- **AND** the resolved registry entry for `focus-panel` has keys `ctrl+shift+j`

#### Scenario: No duplicate binding
- **WHEN** the registry is scanned for equal code and modifier combos
- **THEN** `focus-panel` shares its combo with no other action

### Requirement: Every shortcut action is classified for agent control

Every action in the shortcut registry (`src/stores/shortcuts.ts`) SHALL have exactly one row in the agent control classification table (`ui.action`), and the coverage ledger SHALL cover it. A row SHALL state whether the action is runnable by an agent, and whether it is destructive. A developer who adds, renames or removes a shortcut action SHALL update the table in the same change. A test SHALL fail when the registry and the table differ, and SHALL print the missing or extra id with the remediation `Fix: add a row to ctl/commands/ui_actions.rs and an entry to ctl/coverage.rs`. This requirement adds no keybinding and changes no key.

#### Scenario: New shortcut without a row

- **GIVEN** a developer adds the action `open-foo` to the shortcut registry
- **WHEN** the test suite runs
- **THEN** the classification test SHALL fail and name `open-foo`

#### Scenario: Removed shortcut leaves a row

- **GIVEN** a developer removes the action `rename-branch` from the registry
- **WHEN** the test suite runs
- **THEN** the classification test SHALL fail and name `rename-branch` as extra

#### Scenario: Palette-only action is classified too

- **GIVEN** the key-less action `provider-status-claude`
- **WHEN** the test suite runs
- **THEN** it SHALL have a row, and it SHALL be runnable and not destructive

### Requirement: One keymap validator serves the editor and agent control

The Settings keymap editor and the ctl command `keymap.set` SHALL validate a binding with the same function. The function SHALL keep returning `{ok:true}` for a valid binding, and an invalid one SHALL carry a kind (`invalid`, `reserved`, `collision`) and, for a collision, the id of the action that holds the keys, so a caller can name it. The locked check SHALL stay with the caller (the editor hides Rebind, the ctl handler checks the locked ids). The editor SHALL show the same messages as before and its existing tests SHALL pass unchanged. A binding that the editor refuses SHALL be refused by `keymap.set`, and the reverse.

#### Scenario: Editor and command agree on a collision

- **GIVEN** `focus-worktree-gate` uses `leader g`
- **WHEN** the editor records `leader g` for `open-files`, and separately an agent runs `nergal ctl keymap.set action=open-files keys="leader g"`
- **THEN** both SHALL be refused, and the message of each SHALL name `focus-worktree-gate`

#### Scenario: Editor and command agree on a bare global key

- **WHEN** the editor records a plain `g` as a global shortcut, and separately an agent runs `nergal ctl keymap.set action=open-git keys=g`
- **THEN** both SHALL be refused as invalid

#### Scenario: Locked shortcut

- **WHEN** an agent runs `nergal ctl keymap.set action=session-3 keys=ctrl+alt+y`
- **THEN** the call SHALL be refused as locked and the editor SHALL show no Rebind button for `session-3`

#### Scenario: A binding equal to the default removes the override

- **GIVEN** `open-git` has an override
- **WHEN** the editor or `keymap.set` records the default keys of `open-git`
- **THEN** `keymap_overrides` SHALL no longer hold `open-git`

### Requirement: In-terminal search shortcut
The registry entry `terminal-find` SHALL be bound to the global `Ctrl+Shift+F`, matched by `event.code` `KeyF`, in every focus zone and in both ownership modes. The handler SHALL open the find bar over a terminal: the quake shell when the quake zone holds focus, otherwise the terminal of the focused center pane. When focus is outside a terminal, the handler SHALL first move focus to that terminal (zone `terminal`), then open the bar with its input focused. With no live terminal to search, the handler SHALL do nothing. The binding SHALL be rebindable like other global entries. The Files panel entry `open-files` SHALL move to `leader Shift+F`, and no other registry entry SHALL use either combo.

#### Scenario: Open the find bar from the terminal zone
- **GIVEN** the terminal zone holds focus with a live agent terminal
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** a find bar SHALL appear over that terminal with its input focused

#### Scenario: Open the find bar from another zone
- **GIVEN** the right panel holds focus and the focused pane has a live terminal
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** the focus zone SHALL become `terminal`
- **AND** the find bar SHALL open over the focused pane's terminal

#### Scenario: Open the find bar in the quake shell
- **GIVEN** the quake overlay is open with a shell and the quake zone holds focus
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** the find bar SHALL appear over the quake shell, not over the center terminal

#### Scenario: No terminal, no effect
- **GIVEN** the focused pane has no live terminal
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** nothing SHALL open and no error SHALL show

#### Scenario: No collision
- **WHEN** the registry loads
- **THEN** `Ctrl+Shift+F` SHALL map to exactly one entry, `terminal-find`
- **AND** `leader Shift+F` SHALL map to exactly one entry, `open-files`
