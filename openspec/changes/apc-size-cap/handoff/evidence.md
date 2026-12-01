# Evidence: apc-size-cap (FRI-629)

## Groups 1-4 (Green)

- Builder (sonnet) implemented `ApcGuard::guard` per the state table (`Ground`, `Esc`, `InApc { kept }`, `Dropping`), returning `Cow::Borrowed` until the first changed byte. Session wiring and the throughput test switch were already in the Red commit; only `apc_guard.rs` changed (`6a80073`). The 2 locked Red files are unchanged.
- Verify: `cargo test` 1649 passed / 5 ignored; `cargo clippy --all-targets -D warnings` clean; `cargo fmt --check` clean.
- 4.4: the diff touches no TypeScript; `npx tsc --noEmit` on the same frontend tree (main checkout) is clean. This worktree has no `node_modules`.
- 4.5 throughput (`cargo test --release ... --ignored`, 64 MiB mixed output): key reader + guard 3.565 s, key reader only 3.382 s (1.054x, inside the 10 % margin), no key reader 4.113 s (run-to-run noise, single run).
- 4.6: `apc_guard.rs` has no OS-specific code (no OS `cfg`, no `std::os`, no `libc`).
- 3.1: the delta requirement was split in three (body cap, APC opening recognition, same bytes to both parsers) to clear the openspec length warning. Behavior is unchanged. `openspec validate` is valid with no warning.
- Gates: 6a, 6b, 6c, 6d PASS; Red locks PASS. One added comment, a WHY.
- Open: manual checks 4.7 and 4.8 (walk).

## Review fixes

- Nit 1 (`apc_guard.rs`): in `Ground` the guard now jumps to the next ESC with `iter().position` (`memchr` is not a direct dependency, so none was added) and copies the skipped slice when output is owned. Behavior is unchanged: the 19 existing guard tests and the 9 session guard tests stay green.
- Nit 3: new `apc_guard_diff_tests.rs` (the locked `apc_guard_tests.rs` is untouched), wired from `apc_guard.rs`. 20 000 streams of at most ~50 random bytes plus bursts `ESC` + opener + body, from a fixed xorshift seed, over an alphabet with ESC, `_`, `P`, `]`, `X`, `^`, `[`, `\`, CAN, SUB, BEL, `0x7f`, `0x80-0x9f`, `0xa0-0xff` minus `0xc2-0xf4`, and printable bytes. Cap 8, random read splits, `ESC \` appended. Asserts: every guarded APC payload is at most the cap, output equals input when the raw oracle dispatches no payload over the cap, and non-APC events are identical between raw and guarded runs ignoring CAN executes. It also asserts at least 50 streams exercised the cut. Passes in 0.17 s in debug. A first draft whose alphabet included the UTF-8 lead bytes failed on the documented swallowed-ESC divergence, which confirms the exclusion matters.
- Nit 2, throughput (`cargo test --release --lib advance_bytes_over_64_mib -- --ignored --nocapture`, shared cargo target dir, three runs, each the best of two inside the test; the test order is fixed and cannot be edited). The machine was loaded (load average ~6 on 8 cores, other `rustc` jobs running), and the no-key-reader baseline came out slower than the key-reader run in every run:

| Run | Key reader + guard | Key reader only | No key reader | Guard / reader-only |
|---|---|---|---|---|
| 1 | 5.070 s | 3.967 s | 5.042 s | 1.278 |
| 2 | 5.011 s | 4.659 s | 5.041 s | 1.076 |
| 3 | 4.490 s | 4.066 s | 5.202 s | 1.104 |

  Median ratio 1.104. This is still above the 10 % margin and the noise (the baseline varies by 25 % and ranks above the heavier configurations) makes it inconclusive, not a pass or a fail. An alternating-order measurement would need an edit of the locked throughput test file, which was not allowed; rerun on an idle machine before trusting the 10 % claim. Runs 1 and 3 failed the test's own 1.10 assertion, run 2 passed.

## Throughput rerun (integration branch, no other cargo jobs)

`cargo test --release --lib advance_bytes_over_64_mib -- --ignored --nocapture`, shared cargo target dir, three runs, after the Ground fast path:

| Run | Key reader + guard | Key reader only | No key reader | Guard / reader-only |
|---|---|---|---|---|
| 1 | 3.156 s | 3.143 s | 3.723 s | 1.004 |
| 2 | 3.166 s | 3.116 s | 3.703 s | 1.016 |
| 3 | 3.225 s | 3.222 s | 3.733 s | 1.001 |

Median ratio 1.004, inside the 10 % margin; the test's own assertions passed in all three runs. The earlier 1.104 median came from a loaded machine.

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
