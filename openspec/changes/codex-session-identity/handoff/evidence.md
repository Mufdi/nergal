# Evidence: codex-session-identity (FRI-632)

## Plan review

- Root cause: Codex 0.172 shared `codex app-server` daemon hosts hooks and MCP servers with the first session's environment (analysis in the project work folder `codex-messaging`).
- iprev (opus, risk critical): R1 REVISE (1 critical: wake into the shell), R2 REVISE (2 high; convergence rule on the fresh-session wake mechanism → user invariant: never paste before a session's first completed turn), R3 REVISE (1 high: stale turn flag → turn owner = foreground process group), R4 REVISE (mediums), R5 APPROVED (4 lows fixed). Reviews in `handoff/iprev/`.

## Baseline

Pending (B2).
