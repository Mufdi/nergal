## ADDED Requirements

### Requirement: An agent may resolve gate requests through ctl

While agent control is on, an agent MAY approve or deny a pending worktree or resume request with `worktree.approve` and `worktree.deny` of the `agent-control` capability. This refines "Mandatory human gate, structurally un-bypassable": the gate stays the only place where a request leaves `pending` (`take_pending` claims it atomically), and a `ctl` approval uses the same approval core as the gate button, with the same re-checks (`agent_spawned_worktrees.enabled`, liveness of a resume target). `worktree.approve` is always destructive, so with free mode off it needs the user's click on a dialog. A request SHALL NOT be approved by the session that created it: the call SHALL return `self_approval` and leave the request pending. A request approved this way SHALL notify its requester with the same `approved` outcome and SHALL appear in the activity log with the approving caller. With agent control off, `worktree.approve` and `worktree.deny` SHALL be refused with `agent_control_disabled` and the gate button SHALL stay the only approval entry point.

#### Scenario: Approval through ctl reuses the core

- **GIVEN** agent control is on, `agent_spawned_worktrees.enabled` is on, and session `A` has pending request `R1`
- **WHEN** session `B` runs `worktree.approve request_id=R1` and the user clicks "Allow"
- **THEN** the ledger status of `R1` SHALL be `approved` with the new session id, and session `A` SHALL receive the approved outcome

#### Scenario: Feature switch still halts approval

- **GIVEN** agent control is on, `agent_spawned_worktrees.enabled` was turned off while `R1` was pending
- **WHEN** an agent runs `worktree.approve request_id=R1` in free mode
- **THEN** the error reason SHALL be `failed` with the text `feature disabled before approval`, and the status of `R1` SHALL be `failed`

#### Scenario: Agent control off keeps the gate human

- **GIVEN** agent control is off and request `R1` is pending
- **WHEN** an agent runs `worktree.approve request_id=R1`
- **THEN** the error reason SHALL be `agent_control_disabled` and `R1` SHALL stay pending

#### Scenario: A requester cannot approve itself

- **GIVEN** session `A` created pending request `R2`
- **WHEN** `A` runs `worktree.approve request_id=R2`
- **THEN** the error reason SHALL be `self_approval` and `R2` SHALL stay pending

#### Scenario: Deny through ctl

- **GIVEN** agent control is on and request `R3` is pending
- **WHEN** an agent runs `worktree.deny request_id=R3`
- **THEN** the status of `R3` SHALL be `denied` and its requester SHALL receive the denied outcome
