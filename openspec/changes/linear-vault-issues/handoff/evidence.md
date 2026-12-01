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
- `@/stores/linearVaultKey`: `resolveVaultToggle({ code, mods: {ctrl,alt,meta,shift}, inField, inLinearZone }): boolean`
- `@/components/linear/VaultIssueRow`: `VaultIssueRow({ row: VaultRow, selected: boolean, onOpen: () => void })`; root has `data-vault-issue-id`, `data-nav-item`, never `data-issue-id`, no `<button>`
- `@/components/linear/LinearVaultDetail`: `LinearVaultDetail()` mounting `FloatingPanel` itself (panel id `linear-vault-detail`), commands `linear_vault_read_note {workspaceId, projectDir, id}` -> `VaultNoteView` (VaultIssueView fields + `body`, `editable`), `linear_vault_write_body {workspaceId, projectDir, id, body, expectedHash}`, then re-read and `linear_vault_list_issues`
- `LinearPanel`: notice text "Set an Obsidian vault in Settings to show vault issues."; `V` handled like A/H/E (target inside `[data-focus-zone='linear']`)
- Config: `linear_show_vault` in `Config` TS type and `src/stores/config.ts` defaults

### Test names
- 1.1 `src-tauri/src/linear/vault_notes_tests.rs`: parse_reads_the_fri_469_fixture, parse_title_falls_back_to_the_id_without_aliases, parse_accepts_bare_scalars, parse_rejects_a_note_without_a_closing_delimiter, parse_rejects_a_foreign_type_or_a_bad_id, editable_only_for_backlog_or_triage_without_promotion, promoted_to_value_is_parsed, content_hash_is_stable_sha256_hex, list_notes_* (4), write_body_keeps_the_frontmatter_bytes_identical, write_body_allows_a_triage_note, write_body_refuses_a_promoted_backlog_note, write_body_refuses_a_closed_note, write_body_refuses_when_the_file_changed_since_it_was_loaded, write_body_refuses_traversal_in_project_dir_or_id, write_body_refuses_a_missing_note, unix symlink tests (note outside, project dir outside, write through a symlinked note), live_identifier_guard_* (2), no_vault_listing_is_typed_and_empty, listing_serializes_issue_views_in_camel_case
- 2.1 vitest: `src/stores/linearVaultMerge.test.ts`, `src/stores/linearVaultAtoms.test.ts`, `src/stores/linearVaultKey.test.ts`, plus panel-level and VaultIssueRow cases in `src/components/linear/LinearPanelVault.test.tsx`
- 3.1 vitest: `src/components/linear/LinearVaultDetail.test.tsx`

### Infra the Builder must add (I could not: network install was denied)
The repo has no jsdom or React Testing Library. The .tsx tests need `pnpm add -D jsdom @testing-library/react @testing-library/dom` (they use `// @vitest-environment jsdom`). `vitest.config.ts` already includes `src/**/*.test.tsx` (edited by me). `src/components/linear/vaultTestSupport.ts` holds the shared DOM shims and fixture. The .tsx tests are written against the real APIs but have never run; expect small selector fixes once jsdom is present, without weakening an assertion.

### Commands and output tails
- `cd src-tauri && CARGO_TARGET_DIR=<shared target> cargo test --no-run`: `error[E0432]: unresolved import super::vault_notes ... could not find vault_notes in super` / `error: could not compile nergal (lib test) due to 1 previous error`
- `pnpm exec vitest run src/stores/linearVaultKey.test.ts src/stores/linearVaultAtoms.test.ts src/stores/linearVaultMerge.test.ts`: `Test Files 3 failed (3), Tests 19 failed | 1 passed (20)` (`TypeError: mergeVaultRows is not a function`, missing exports and `./linearVaultKey`; the one pass is the existing `resolveLinearTabVerb` regression)
- `pnpm exec vitest run src/components/linear`: both .tsx files fail to start: `Cannot find package 'jsdom'`
