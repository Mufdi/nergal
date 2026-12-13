## ADDED Requirements

### Requirement: Agent control decides a plan review through the same FIFO

`plan.approve` and `plan.reject` SHALL call the same core as the Tauri command `submit_plan_decision`: the save of a dirty plan, the atomic claim of the registered FIFO, the decision payload (`{"approved":true}`, or `{"approved":false,"message":<deny text>}` with the `YOUR PLAN WAS NOT APPROVED.` preamble) and the bounded write. The caller SHALL NOT supply the FIFO path: the core SHALL read the registration of the session. A review that was released or answered SHALL return `no_pending_review`. The read of the registration SHALL NOT consume it. The plan manager entry written by the plan-review hook SHALL be keyed by the Nergal session id (the key of the FIFO registration and of the `plan:ready` payload), so the panel's `get_plan` and `save_plan` and the ctl plan commands read and write the same plan.

#### Scenario: Panel and ctl see one plan

- **GIVEN** a plan review stored by the hook for Nergal session `N1` whose Claude Code session id is `C1`
- **WHEN** the panel calls `save_plan` with `N1` and then `plan.get session_id=N1` runs
- **THEN** `plan.get` SHALL return the saved content, and the entry SHALL NOT exist under `C1`

#### Scenario: The FIFO path comes from the registration

- **GIVEN** session `S1` registered FIFO `F` and session `S2` registered FIFO `G`
- **WHEN** `plan.reject session_id=S1 feedback="x"` runs
- **THEN** `F` SHALL receive the decision and `G` SHALL receive nothing

#### Scenario: Peek does not consume

- **GIVEN** a registered FIFO for `S1`
- **WHEN** `plan.get session_id=S1` reports `pending_review: true`
- **THEN** a later `plan.approve` SHALL still find the registration

#### Scenario: Deny text matches the panel

- **WHEN** `plan.reject feedback="F1"` and the panel Revise with feedback `F1` both write
- **THEN** the two payloads SHALL be byte-equal

#### Scenario: Released review

- **GIVEN** the registration was released by `Stop`
- **WHEN** `plan.approve` runs
- **THEN** the error reason SHALL be `no_pending_review` and no FIFO SHALL be opened
