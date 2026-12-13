## ADDED Requirements

### Requirement: Agent control decides a plan review through the same FIFO

`plan.approve` and `plan.reject` SHALL call the same core as the Tauri command `submit_plan_decision`: the save of a dirty plan, then the atomic claim of the registered FIFO, the decision payload (`{"approved":true}`, or `{"approved":false,"message":<deny text>}` with the `YOUR PLAN WAS NOT APPROVED.` preamble) and the bounded write. The caller SHALL NOT supply the FIFO path: the core SHALL read the registration of the session, and a ctl decision SHALL claim exactly the registration its dialog showed. A review that was released or answered SHALL return `no_pending_review`. The read of the registration SHALL NOT consume it. The plan manager entry written by the plan-review hook SHALL be keyed by the Nergal session id (the key of the FIFO registration and of the `plan:ready` payload), and the plan under review SHALL be stored in a slot that only the hook writes, so the plan list's `load_plan` and the ctl `plan.load` do not replace it.

#### Scenario: The FIFO path comes from the registration

- **GIVEN** session `S1` registered FIFO `F` and session `S2` registered FIFO `G`
- **WHEN** `plan.reject session_id=S1 feedback="x"` runs
- **THEN** `F` SHALL receive the decision and `G` SHALL receive nothing

#### Scenario: Peek does not consume

- **GIVEN** a registered FIFO for `S1`
- **WHEN** `plan.get session_id=S1` reports `pending_review: true`
- **THEN** a later `plan.approve` SHALL still find the registration

#### Scenario: Deny text matches the panel

- **WHEN** `plan.reject feedback="F1"` from an in-process test caller without a label and the panel Revise with feedback `F1` both write
- **THEN** the two payloads SHALL be byte-equal apart from the agent label prefix that only the ctl path adds

#### Scenario: Released review

- **GIVEN** the registration was released by `Stop`
- **WHEN** `plan.approve` runs
- **THEN** the error reason SHALL be `no_pending_review` and no FIFO SHALL be opened

#### Scenario: Ctl sees the plan the hook stored

- **GIVEN** a plan review stored by the hook for Nergal session `N1` whose Claude Code session id is `C1`
- **WHEN** an agent runs `plan.save session_id=N1 content="# X"` and then `plan.get session_id=N1`
- **THEN** `plan.get` SHALL return `# X`, and no entry SHALL exist under `C1`

#### Scenario: Loading another plan keeps the review plan

- **GIVEN** the hook stored plan A for review under `N1`
- **WHEN** `load_plan` for `N1` loads plan B
- **THEN** the review of `N1` SHALL still address plan A
