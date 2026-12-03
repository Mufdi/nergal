## Context

The center area holds a `PaneLayout` of panes. Every pane today is a session pane. `sessionId: null` means "empty pane", and only the start state has one. The quake overlay already runs plain shells through `spawn_aux_shell`, but its shells belong to a session and render in the quake region.

FRI-644 adds a shell pane: a pane that hosts a plain shell in `~`. The user settled these points on 2026-12-02. The right panel keeps the last session. The pane model gets a distinct marker. The Rust side reuses the quake shell path. `Alt+}` needs a real Alt key.

## Goals / Non-Goals

**Goals:**
- Open, focus, navigate and close a shell pane with the existing pane tools.
- Keep every session flow (sidebar, `Ctrl+Tab`, soft close, delete, undo) correct when a shell pane exists.
- Keep all pane-model logic in pure helpers that vitest covers without jsdom.
- Change no Rust code.

**Non-Goals:**
- Saving or restoring shell panes, or giving them a name, a cwd picker or a database row.
- A shell pane in the quake overlay, or a shell that survives a pane close.
- The pane label itself. FRI-643 owns the legend. This change only sets the shell label.
- Frozen platforms. The key handling stays Linux-first and adds no new `cfg` seam.

## Decisions

### D1. Pane marker: optional `shellId`, `sessionId` stays `null`

A shell pane is `{ id, sessionId: null, shellId, size }`. The helper `isShellPane(pane)` reads `shellId`.

- Alternative: `kind: "session" | "shell"` on every pane. It is explicit, but it changes every `Pane` literal in code and tests, and `kind` and `shellId` can disagree.
- Alternative: reuse `sessionId` with a `shell:` prefix. It leaks into every session lookup, and `paneIndexOf` and the persistence code would treat the prefix as a session.
- Chosen: the optional field. Existing literals stay valid. `serializeLayout` already skips `sessionId === null`, so shell panes drop out of the saved layout twice over, and the explicit `isShellPane` check keeps that true if the rule changes.

### D2. The right panel follows the last session pane

`PaneLayout` gets an optional `lastSessionPaneId`. Each pure helper that returns a layout with a focused session pane stores that pane id. `focusedSessionId(layout)` returns the focused session. With a shell pane focused it returns the session of `lastSessionPaneId`. When that pane is gone, it falls back to the nearest session pane on the left, then on the right.

- Alternative: a separate `panelSessionAtom` that only readers of the right panel use. It splits "active session" in two meanings. About 64 files read `activeSessionIdAtom` (facts file section C), and every one would need a decision about which atom it wants.
- Alternative: `activeSessionIdAtom` returns `null` with a shell focused. The right panel would flip to the empty state each time the user peeks at the shell, and the quake overlay would refuse to open.
- Chosen: keep one atom and make it stable. All readers keep working. The quake overlay opens for the last session with no extra code.
- Trade-off: `activeSessionIdAtom` is no longer "the session of the focused pane" when a shell is focused. The modified requirement states this.

The memory stores a pane id, not a session id. This way an empty session pane stays a valid "last" pane, and replacing its session does not break the link.

### D3. Writers target the last session pane

`activateSession(layout, id)` with a shell pane focused acts on the last session pane. A session already in a pane gets focus. Any other session replaces the session of the last session pane, and that pane gets focus. The shell pane never changes.

- Alternative: the write is a no-op while a shell is focused. A sidebar click would do nothing, which looks broken.
- Alternative: open the session in a new pane beside the shell. It needs a capacity argument that `activeSessionIdAtom` writers do not have, and it grows the layout on every click.
- Chosen: replace in the last session pane, like a click with that pane focused. It is the same behavior as today, only redirected.
- `Ctrl+Tab` follows from this rule. `tabAfterFocused` reads `focusedSessionId`, so it cycles from the last session pane and the activation moves focus there. The shell pane is never a target.

### D4. The layout always keeps one session pane

`closePane` refuses to close the last session pane. `removeSessions` keeps the first removed pane as an empty session pane when no session pane would survive. The fill rules of `openPaneBeside` and `reopenPaneAt` change from "the layout is one empty pane" to "the only session pane is empty".

- Alternative: allow a layout of shell panes only. Every helper then needs a "no session pane" branch, `activeSessionIdAtom` has no anchor, and the start state is unreachable.
- Chosen: the invariant. A lone shell pane cannot exist, so the existing one-pane code paths stay unchanged. This also answers the open risk 5 of the facts file: a shell exit never meets a last pane, because a shell pane implies a session pane.
- Trade-off: the user cannot close the last session pane to leave only a shell. This matches today's rule that the last pane does not close.

### D5. Shell key space `free::<shellId>`

The shell terminal id is `free::<uuid>`. The spawn call passes `sessionId: "free"` and `shellId: <uuid>`. Rust composes `free::<uuid>` in `aux_term_id` (pty.rs:1970). Verified on the Rust side:

- `find_session("free")` returns `None` and the code allows it (pty.rs:2001-2004). `refuse_launch(None, None)` passes.
- The command writes `session_ptys` and `aux_shells["free"]` only. It writes no database row and sends no hook event.
- `kill_aux_shell("free", id)` removes both entries (pty.rs:2126-2155).
- The foreground probes skip ids that contain `::` (pty.rs:655, 665).

So no Rust change and no Rust test are needed. A pure TS module owns the key, parse and match logic. The key never collides with a session id, because session ids are UUIDs.

- Alternative: a new `spawn_plain_shell` command. It duplicates the cwd and reaping code for no gain, and it adds a second path that needs the same exit handling.
- Alternative: one synthetic `sessionId` per shell. It scatters one-item `aux_shells` entries and gains nothing.

### D6. Teardown runs on every layout change

Closing a pane happens through `closePane`, `closeFocusedPane`, `moveSessionToTabAction` and the exit event. A close that only calls `kill_aux_shell` in one handler would leak a PTY on the other paths. `commitLayout` therefore compares the shell ids of the previous and next layout (`removedShellIds`) and calls a registered disposer for each removed id. The disposer calls `kill_aux_shell` and `dropShellEntry`.

- Alternative: each close action disposes its own shell. Four call sites, and a new close path would forget it.
- Alternative: a React effect in `TerminalPane` cleanup. The cleanup also runs on unmount for reasons that are not a close (fullscreen remount, HMR), so it could kill a live shell.
- Chosen: the disposer is registered by `TerminalManager`, like `setCenterFocusListener`. The registry lives in `src/stores/shellDisposal.ts` (`setShellDisposer`, `disposeShells`), not in `shellPanes.ts`, because `panes.ts` importing the listener module pulled `listen` and the shortcuts store into existing store tests. `shellPanes.ts` re-exports the registry and owns the `shell:exited` listener. Unit tests inject a spy, and `panes.ts` never imports the DOM service.

### D7. Exit closes the pane, and quake ignores shell panes

A new listener on `shell:exited` parses `free::<id>`. It closes the pane through the same store action, so D6 disposes the shell once. The quake listener (quake.ts:165) gets an early return for `free::` ids. Without it, `removeShell("free", ...)` calls `persistShells("free")` and writes quake config for a session that does not exist.

### D8. Key match: real Alt, own helper

`isOpenShellPaneKey(e)` is a pure function: `altKey && !ctrlKey && !metaKey && (e.key === "}" || (shiftKey && code === "BracketRight"))`. AltGr on Linux sets neither `altKey` nor `ctrlKey`, so a plain `}` fails. A layout that reports AltGr as Ctrl+Alt fails on `!ctrlKey`. It runs before the registry loop like Ctrl+} (useKeyboardShortcuts.ts:308-317), and is skipped when `overrides["open-shell-pane"]` exists. The registry entry `alt+}` is unparseable by design, as for `toggle-quake`.

- Alternative: match `e.key === "}"` alone, as Ctrl+} does for its AltGr case. It hijacks every AltGr-typed `}` in the terminal and in text fields.

### D9. Close shortcuts close the focused shell pane

`leader w` and `Ctrl+W` outside the panel zone close the active session. With a shell focused, the active session is the last session pane, which the user is not looking at. Both handlers instead close the focused shell pane, which kills its shell through D6, but only when `focusZoneAtom` is `"terminal"`. From the sidebar or another zone they keep closing the active session, so a stray `Ctrl+W` there never kills a shell the user is not looking at. This mirrors the quake overlay, where Ctrl+W closes the quake tab. The close is mode-independent like the quake override (`docs/shortcuts.md` § Mode-independent exceptions): `Ctrl+W` is app-scope, so the dispatcher skips the `keyboard_ownership: "agent"` yield when a shell pane is focused in the terminal zone (`closesShellPane` in `shouldYieldToAgent`), and the readline delete-word stays reachable through `leader .`. The D4 invariant holds, because a shell pane is never the last session pane.

- Alternative: a no-op on a shell pane. It is safe, but the key does nothing visible.
- Alternative: close the last session. It would close a session the user is not looking at.

### D10. Pane counts: capacity counts all panes, session flows count session panes

Capacity (`paneCapacity`, `measurePaneCapacity`) counts every pane, because a shell pane takes room. Every other consumer of "more than one pane" means "more than one session in panes". A pure helper `sessionPaneCount(layout)` counts non-shell panes, and these consumers behave as if shell panes did not exist:

| Consumer | Today | Decision |
|---|---|---|
| Right panel collapse key (`collapseCarry`, `panesCollapseKey`, Workspace.tsx:91) | counts all panes | `sessionPaneCount`, so the key does not change when a shell opens or closes and no carry is needed for shells |
| `paneTabMarker` | index based, null below 2 panes | null below 2 session panes |
| Move to tab menu item (`SessionMenu`, `SessionRow` pass `paneCount`) | shown with `paneCount >= 2` | pass `sessionPaneCount`, so `[s1, shell]` hides it |
| `moveSessionToTabAction` | returns false below 2 panes | guard on `sessionPaneCount < 2` |
| Git cleanup `hadMultiplePanes` (git.ts) | `paneCountAtom >= 2` | `sessionPaneCount >= 2`, so `[s1, shell]` switches to the next session like one pane |
| Soft close `wasMultiPane` and its undo (sessionTabs.ts) | `panes.length >= 2` | `sessionPaneCount >= 2`, so undo with one session pane re-activates the session in the empty pane |
| `paneSlotOf` (pendingDeletes.ts) | null below 2 panes | null below 2 session panes |
| Layout preset (`Workspace.tsx` `paneCount` for `shouldApplyPreset`) | `paneCount` atom | `sessionPaneCount`, so the preset applies on a session switch |
| `nextSessionTab` and `prevSessionTab` multi-pane branch | `paneCountAtom >= 2` | unchanged: the pane branch already skips shell panes through `lastSessionPaneIndex` |

- Without the collapse-key row, the preset override (a per-session map) and the user's gestures (the shared panes key) would disagree with a shell open.
- Alternative: leave the consumers on `panes.length` and special-case shells in the menu only. Each of the four findings would stay a latent bug.
- Chosen: one helper, one table. A later consumer that counts panes picks the helper by this rule.

### D11. Helpers that rebuild the layout keep `lastSessionPaneId`

`openPaneBeside`, `reopenPaneAt` and the empty branch of `removeSessions` build a new layout object. Each now spreads the previous layout first, so `lastSessionPaneId` survives. Focus follows one rule: `openPaneBeside` and `reopenPaneAt` with `focus` true focus the filled or new pane. `reopenPaneAt` with `focus` false leaves `focusedIndex` on the same pane object, so a focused shell stays focused. Otherwise an undo with a shell focused would make the right panel jump to the nearest left session.

### D12. `removeSessions` keeps its result unless a shell survives

When no session pane survives and no shell pane exists, `removeSessions` returns exactly what it returns today (a new pane id, `closedPane` true for the multi-pane case). The "keep the first removed pane as empty" rule applies only when a shell pane survives. When the focused pane was a removed pane, focus moves to the kept empty pane. Otherwise `focusedIndex` follows the focused pane. Existing tests stay green.

### D13. Close shortcuts on a shell pane, and their risk

`Ctrl+W` is "delete word" in readline. In a shell pane it closes the pane and kills the shell, with no undo. This follows the quake override. `keyboard_ownership` defaults to `"nergal"` (config.ts:29), so the app wins over the PTY outside agent mode. `leader .` still passes a key through to the terminal. The walk covers the surprise, and docs/patterns.md section 1 documents it.

### D14. Writers to the agent with a shell focused

`sendTemplate` (command palette) and `sendToAgent` (vault search) write to the active session, which is the last session pane. They then call `focusActive()`, which focuses the shell. The text lands in the session the right panel shows, which is the accepted reading of "writers target the last session pane". The walk covers it once.

### D15. Refocus after closing a focused shell pane

`dropShellEntry` removes the focused textarea from the DOM, and the zone stays `terminal`, so nothing refocuses. After a close of the focused shell pane (exit, `Ctrl+W`, `leader w`) with the terminal zone focused, the close handler calls `terminalService.focusActive()`, like `closeFocusedPane` does (shortcuts.ts:364).

### D16. A close during the spawn

`showShellInPane` takes the pane key before the spawn ends. After `await showTerminal(...)` in `showShellInPane`, where the entry already exists and the drop works, if no `paneKeys` value equals the shell key any more, the code calls `kill_aux_shell` and `dropShellEntry`. A pure helper `isShellAssigned(assignedKeys, shellId)` decides, so a test can cover it.

### D17. The start-state check ignores shell panes

`isStartState` counts session panes only: one session pane with no session and no tabs. A shell opened before the layout restore keeps the start state true, so the restore still runs and the saved layout is not overwritten. `restoredLayout` keeps the shell panes at the end, so the restore does not kill them.

## Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Spawning: Alt+} and room for a pane
    Closed --> Closed: Alt+} and no room (toast)
    Spawning --> Running: spawn_aux_shell ok (cwd ~)
    Running --> Closed: leader u, Ctrl+W, leader w
    Running --> Closed: shell:exited (user typed exit)
    Closed --> [*]
    note right of Closed
        Every exit from Running goes through commitLayout.
        It calls kill_aux_shell and dropShellEntry once per removed shellId.
    end note
```

```mermaid
sequenceDiagram
    participant U as User
    participant K as Key handler
    participant S as panes store
    participant T as TerminalPane
    participant R as Rust pty
    U->>K: Alt+}
    K->>S: openShellPaneAction(shellId, capacity)
    S-->>U: no-room toast, or layout with shell pane
    T->>R: spawn_aux_shell(free, shellId, shellCwd ~)
    R-->>T: terminal id free::shellId
    U->>T: types exit
    R-->>S: shell:exited (free::shellId)
    S->>S: close pane, commitLayout
    S->>R: kill_aux_shell(free, shellId)
```

## Risks / Trade-offs

- [A spawn failure leaves an empty shell pane] → On failure the pane shows the standard terminal-failure toast. The user closes it with `leader u`. The walk checks the success path only.
- [`activeSessionIdAtom` meaning shifts with a shell focused] → The modified requirement and tests cover the readers that matter: right panel, quake, `Ctrl+Tab`, sidebar.
- [Orphan shell processes at app quit] → Shell PTYs sit in `session_ptys` like quake shells. They share the existing reaping contract. The walk includes one quit-and-check step.
- [`Alt+Shift+BracketRight` fallback also fires on the `+ * ~` key of Latin American layouts] → Kept deliberately, the same pattern as the `Ctrl+}` quake fallback: US layouts type `}` through Shift+BracketRight and need it. The impact is a harmless extra way to open a shell pane.
- [AltGr layouts] → The matcher test pins the four key cases. The walk includes one press of a plain `}` on a Latin American layout.
- [Single-pane class string and fullscreen] → A shell pane makes the layout multi-pane, so the single-pane frame rules never apply to it. Fullscreen shows the focused pane only, and a shell pane can be that pane.
- [Pending delete and soft close with a shell present] → `paneSlotOf` and `reopenPaneAt` work by index. The fill rule from D4 covers `[empty, shell]`.

## Open Questions

- The `Shell` label depends on the FRI-643 helper. The label task applies only after that branch merges.

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- Old 9.15, closing a shell pane immediately after `Alt+}` while the shell spawns, with no orphan shell process left: race outside daily use. Closing a shell pane kills its shell once (test `leader u closes the focused shell pane and kills the shell once` in `panesShell.test.ts`).
