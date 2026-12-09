# Evidence — desktop-notification-policy (FRI-672)

- iprev opus R1: 14 findings (2 high) applied before Red (handoff/iprev-r1-review.md).
- Red (sonnet test-writer): notificationPolicy.test.ts (27), config_notification_level_tests.rs, notify_policy_tests.rs, commands/config_level_tests.rs.
- Builder (sonnet). Deviation: `Config` gets a container-level `#[serde(default)]` so a config with missing fields keeps its other values instead of failing the parse (the locked level test deserializes `{}`).
- Ruling: rustfmt on locked tests. The three Rust test files were written unformatted; `cargo fmt --check` (CI) failed on them. Formatted with rustfmt only, re-locked. Same ruling as FRI-658.
- Incident: a `cargo fmt --check` run through the rtk hook rewrote locked files; the Builder restored them byte-exact (sha256 matched the original lock). Use `rtk proxy cargo fmt --check`.
- Full suites on this tree: cargo test 2418 passed; tsc clean; vitest 154 files / 1629 tests passed.
- Review (adversarial, sonnet): 3 Important (config round-trip in `set_notification_level`, `send_tracker` using `Config::load`, `NotificationLevel` failing on null/number) + 8 nits; all fixed. Red for them: config_notification_level_review_tests.rs, commands/config_level_review_tests.rs, notificationsRuntime.test.ts.
- After fixes: clippy clean; `cargo fmt --check` clean; cargo test 2426 passed; tsc clean; vitest 1633 passed; work gates all PASS (Red locks 7/7).
- Walk pending (tasks 4.4-4.6).

## Walk revision 1 (2026-12-09) — Red locks

Ruling: walk feedback changed the contract (Revision 1 in design.md). The test-writer added new Red tests and edited only the locked assertions that contradict the new contract (crossSessionPanel.test.ts rowLabel now lists every participant with the active session last; crossSessionBlink.test.ts timings 4 s → 10 s). Locks re-hashed with `git hash-object`.

## Walk revision 1 (2026-12-09) — build, gates, review

- Builder (sonnet): `npx tsc --noEmit` clean; `pnpm test` 171 files / 1780 tests passed; `pnpm build` OK.
- Ruling: `src/stores/leader.test.ts` "does not enter raw mode when Ctrl is held with period" flipped: it contradicted the new lean Red test (Ctrl held from the leader press). The leader-cancel check still runs first, so a leader rebound to `Ctrl+.` still cancels.
- Review (sonnet, code-reviewer): 1 medium (font load probe was empty text, so a unicode-range face never loaded), 4 low (stale metrics on atlas rebuild, picker cursor off-screen + unclamped index, glow overlay painted over row content, test-only `listen` stub in production code), 2 nits (G picker focus return; comments OK). All fixed: PUA probe `` + logged catch; remeasure before rebuilding the atlas; scrollIntoView + clamp; `isolate` row + `-z-10` overlay; stub moved to `src/test/setup.ts` (vitest setupFiles), `src/lib/tauri.ts` reverted; panel root refocused when the G picker is cancelled.
- After fixes: tsc clean, 1780 tests passed, gates PASS, locks unchanged.
