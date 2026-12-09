# Evidence — soft-close-reopen-keeps-session (FRI-669)

- Found in the FRI-658 walk (2026-12-08): a session reopened from the sidebar within the 5 s soft-close window lost its terminal; no agent process remained. Cause: only Undo cancelled the finalize timer, so `finalizeSessionCloseAction` destroyed the session the user had reopened.
- iprev round 1 (claude, opus default): REVISE. Accepted: close-reopen-close left two pending closes; the pending close lingered until finalize, so reopen-last spent itself on an open session and the toast stayed; the comment described the wrong cause (the reopened session reuses its PTY); real open paths in tests; scripted invariants. Fixed in the plan (spec, tasks 1.3–1.4) before the build. Round 2 not run: the remaining items were applied verbatim and are covered by the Red tests below.
- User decision (2026-12-08): no Ctrl+Z binding (SIGTSTP in the terminal, undo in editors); the toast button names the reopen-tab binding.
- Red (test-writer, sonnet): `src/stores/sessionTabsReopen.test.ts` (5 tests, 2 red: finalize destroyed a reopened session) and `src/stores/sessionTabsReopenEager.test.ts` (15 tests, 10 red: eager drop, real open paths, reopen-last, close replacement, toast label, two scripted invariants). fast-check is not a dependency, so the invariant runs as 6 scripted interleavings. Locked in `.red-tests`.
- Builder (orchestrator, main thread, S): finalize skips a session open in a tab or a pane; a store subscription on `sessionTabIdsAtom` and `paneLayoutAtom` drops the pending close of a reopened session (timer, toast); a repeated soft close replaces the pending close and dismisses its toast; the toast button reads `Undo (<binding>)` from `keymap_overrides["reopen-tab"]` or the shared default `REOPEN_TAB_DEFAULT_KEYS`. Importing `shortcuts.ts` from `sessionTabs.ts` was rejected: its module side effects (terminal listeners) break the store tests.
- Checked: `removeSessions` always takes the closed session out of its pane (one pane → empty), so the subscription cannot keep a closed session alive.
- Gates: `pnpm test` 1571 passed; `npx tsc --noEmit` clean; `work-gates.sh`: 6a/6b/6c/6d PASS, 2 locks unchanged, deps SKIP. Backend untouched.

## Adversarial review (code-reviewer, sonnet, 2026-12-08)

No important findings: no closed session leaks its PTY, no open session is destroyed; Jotai flushes listeners after the outermost set, so the subscription never runs mid-action. Five nits, all fixed:
1. An empty-string override showed "Undo ()": `||` instead of `??`.
2. A chord override showed "LEADER N": chords render as `Leader <keys>`.
3. The button advertised the binding, but in the panel zone it only reopened panel tabs: it now restores the session when no panel tab is waiting (spec scenario added; pinned by `src/stores/reopenLastTabPanelZone.test.ts`).
4. The explicit "replaced toast" dismissal in `softCloseSessionAction` was unreachable (the subscription already dropped it): removed; the pending filter stays.
5. The module-level subscriptions leaked under Vite HMR: unsubscribed in `import.meta.hot.dispose`.
- Walk (2026-12-08, installed `.deb` from `1e138962`): D1 tab reopen, D2 pane reopen, D3 Undo label and Ctrl+Shift+T all PASS.
