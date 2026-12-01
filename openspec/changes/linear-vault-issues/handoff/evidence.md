## Red (tasks 1.1, 2.1, 3.1)

### Targeted APIs (the Builder implements exactly these)

Rust, module `crate::linear::vault_notes` (`src-tauri/src/linear/vault_notes.rs`, `pub mod vault_notes;` in `linear/mod.rs`):
- `parse_note(text: &str) -> Option<VaultNote>`; `VaultNote { id: String, title: String, project: Option<String>, linear_status: Option<String>, linear_status_type: Option<String>, linear_priority: Option<String>, milestone: Option<String>, estimate: Option<f64>, labels: Vec<String>, assignee: Option<String>, promoted_to: Option<String> (empty value = None), body: String, frontmatter_len: usize }`
- `is_editable(note: &VaultNote) -> bool`
- `content_hash(text: &str) -> String` (sha256 lowercase hex)
- `list_notes(vault_root: &Path) -> Vec<VaultIssueView>`; `VaultIssueView { id, title, project_dir: String, project: Option<String>, linear_status: Option<String>, linear_status_type: Option<String>, labels: Vec<String>, hash: String, .. }`, serde camelCase, no body field
- `write_body(vault_root: &Path, project_dir: &str, id: &str, new_body: &str, expected_hash: &str) -> anyhow::Result<()>`; error text contains "The note changed on disk. Reopen it to edit." (hash mismatch) or "This note is read-only." (not editable)
- `refuse_if_live(id: &str, live_identifiers: &HashSet<String>) -> anyhow::Result<()>`; the command builds the set from mirror rows with `stale = 0`
- `VaultListing { pub vault_configured: bool, pub workspace_id: String, pub issues: Vec<VaultIssueView> }` (serde camelCase) with `VaultListing::no_vault(workspace_id: &str) -> VaultListing`

TypeScript:
- `@/stores/linear`: `VaultIssueView` (`id, title, projectDir, project?, linearStatus?, linearStatusType?, linearPriority?, milestone?, estimate?, labels: string[], assignee?, promotedTo?, hash`), `VaultRow` (`source: "vault"`, `id`, `title`, `vault: VaultIssueView`, `stateName?`, `stateType?`, `groupKey`, `groupLabel`), `linearShowVaultAtom` (config `linear_show_vault`, default false, persists `save_config {linear_show_vault}`), `linearVaultIssuesAtom: VaultIssueView[]`, `linearVaultConfiguredAtom: boolean`, `linearVaultDetailAtom: {workspaceId, projectDir, id} | null`, `openLinearVaultDetailAtom` (write-only, clears `linearDetailIssueIdAtom`), `refreshLinearVault(store, workspaceId): Promise<void>` (invokes `linear_vault_list_issues {workspaceId}`, drops the response when `activeWorkspaceAtom` id differs), `mergeVaultRows({ mirrorIssues, mirrorProjects: {id,name}[], vault, groupBy, labelFilter: ReadonlySet<string> (label ids), projectFilter: string | null }): VaultRow[]`. Group keys: `state:<mirror stateId>` when a mirror group of the same normalized state name exists, else `vault-state:<linear_status>`; `project:<mirrorProjectId>` / `vault-project:<name>`; unassigned `assignee:none`; cycle label "Vault". Project filter applies only with groupBy `project`, after which the effective grouping is state. Hidden states and show-completed are tested through the existing `isGroupFolded` fed with the row's `stateName`/`stateType`.
- `@/stores/linearVaultKey`: `resolveVaultToggle({ code, mods: {ctrl,alt,meta,shift}, inField, inLinearZone }): boolean`; `panelListKeysActive({ zenOpen, detailOpen, vaultDetailOpen }): boolean` (false when any is true; the panel's `keyListenerActive`); `linearVerbsBlocked({ vaultDetailOpen }): boolean` (the `LinearTaskDetail` verb listener returns early when true)
- `@/stores/linearVaultRow`: `vaultRowAttributes(row: VaultRow): Record<string, string>` with `data-vault-issue-id` = id and `data-nav-item`, never `data-issue-id`; `VaultIssueRow` spreads it onto its root
- `@/stores/linearVaultDetailKeys`: `resolveVaultDetailKey({ code, mods, targetInCard, targetInField, mode: "view" | "edit", editable, saving }): "enter-edit" | "leave-edit" | "close" | "save" | "none"` (M only bare, in the card, outside fields, editable, view mode; Esc in the card: edit -> leave-edit, view -> close; Mod-s in the card in edit mode, not saving -> save; everything else none); `vaultDetailOnClose(mode): "leave-edit" | "close"` (what the detail passes to `FloatingPanel` `onClose`); `vaultSaveErrorMessage(err: unknown): string` (string or `Error.message` passthrough, fallback "Could not save the note."); `vaultDetailAfterLinearDetail(current, linearDetailId)` returns null when `linearDetailId` is non-null, else `current` (the effect in `LinearVaultDetail` applies it)
- `@/components/linear/VaultIssueRow`: `VaultIssueRow({ row: VaultRow, selected: boolean, onOpen: () => void })`; root has `data-vault-issue-id`, `data-nav-item`, never `data-issue-id`, no `<button>`
- `@/components/linear/LinearVaultDetail`: `LinearVaultDetail()` mounting `FloatingPanel` itself (panel id `linear-vault-detail`), commands `linear_vault_read_note {workspaceId, projectDir, id}` -> `VaultNoteView` (VaultIssueView fields + `body`, `editable`), `linear_vault_write_body {workspaceId, projectDir, id, body, expectedHash}`, then re-read and `linear_vault_list_issues`
- `LinearPanel`: notice text "Set an Obsidian vault in Settings to show vault issues."; `V` handled like A/H/E (target inside `[data-focus-zone='linear']`)
- Config: `linear_show_vault` in `Config` TS type and `src/stores/config.ts` defaults

### Test names
- 1.1 `src-tauri/src/linear/vault_notes_tests.rs`: parse_reads_the_fri_469_fixture, parse_title_falls_back_to_the_id_without_aliases, parse_accepts_bare_scalars, parse_rejects_a_note_without_a_closing_delimiter, parse_rejects_a_foreign_type_or_a_bad_id, editable_only_for_backlog_or_triage_without_promotion, promoted_to_value_is_parsed, content_hash_is_stable_sha256_hex, list_notes_* (4), write_body_keeps_the_frontmatter_bytes_identical, write_body_allows_a_triage_note, write_body_refuses_a_promoted_backlog_note, write_body_refuses_a_closed_note, write_body_refuses_when_the_file_changed_since_it_was_loaded, write_body_refuses_traversal_in_project_dir_or_id, write_body_refuses_a_missing_note, unix symlink tests (note outside, project dir outside, write through a symlinked note), live_identifier_guard_* (2), no_vault_listing_is_typed_and_empty, listing_serializes_issue_views_in_camel_case
- 2.1 vitest (node env): `src/stores/linearVaultMerge.test.ts`, `src/stores/linearVaultAtoms.test.ts`, `src/stores/linearVaultKey.test.ts` (toggle, panel key guard, verb block, vault row selection resolves no T), `src/stores/linearVaultRow.test.ts`
- 3.1 vitest (node env): `src/stores/linearVaultDetailKeys.test.ts`

### Test environment
The repo has no jsdom or React Testing Library and the plan adds no dependency, so every test is a pure helper or store test in the node environment. The Builder extracts the helpers above and the components call them. Not covered by vitest and verified by the walk (tasks 4.2/4.3): `FloatingPanel` and CodeMirror wiring (focus moving into the editor, Esc reaching the editor, the `data-floating-popup` hatch), the `V` handler and no-vault notice in `LinearPanel`, row click opening the detail, and the save round trip.

### Commands and output tails
- `cd src-tauri && CARGO_TARGET_DIR=<shared target> cargo test --no-run`: `error[E0432]: unresolved import super::vault_notes ... could not find vault_notes in super` / `error: could not compile nergal (lib test) due to 1 previous error`
- `pnpm exec vitest run src/stores/linearVaultKey.test.ts src/stores/linearVaultAtoms.test.ts src/stores/linearVaultMerge.test.ts`: `Test Files 3 failed (3), Tests 19 failed | 1 passed (20)` (`TypeError: mergeVaultRows is not a function`, missing exports and `./linearVaultKey`; the one pass is the existing `resolveLinearTabVerb` regression)
- `pnpm test` (node env): `Test Files 5 failed | 81 passed (86)`, `Tests 19 failed | 898 passed (917)`. The 5 failing files are all vault tests: `Cannot find module './linearVaultKey'`, `'/src/stores/linearVaultRow'`, `'/src/stores/linearVaultDetailKeys'`, `TypeError: mergeVaultRows is not a function`, `refreshLinearVault is not a function`. Everything else passes.

## UI brief

- Scope: add feature on the existing Linear panel and floating-detail design system (`docs/design.md` §3.12 rows, §3.4 Kbd/HintBar; `docs/patterns.md` §7 `data-floating-popup`, §8 bare-letter verbs). No new tokens or primitives; product type is a dense keyboard-first desktop panel, so the density and style of the neighbouring Linear rows win over generic taste defaults.
- Primitive map: row = `div[role=button]` with `data-nav-item` (cannot nest `RowAction` and must not be a `<button>`); header toggle = existing `data-header-action` icon button with `Tooltip` delay 0 and "(V)" in the tooltip; detail = `FloatingPanel` (accent, autoFocus) with `HintBar`/`Hint` for keys and `Button` xs for Save/Cancel; markdown view = `MarkdownView` (`gateRemoteImages`, `linearAssets`); editor = CodeMirror 6 with `markdown()` and the scratchpad theme.
- UX laws applied: targets stay the row height of mirror rows; feedback for save is inline ("Saving…", error banner with role=alert); one primary action per mode (Edit via M in view mode, Save in edit mode); consistent styling by reusing `LinearStatusIcon`, `PriorityIcon` and chip classes.
- Platform: WebKitGTK webview, `event.code` keys, Esc invariant via `FloatingPanel` `onClose` and `data-floating-popup` tied to editor focus. No dialogs, popovers or anchoring added, so no platform-guidance lookups were needed.
- Not checked in a rendered browser: focus movement into the editor, Esc behavior and the save round trip are left to the walk (tasks 4.2/4.3), as the Red section states.

## Green (tasks 1.2, 1.3, 2.2, 2.3, 3.2, 4.1)

Commands (shared target dir) and real output tails:
- `cd src-tauri && cargo test vault_notes`: `cargo test: 26 passed, 1979 filtered out`.
- `cd src-tauri && cargo clippy --all-targets -- -D warnings`: exit 0 (only the pre-existing `unused dependency pulldown-cmark` notice from the rtk summary).
- `cd src-tauri && cargo test`: `cargo test: 2000 passed, 5 ignored (5 suites)`.
- `rustfmt --edition 2024 --config skip_children=true --check` on the changed Rust files: exit 0.
- `npx tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files 86 passed (86)`, `Tests 956 passed (956)` (the five locked vault files included: 59 tests).
- `pnpm build`: `built in 5.97s`.
- `git hash-object` on the six locked test files matches `.red-tests`.

Deviations: `commands::obsidian` went from private to `pub(crate)` so the linear module can call `resolve_vault_root_opt`; `linear_vault_read_note` also reports `editable: false` when the id is a live mirror identifier (extra guard, same refusal the write path applies); the header gets a vault toggle button next to show-completed so the switch is reachable by mouse (V remains the keyboard path).

## Red (review fixes)

New locked file: `src/stores/linearVaultReview.test.ts` (node env, `@/lib/tauri` mocked). Targeted APIs:
- `resolveVaultDetailKey` (new input `targetInNestedPopup`; `save` from outside the editor in edit mode), `vaultDetailOwnsSave({ vaultDetailOpen, mode })`, `isNestedPopupTarget({ closest })` in `@/stores/linearVaultDetailKeys`.
- `openLinearVaultDetailAtom` arms `suppressLinearDetailCloseFocus` when a Linear detail is open and keeps the same target object for the same workspaceId, projectDir and id.
- `consumeVaultDetailCloseFocusSuppress()` in `@/stores/linear`, armed when `linearDetailIssueIdAtom` becomes non-null while the vault detail is open.
- `refreshLinearVault` clears `linearVaultIssuesAtom` before the response, leaves it empty on failure, and sets `linearVaultErrorAtom` ("Could not read the vault issues.") until the next success.
- Group keys (adversarial nit): no test added; unmatched vault project/assignee names cannot derive from server ids, so the main spec requirement must be modified. Matched names already resolve to `project:<id>` / `assignee:<id>`.

## Review fixes

- `cargo clippy --all-targets -- -D warnings`: exit 0 (only the pre-existing `unused dependency pulldown-cmark` notice).
- `cargo test`: `2001 passed, 5 ignored (5 suites)`; the new `stale_rows_are_excluded_and_live_rows_included` passes against the in-memory DB with all migrations.
- `npx tsc --noEmit`: `No errors found`.
- `pnpm test`: `Test Files 87 passed (87)`, `Tests 975 passed (975)`.
- `pnpm build`: `built in 6.72s`.
- rustfmt `--edition 2024 --config skip_children=true --check` on the changed Rust files: exit 0.
- `openspec validate linear-vault-issues`: valid (only the long-requirement warnings that were already there).
- `git hash-object` on the seven locked test files matches `.red-tests`.
- Not covered by vitest, left to the walk: FloatingPanel/CodeMirror focus wiring, the search-panel Esc path, and the focus handoff between the two details.

## Walk fix Red (4.1)

Locked: `src/stores/linearVaultDetailKeys.test.ts` (edited), `src/stores/linearVaultTab.test.ts` and `src/stores/linearVaultRowVerb.test.ts` (new). Stubs only: `resolveVaultDetailKey` gains the `open-tab` / `open-in-obsidian` actions and `inTab` input (no logic yet), `resolveVaultRowVerb` in `linearVaultRow.ts` returns null, `vaultIssueTab` in `linearVaultTab.ts` returns an empty descriptor, and `"linear-vault-issue"` joins `TabType` with its label, category and TabBar icon entries.
- `pnpm vitest run src/stores`: 9 failed, 359 passed (368). `npx tsc --noEmit`: no errors.

## Walk fix Green (4.2-4.4)

- `pnpm test`: Test Files 89 passed (89), Tests 1009 passed (1009)
- `npx tsc --noEmit`: no output (clean)
- Red locks: `git hash-object` matches every entry of `handoff/.red-tests` (9 of 9 OK). `work-gates.sh` row "2. Red locks" reports FAIL with every hash "(missing)"; it parses the file in a different column order, the manual hash check above is the authoritative one.
- `work-gates.sh` 6b WARN: one `eslint-disable-next-line react-hooks/exhaustive-deps` moved verbatim from `LinearVaultDetail.tsx` into the shared `LinearVaultNote.tsx` (the editor is built only on edit-mode start).
- Rust touched (new command `linear_vault_note_path`, `resolve_note_path` made `pub`): `cargo clippy --all-targets -- -D warnings` finished clean; `cargo test`: 1999 passed, 0 failed, 5 ignored; rustfmt `--edition 2024 --config skip_children=true` on the touched files.
- API: `linear_vault_note_path(workspaceId, projectDir, id) -> String` returns the canonical absolute note path from the backend; the frontend never builds paths. `openVaultNoteInObsidianAction` (src/stores/linear.ts) wraps it with `openInObsidian` and an error toast.

## Walk fix round 2 Green (5.1-5.5)

- `pnpm vitest run`: Test Files 91 passed (91), Tests 1018 passed (1018), including the locked `detailNavCursor` and `linearVaultNavAction` tests.
- `npx tsc --noEmit`: no output (clean).
- `work-gates.sh main linear-vault-issues`: 6a, 6c, 6d, 2 PASS (11 locked files unchanged); 6b WARN is the pre-existing `eslint-disable-next-line react-hooks/exhaustive-deps` on the editor-build effect, unchanged.
- `openspec validate linear-vault-issues`: valid (only length warnings on existing requirements).
- Rust untouched.
- Root cause 5.4: `FloatingPanel` resize handles had no z-index and sit after the children, while the body's `HintBar` is `z-10`, so it painted over the bottom corners; handles now carry `z-20`.
- Root cause 5.5: leaving edit unmounts the CodeMirror host and focus falls to `<body>`, outside the card scope the key handler requires; an effect on the edit-to-view transition refocuses the card (detail) or wrapper (tab).
