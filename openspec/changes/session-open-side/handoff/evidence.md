# Evidence

## Baseline

FRI-639 merged branch, 2026-12-01: vitest 1164 green, tsc clean, build green, clippy clean, cargo test 2055 green.

## Red

Test files (no existing test file edited; the cases live in new files):

| Task | File | Tests | Red | Green |
|---|---|---|---|---|
| 1.1, 5.1 | `src/lib/sessionOpenIntent.test.ts` | 17 | 10 | 7 |
| 2.1, 4.1, 6.1, 7.1 | `src/stores/sessionPlacement.test.ts` | 10 | 8 | 2 |

Full run: 1191 tests, 18 failed (all assertions on missing behavior against neutral stubs), 1173 passed. `tsc --noEmit` clean.
The 9 green new tests pass against the stubs by construction (neutral values equal the expected ones: plain placement, fullscreen owner, no-op move on a session in no pane or on the only pane).
Walk-only: menu focus order, DOM wiring, modal keys, TopBar trigger (tasks 9.3 to 9.6, 9.8).

## UI brief

Surface: a small navigational menu (session actions) on sidebar rows and TopBar tabs, following the existing house surface (`border-border bg-card`, `text-[11px]` rows, `bg-secondary` highlight), no new tokens or typography. Primitive built on Base UI menu and context-menu, same file structure as `select.tsx`. Platform: keyboard nav and focus return come from Base UI; the focus order after close is explicit (sidebar: row first, then the action; TopBar: terminal). Anti-slop: no decoration, a muted `Ctrl+click` hint on `Open beside` only. Visual check against `docs/design.md` §7.5 stays a walk item (task 3.1).

## Build

- `rtk proxy npx vitest run`: 107 files, 1191 tests passed (the 18 red tests are green).
- `npx tsc --noEmit`: clean. `pnpm build`: built.
- `work-gates.sh main session-open-side`: 5 SKIP (no manifest change), 6a-6d PASS, 2 PASS (2 locked files unchanged).
- Comment audit on the diff: no added comments in tracked-file diff; the two in `SessionMenu.tsx` (new file) state a WHY.
- Rust untouched; clippy and cargo test not run (task 9.1 left open).

## Review fixes

- `rtk proxy npx vitest run`: 109 files, 1206 tests passed (locked review tests green).
- `npx tsc --noEmit`: clean. `pnpm build`: built.
- `work-gates.sh main session-open-side`: 5 SKIP, 6a-6d PASS, 2 PASS (4 locked files unchanged).
- Rust (task 9.1): `cargo clippy --all-targets -- -D warnings` finished clean; `cargo test`: 2055 passed, 0 failed.
- Comment audit on `git diff -U0 250dbf69`: added comments are WHY-only (menu guard in `useKeyboardShortcuts.ts`, Enter guard and `selectRow` in the sidebar, contextmenu stop in `dropdown-menu.tsx`); the `TabMenuShell` doc comment moved with its function, text unchanged.

## Rulings

- 2026-12-02 (walk 3, user decision): the hover `Session actions` button is removed and replaced by a direct `Open beside` / `Move to tab` hover button. No locked test encoded the removed button (no test references `Session actions`), so none was updated. Task 9.11 is closed as superseded by 8d.3. Only `SessionRow.tsx` carried the button; the TopBar tab has the right-click menu only.

## Walk 3 Red

`src/lib/sessionQuickAction.test.ts` (new, locked in `.red-tests`): 19 tests, 12 failed, 7 passed (the 7 expect null and pass against the signature-only stub). Tail:

```
 FAIL  ... > agrees with the sidebar context menu for { inPane: true, paneCount: 3, completed: true }
AssertionError: expected null to be 'move-to-tab' // Object.is equality
 Test Files  1 failed (1)
      Tests  12 failed | 7 passed (19)
```

`tsc --noEmit` clean with the stub `sessionQuickAction` (returns null).

## Walk 3 Build

```
pnpm test: Test Files 125 passed (125), Tests 1340 passed (1340)
tsc --noEmit: No errors found
pnpm build: built in 7.74s
work-gates (6a placeholders, 6b bar weakening, 6c secrets, 6d local paths, 2 red locks): all PASS, 5 locked files unchanged
```
