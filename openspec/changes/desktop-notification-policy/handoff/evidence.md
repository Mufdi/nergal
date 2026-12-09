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
