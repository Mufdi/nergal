# Evidence: agent-control-foundation

## Locked-test rulings

- 2026-12-13, `src-tauri/src/lib_ctl_tests.rs` `ctl_respond_takes_the_calling_webview`: the source scan matched its own file, because the test contains the literal `fn ctl_respond(`. Whether it passed depended on the directory-walk order, which differs between filesystems. Ruling: the scan skips `*_tests.rs` files. The assertion is unchanged. The file was re-locked in `.red-tests`.
- 2026-12-13, `session.tabs` reply shape: the locked Rust tests require `{"session_ids":[...]}`. The frontend handler in `src/lib/ctl/handlers.ts` was aligned to that shape. It is not a locked file.
- 2026-12-13, FRI-688 adds commands and MCP tools, so five FRI-687 locks pinned counts that had to grow. `src-tauri/src/ctl/bridge_tests.rs` builds `ConfirmPrompt` as a struct literal and gained the new `details` field. `src-tauri/src/mcp/ctl_dispatch_tests.rs` `the_tool_list_is_unchanged` asserts 17 tools (`ctl` and `ctl_help` added). `src-tauri/src/ctl/registry_tests.rs` `PUBLIC_NAMES` lists the 56 public commands. `src-tauri/src/ctl/execute_tests.rs` compares the help list with the public registry count, which `PUBLIC_NAMES` pins. `src/lib/ctl/handlers.test.ts` lists the 36 frontend commands and mocks `listen` and `generateId`, because `handlers.ts` now imports `shortcuts.ts`. All five files were re-locked.
- 2026-12-14, FRI-689 Red, `src/lib/ctl/handlers.test.ts`: the `EXPECTED` list of frontend commands gains `"session.removed"`, the internal command FRI-689 adds to `frontend-commands.json` and `handlers.ts` (FRI-689 implementation.md, "One internal frontend command"). Ruling: accepted, additive only; no existing entry or assertion changed. Re-locked in `.red-tests`.
- 2026-12-16, FRI-700 build, `src/lib/ctl/handlers.test.ts`: the `EXPECTED` list of frontend commands gains the nine FRI-700 names (`keymap.list`, `keymap.set`, `keymap.reset`, `keymap.reset-all`, `theme.custom-create`, `theme.custom-update`, `theme.custom-delete`, `notification.history`, `notification.clear`; agent-control-integrations implementation.md section 3). Ruling: accepted, additive only; no existing entry or assertion changed. Re-locked in `.red-tests` here and in agent-control-integrations.
- 2026-12-14, FRI-689 Red, `src-tauri/src/ctl/registry_tests.rs`: FRI-689 task 1.2 replaces the exact `PUBLIC_NAMES` equality of the help test by a subset check (renamed `help_lists_the_first_command_set`), because the help now also lists the 74 FRI-689 commands; `ctl/registry_git_files_tests.rs` asserts those names are present and unique. Ruling: accepted as named by the plan; no other assertion changed. Re-locked.
- 2026-12-14, FRI-689 Red, `src-tauri/src/ctl/fake_host.rs`: +60 lines, additive only (scripted `open_branch_session` and `cleanup_merged_session` with their setters and call recorders for the two new `CtlHost` methods). Ruling: accepted; no existing behavior changed. Re-locked.
- 2026-12-14, FRI-688 security review round 2, nit SN1 (free mode is read again after the precheck): the test must change the switch while the precheck waits on the window, so `src-tauri/src/ctl/fake_host.rs` gained `on_frontend_call`, a hook run on each scripted frontend call. The change is additive and no existing assertion moved. The file was re-locked.
- 2026-12-17, walk finding (Claude checklist on the installed deb): the Undo toast of a ctl `session.delete` / `workspace.delete` never showed, because sileo gives every toast without an id the slot `sileo-default` and the Agent activity toast replaced it in place. Fixed in c6692814: agent toasts use the id `agent-activity`. vitest 2636/0, tsc clean.
- 2026-12-17, walk nit: agent toast titles showed as `Agent Refused: Agent-Control.set` because sileo's title CSS is `text-transform: capitalize`. `Toast.literalTitle` passes `styles.title: "normal-case!"` and every agent activity toast sets it. Tests in `toast.test.ts` and `agentActivity.test.ts`; vitest 2641/0.

## Re-lock (2026-12-19)

`auto_approve_tests.rs` and `worktree_sessions_build_tests.rs` re-locked: the agent-control-sessions-layout verify fix (Revision 4) adds `PendingWorktreeRequest.settings_cwd`, so their struct literals gained `settings_cwd: None` (only change).

## Walk fix: Ctrl+Enter on confirmations (2026-12-20, design Revision 1, tasks group 15)

- Red f3af5b80 (test-writer, sonnet). Build on the main thread. Full check: `cargo clippy --all-targets -- -D warnings` clean (only the pre-existing manifest warning `unused_dependencies` for `pulldown-cmark`); `cargo test --lib` 4817 passed, 0 failed, 6 ignored; `cargo test --test '*'` ok (1 + 1); `cargo test --doc` ok; `rtk proxy cargo fmt --check` clean; `npx tsc --noEmit` clean; `npx vitest run` 2648 passed.
- Gate 6d WARN and the B5 row name lines and paths from earlier rounds of the branch diff since 42ecd6e0 (already reviewed); this round touches no config path and no security path.
- Re-lock (ruling): `src-tauri/src/ctl/schema_tests.rs`, `src-tauri/src/ctl/registry_tests.rs`, `src-tauri/src/ctl/authorize_tests.rs`, `src-tauri/src/mcp/ctl_dispatch_tests.rs` and `src/lib/ctl/activityToast.test.ts` were edited by later builds on this branch (FRI-689, FRI-696, the toast literal-title nit), each ruled in its own change's evidence; their FRI-687 hashes were stale. Re-locked here; this round does not touch them.

`work-gates.sh 42ecd6e0 agent-control-foundation`:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | WARN | 1 line(s) naming ~/.config or ~/.ssh: describe the location instead, or justify in evidence.md |
| B5. Security reviewer | REQUIRED | risk_tier critical;paths: src-tauri/src/ctl/commands/session.rs src-tauri/src/ctl/security_round3_tests.rs src-tauri/src/ctl/sessions_layout_support.rs src-tauri/src/mcp/worktree_sessions.rs src-tauri/src/mcp/worktree_sessions_build_tests.rs  — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 35 locked file(s) unchanged |


## Walk fix 2 (2026-12-20): Enter does nothing on external-input confirmations (Revision 2)

User ruling in the re-check: Enter must not deny; Esc denies, Ctrl+Enter allows. The agent-control scenario "Ctrl+Enter allows and Enter alone does not" already required the dialog to stay open after Enter, so the round-1 code (Enter cancels) did not match it.

- Red e4c64af9 (test-writer): 4 tests of src/lib/confirm.test.ts fail by assertion (expected "none", received "cancel"); re-locked.
- Build: confirmKeyAction returns "none" for plain Enter when enterConfirms is false; the "cancel" branch is gone, so the return type is "confirm" | "none" and ConfirmHost resolves only a confirm; Cancel drops its enter chip; docs/patterns.md updated.
- Checks: npx tsc --noEmit clean; pnpm test 300 files, 2648 passed. Rust untouched (17.1 stands from the earlier round).
- Comment audit: only rewritten doc comments that carry the reason; no machine paths in added lines.
- Gates (work-gates.sh 42ecd6e0 agent-control-foundation):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | WARN | 1 line(s) naming ~/.config or ~/.ssh: describe the location instead, or justify in evidence.md |
| B5. Security reviewer | REQUIRED | risk_tier critical;paths: src-tauri/src/ctl/commands/session.rs src-tauri/src/ctl/security_round3_tests.rs src-tauri/src/ctl/sessions_layout_support.rs src-tauri/src/mcp/worktree_sessions.rs src-tauri/src/mcp/worktree_sessions_build_tests.rs  — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 35 locked file(s) unchanged |

```
6d operator config paths:

6d WARN and B5 REQUIRED come from earlier rounds of the branch diff (rulings above). No reviewer round: a one-branch change in a pure function covered by locked tests, plus a chip removal; the re-check on the installed app covers the rest.

## Frontend review and walk fixes (2026-12-21)

Red f2d733c6 (failed by assertion first), build on top. Checks: tsc clean; pnpm test 300 files, 2659 passed; cargo clippy --all-targets -D warnings clean (known pulldown-cmark manifest warning only); cargo test --lib 4830 passed, 0 failed, 6 ignored; --test and --doc ok; rtk proxy cargo fmt --check clean; openspec validate valid. `work gates f2d733c6 agent-control-foundation`: 6a, 6b, 6c, 6d PASS; 2 PASS (locks unchanged).

## Walk fix round 2 (2026-12-21)

Red c5dd7585 (failed by assertion first; test-writer report: 16 failing across the four changes), build on top. Checks: tsc clean; pnpm test 307 files, 2705 passed; no Rust touched. Gates (base 67d163f7):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 37 locked file(s) unchanged |

Verify round 3 (reviews/verify-walkfix2-1221.md in the work folder, FAIL, 3 Important): Red d0345beb (`agentActivityCopyKey.test.ts`, `urlInputHosts.test.ts`, failed by assertion first), fixes on top. VER3-1 ConfirmHost refocuses the content on every queued dialog (DOM focus, no component test infra: checked on the installed app). VER3-2/VER3-4 normalizer checks full dotted quads and strips userinfo and a trailing dot. VER3-3 `docs/shortcuts.md` declares the browser `Ctrl+Tab` shadow. VER3-5/6 `activityCopyKey` ignores repeats, modifiers and editable targets. VER3-8 one `PANEL_BUTTON_TYPES` list keys a `Record` of button metadata. VER3-9 label "Shell pane" fixed; keyboard reach accepted (every TopBar button shares that markup; `Alt+}` opens it). VER3-7 accepted: with the find bar open, Esc either closes the search (input focused) or returns (terminal focused). Checks: tsc clean, pnpm test 309 files 2725 passed; gates (base ee38aec3) all PASS, B5 REQUIRED by risk tier (verify covers it).

## Walk fix round 3 (2026-12-21): Red
- Red: `src/lib/browser/dialogFocus.test.ts` 5 FAIL (hold once, no re-hold on queue advance, restore after true hold, restore after an early close, hold again after close), 4 pass by construction (nothing happens); `src/components/ui/confirmBodyClass.test.ts` 2 FAIL (focus: ring tokens, no focus-visible), 1 pass (layout tokens).
- Build: `createDialogFocus` (hold once per queue, hand back via requestPageFocus when the hold reported page focus, also after an early close), wired in ConfirmHost; body class `focus:ring-2 focus:ring-inset focus:ring-ring`. Full check green (cargo 4836, vitest 2737, tsc, clippy, fmt). Locks intact.
- Verify VW3-3 Red: `dialogFocusOrder.test.ts` FAIL (hold called 2 times before the first hand-back settled).
- VW3-3 fix: holds chain after the previous hand-back; ConfirmHost hands back through `browser_webview_release_page_focus`. Full check green (vitest 2738).

## Walk fix round 3 re-checks (2026-12-21, deb of 3d2a4b8a, xdotool authorized by the user)
- 18.6 PASS: dialog opens with no body ring under theme v4 Brutalist Verde Neon (ring #39ff14); Agent activity rows show the copy button on the selected row and the hints bar (move, page, copy); top bar button "Agent activity (Ctrl+Space Shift+A)" shown with agent control on.
- F1 PASS three ways: docked page with a non-intersecting dialog (Tab count stayed 0, Esc denied, typing after close reached the page); floating page hidden by the dialog (a key pressed during the dialog did not reach the page, typing after close did); click outside the dialog denied it and later typing did not reach the page.
- D5 FAIL (after Tab): no ring on the body; Tab+Space and Tab Tab+Space did not activate Deny. Root cause: the global capture-phase Tab router in `src/hooks/useKeyboardShortcuts.ts:148-182` consumes Tab outside the terminal, quake, text inputs and the worktree gate, so Tab never moves focus inside the confirmation dialog. The round-2 `:focus-visible` diagnosis was wrong; the `focus:` change stays (harmless, correct for WebKitGTK).
- D2 nit: the copied row of a call with empty args reads `... · help · {} · ok`; the spec leaves args out when empty.

Walk fix round 4 (design Revision 5, tasks group 20): Red e608dd1d (`src/hooks/tabRoute.test.ts`, `src/stores/agentActivityArgs.test.ts`, failed by assertion first, locked), build b71931f8, nit f0c22700. Checks: tsc clean; pnpm test 314 files, 2747 passed; openspec validate valid. `work gates e608dd1d agent-control-foundation`: 6a, 6b, 6c, 6d PASS; 2 PASS (43 locks unchanged); 5 SKIP; B5 REQUIRED by risk tier, covered by verify round 4 (reviews/verify-walkfix4-1221.md in the work folder, PASS): VER4-2 fixed f0c22700, VER4-1 rejected (focus never rests on a footer button without a click). Rust untouched in this round.

Re-check of round 4 on the installed deb of b71931f8 (theme v4 Brutalist Verde Neón, ring #39FF14; keys through xdotool on the active window): the dialog opens with no ring on the body; one Tab shows the green inset ring on the body; a second Tab and a Shift+Tab keep focus on the body, the footer buttons never take focus; Escape denies (`confirmation_denied`). With the browser docked on a test page on 127.0.0.1:5173 and its input focused: the dialog takes Tab (the page's Tab counter stays 0), Escape denies, and typing after it reaches the page input. Agent activity: Enter on the `layout.get` row copies `... · layout.get · ok`, with no `{}`. Tasks 19.5 and 20.4 checked.

Re-check of the frontend-review fixes (tasks group 21) on the installed deb of 44bf22c5: after one Tab the green inset ring on the confirmation body keeps a gap around the text, and the body text stays aligned with the dialog title; Escape denies (`confirmation_denied`). The Agent activity footer reads `PgUp` `PgDn` page. Tasks 21.1-21.4 checked.

Close checks 2026-12-21, task 12.4: rows with time, caller, command, args summary and result chip, newest first, seen on the installed deb in the round-4 re-check, the 18.6 re-check and the user's walk row D2 (PASS). The loading state lasts milliseconds on a local DB, so it was checked by reading `AgentActivityPanel.tsx`: with no entries yet and `loading` true it renders the region loader `ProgressBar` with "Loading agent activity…", which is the project's loading-indicator pattern for a region (inline PulseDots is for inline spots). The task text said PulseDots; corrected to the region loader.

Close gates 2026-12-21 (HEAD 76ad82b6, after the batch-wide comment audit): `cargo clippy --all-targets -- -D warnings` clean (only the pre-existing unused `pulldown-cmark` notice), `cargo test` 4840 passed / 0 failed / 6 ignored, `cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm test` 315 files, 2749 tests passed; `openspec validate` valid for all 12 batch changes. Comment audit over the whole batch diff: 44 WHAT comment lines removed in 25 files (76ad82b6, comment-only); 6 WHAT-leaning lines in locked test files kept (locks untouched). Path scan of the diff and change dirs: no real machine path (only placeholder paths such as `/home/u/proj` in deep-link scenarios and protected-root names in policy prose). Voseo sweep: 0 hits. Locks: 273/273 hashes match.

## Close checks 2026-12-21 (Claude, installed deb12 then deb13 at 99d27477)

- 12.7 PASS: Settings -> MCP with agent control off shows Free mode dimmed and disabled, caption "Available only while agent control is on"; turned back on through the dialog.
- 22.5 G PASS: `session.close` closed the tab and raised the "Session closed" toast; its Undo key (Ctrl+Shift+T) brought the tab back; `session.open` on the closed session asked (stored launch options run without approval prompts), and after Allow the session resumed in continue mode with its earlier turns.
- Close-check finding: with the terminal fullscreen, the confirmation (and every dialog at `z-50`) stayed hidden under the fullscreen layer (`z-[60]`) until the call timed out. Fixed in design Revision 6 / tasks 23: Red 3b223701, fix 99d27477 (`z-[48]`). 23.3 PASS on deb13: with fullscreen on, `ui.action id=ship-session` showed its dialog over the terminal, Escape denied it (`confirmation_denied`) and `layout.get` still reported `fullscreen: true`.
- 22.5 rows A-F, H, I: covered by the earlier walks and checklists (mapping in the work folder, mapping-close-1221); row G: see above. 12.7: see above.
