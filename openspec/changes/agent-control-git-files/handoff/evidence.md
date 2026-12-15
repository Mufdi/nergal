# Evidence: agent-control-git-files

## Baseline

Branch HEAD before this change: `cfdb83d0` (FRI-688 code done). cargo 3374 passed / 6 ignored, vitest 2333 passed, clippy, fmt and tsc clean.

## Red (2026-12-14)

- Rust: 33 test or support files plus the additive `ctl/fake_host.rs` and the `ctl/registry_tests.rs` subset check (rulings in `agent-control-foundation/handoff/evidence.md`). TS: `src/lib/ctl/domainRefresh.test.ts`, `src/lib/ctl/annotationRefresh.test.ts`, `src/stores/planDecided.test.ts`, `src/lib/ctl/handlersSessionRemoved.test.ts`, plus `session.removed` in the foundation's `handlers.test.ts`.
- `cargo test --lib`: 3387 passed, 233 failed, 6 ignored. Every failure is in a module this change adds (31 modules); no earlier test fails. 11 new tests pass against the stubs because they assert a refusal or a no-op.
- `pnpm test`: 2339 passed, 15 failed, all new. `tsc --noEmit`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- `work-gates.sh cfdb83d0 agent-control-git-files`: 2. Red locks PASS (36 files), 6a PASS, 6c PASS, 6d PASS, B5 security reviewer REQUIRED. 6b WARN: 50 `#[allow(dead_code)]` on the signature-only stubs; the Builder removes every one of them as it implements the stubs.

### Notes for the Builder (from the Red writers)

- `applyPlanDecided` lives in `src/stores/planReady.ts` next to `applyPlanReady`, not in `hooks.ts`, so the test imports a light module.
- `RefreshAction` is `{kind:"git"|"tasks"|"plans", sessionId}`, `{kind:"annotations", scope:"plan"|"spec", sessionId, cleared}` or `{kind:"branches", workspaceId}`; the `annotations` domain yields one plan and one spec action.
- The spec says `session.transcript session_id=../x` returns `invalid_args`; the implementation notes imply `unknown_session` for an unknown Nergal id. The test follows the spec; reconcile in the code, not in the test.
- Result shapes the tests assume (`git.diff` → `diff_text`, `plan.get` → `pending_review`, search → `entries`/`counts`) follow the spec where it names them; where a locked test conflicts with the spec, stop and report.
- Not written in Red: the local TCP 401 credential-prompt cases of 1.8 and 2.1, `transcript_core`, the 3 MiB "Large diff is cut" case, the "only the plan content changed" variant of 7.6, and the 7.1 cases for the review slot cleared on release, replacement and claim. Task 0.2 stays open until the 7.1 run exists.
