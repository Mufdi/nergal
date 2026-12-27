# Build evidence: retire-session-log-moc (FRI-788)

Base: 46439713.

## Results

- `cargo clippy --all-targets -- -D warnings`: pass.
- `cargo fmt --check`: pass.
- `cargo test`, full suite: 5276 passed, 0 failed, 7 ignored. No load-sensitive report.
- `tsc --noEmit`: pass.
- vitest, 3 shards: 421 files, 3384 tests passed.
- `openspec validate`: see the last line of this file.

## work-gates.sh 46439713 retire-session-log-moc

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | cargo audit: 0 vulnerabilities, 12 warnings. `Cargo.lock` does not change. |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical. Not run by the Builder, together with gate 4. |
| 2. Red locks | PASS | 16 locked files, 0 edited by a later change |

## scenario-trace.py retire-session-log-moc

41/77 scenarios named by a test. tasks.md groups 5.1 and 7 map each of the other 36 to an existing test, a guard, a walk step or "code untouched". No test was added to silence the trace.

## Deviations

- The lead removed a redundant defaults spread from the locked `obsidian_columns_tests.rs`, because clippy rejects it, and locked the file again.
- The comment on `obsidian_pre_bootstrap` is removed. It described the deleted dialog.
- After the adversarial review the command `obsidian_pre_bootstrap` and the prefill in Settings are gone, and only an active workspace shares its vault. Full suite again: 5273 Rust, 3385 vitest, clippy, fmt and tsc pass.

## Sweep (plan step 5)

The remaining matches are the retired values in the override-file test of `obsidian/config.rs` and words that contain "mock".

## `release_session_caches` callers

The SessionEnd arm in `hooks/server.rs` and the PTY end of file in `pty.rs`.

## Donor lookup

`inherit_vault_config` reads rows with `get_obsidian_config` only. It calls neither `resolve` nor `resolve_with`.

## Walk (8.3 and 8.4)

Installed build, isolated profile, 2026-12-26. The seeded vault and the marker keep their hashes and no file is new. No snapshot toast shows. The worktree and the shells are gone, and the fake docker log holds one `compose stop`. Settings shows no log, MOC or backlinks control. Adding a workspace opens no dialog, and before any save its Settings shows the shared vault; its quick capture note starts empty. Quick capture appends in the workspace that has it set.

## openspec validate

Change 'retire-session-log-moc' is valid
⚠ [WARNING] agent-adapter/spec.md: ADDED "A failed launch leaves no launch state and keeps the prompt": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
⚠ [WARNING] agent-control/spec.md: ADDED "Obsidian commands for vault notes": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
⚠ [WARNING] obsidian-project-bootstrap/spec.md: ADDED "A new workspace shares the vault": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
⚠ [WARNING] obsidian-project-bootstrap/spec.md: MODIFIED "Index note template": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
⚠ [WARNING] obsidian-vault-config/spec.md: MODIFIED "Per-workspace channel registry with global override": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
