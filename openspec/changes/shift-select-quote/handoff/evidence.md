# Evidence: shift-select-quote (Builder, Green)

## Commands and output

`pnpm vitest run src/components/terminal`

```
Test Files  64 passed (64)
     Tests  596 passed (596)
```

`pnpm vitest run` (full)

```
Test Files  435 passed (435)
     Tests  3497 passed (3497)
```

It prints a happy-dom `NotSupportedError` for an iframe in `ArtifactsPanel.test.tsx`; the run is green.

`npx tsc --noEmit`: exit 0.

`pnpm build`: `built in 6.09s`, exit 0 (the `INEFFECTIVE_DYNAMIC_IMPORT` notices are about imports this change does not add).

`wtcargo.sh edit-3 clippy --all-targets -- -D warnings`

```
Finished `dev` profile [unoptimized] target(s) in 1m 53s
CLIPPY-OK-796
```

`wtcargo.sh edit-3 full-test`

```
test result: ok. 5385 passed; 0 failed; 8 ignored; 0 measured; 0 filtered out; finished in 492.91s
agent_foundation_migration: ok. 1 passed
agent_foundation_cost: ok. 1 passed
nergal (bin): ok. 2 passed
```

`rtk proxy cargo fmt --check`: exit 0.

`openspec validate shift-select-quote`: valid.

The frontend commands ran before the last Rust edit (`#[cfg(test)]` in `pty.rs`), which touches no frontend file.

## Deviations

- `terminal_paste_inner` keeps its signature and is now `#[cfg(test)]`: its only non-test caller was `terminal_paste`, which calls `paste_user_text` with the flag, so clippy rejected it as dead code.
- Gesture documented in `docs/patterns.md` section 15.2. `docs/shortcuts.md` covers keybindings only and was not changed.
- `ctl/coverage.rs` is unchanged: `terminal_paste` stays `NotAgentFacing`.

## Not done

Tasks 6.3 to 6.5 are manual checks in the running app.
