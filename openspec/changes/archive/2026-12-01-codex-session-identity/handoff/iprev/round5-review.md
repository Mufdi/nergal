## Round 5 review: codex-session-identity

All seven round-4 items are fixed. The remaining defects are all low and can be fixed during the build without another plan round.

**Round-4 status, checked against the code:**
- **Item 1 (escaped forger):** fixed. With no live session in the walk, only a `SessionEnd` for a non-live session passes. Events without a session id are already dropped at `S/hooks/server.rs:969-975`. The new rule removes nothing that works today.
- **Item 2 (Windows):** fixed. Windows records a turn marker without a group.
- **Item 3 (turn owner read after the ack):** fixed. The read now happens during the walk, before the ack. `Stop` and `Notification` hooks are synchronous, so the agent is still in the foreground at that moment.
- **Item 4 (terminal-mode reason):** fixed.
- **Item 5 (OSC 7501 anchor):** fixed. `apply_program_reports` (`S/pty.rs:188-232`) sees the previous status through `StatusChange`, so "Working to Done or Idle" can be implemented there.
- **Item 6 (unlimited probes):** fixed.
- **Item 7 (ack timeout):** fixed. The hook server spawns one task per connection (`S/hooks/server.rs:370`), so a slow event cannot delay another connection's ack.

**New findings:**

1. **Low. On macOS, a hook never records a turn owner.**
   - The foreground read and the pgid check exist only inside the walk. D3 runs the walk only on Linux. The ancestor pgids come from `/proc`.
   - The marker without a group is limited to targets without process groups (Windows). macOS has process groups, so neither path covers it.
   - Effect: Codex on macOS never wakes, even with `--no-daemon`. That platform has no OSC 7501 path for Codex.
   - It is not a regression: the shared daemon already breaks Codex wakes there today. But the fix does not reach that platform.
   - Claude Code on macOS still wakes through the OSC 7501 setter.
   - **Fix.** On macOS, record the foreground group from the hook without the ancestor check. This matches the cooperative identity kept there. Alternatively, use the marker. Add the macOS case to the task 6.1 table.

2. **Low. Two scenarios sit under the wrong requirement.**
   - "The shell's group never becomes the turn owner" and "A first idle report is not a turn" are nested under "Relayed context is non-authoritative".
   - On archive they would merge into the relayed-label requirement.
   - **Fix.** Move both under "No wake before the first completed turn".

3. **Low. The spec table and task 6.1 disagree.**
   - The spec scenario "Every readiness state is covered" lists turn owners "none, group A" only.
   - Task 6.1 adds "completed marker without group" and its non-unix rule.
   - **Fix.** Add the marker case to the spec scenario so the spec states the rule the test pins.

4. **Low. The rescan control message has no defined ack.**
   - G4 says every CLI path that writes to the hook socket waits for the ack. That includes `send_rescan_agents` (`S/hooks/cli.rs:13-23`).
   - D3 defines the ack only for hook events. Control lines go through `process_control_message` (`S/hooks/server.rs:387-390`).
   - If the server does not ack control lines, each rescan waits the full 250 ms.
   - **Fix.** Either the server acks control lines, or `send_rescan_agents` does not wait. Say which in G4.

No new critical, high or medium defects. The identity binding, the fail-closed rules, the turn-owner tie and the Windows path now hold against the scenarios raised in rounds 1 to 4.

VERDICT: APPROVED
