# Implementation Plan: linear-vault-issues

> Grounded in current codebase, symbols verified 2026-12-01 on main 1dcd0a4b. Full fact list: the work folder `fri-598/facts.md` (outside the repo).

## Verified codebase facts (do not re-assume)

- Panel source: `refreshLinearMirror` calls `linear_read_issues {}` and `linear_read_teams` (`src/stores/linear.ts:646-659`); `IssueView` TS shape `src/stores/linear.ts:114-144`; client filters `src/components/linear/LinearPanel.tsx:379-449` (`linearTeamFilterAtom`, `linearAssignedToMeAtom` vs `syncStatus.viewerId`, `linearLabelFilterAtom`, `linearProjectFilterAtom`); grouping `groupByState` (`LinearPanel.tsx:~214-266`).
- Panel bare keys: listener gated `keyListenerActive = !zenOpen && !detailOpen` (`LinearPanel.tsx:374`); A/H/E handled at `LinearPanel.tsx:~669`; guards follow `docs/patterns.md` §8 (`:407-440`). Free letters in the zone include `V` and `M`.
- Prefs pattern: `linear_show_completed` (`src-tauri/src/config.rs:240`, `#[serde(default = "default_true")]`), TS atom `linearShowCompletedAtom` (`src/stores/linear.ts:~280-290`) persisted with `invoke("save_config", ...)`.
- Detail: `LinearTaskDetail` floating panel (`src/components/linear/LinearTaskDetail.tsx:38-140`, `FloatingPanel`, `DETAIL_PANEL_ID`), verbs `VERB_KEYS` (`:76`); body renderer `MarkdownView` from `@/components/plan/MarkdownView` (used at `LinearTaskView.tsx:1287-1292`).
- Vault config: `ObsidianConfig.vault_root` (`src-tauri/src/obsidian/config.rs:7`), resolved per workspace by `obsidian::config::resolve` (`config.rs:~207`); the frontend holds `obsidianConfigAtom` (`src/stores/obsidian.ts:52`). Guarded read pattern: `read_note_guarded` (`src-tauri/src/commands/obsidian.rs:~500-530`, canonicalize + prefix check).
- Atomic write helper: `src-tauri/src/atomic_write.rs:25` `write_atomic`.
- Editor setup: `src/components/scratchpad/ScratchpadEditor.tsx` (CodeMirror 6, `markdown()` at `:117`).
- Linear commands registered at `src-tauri/src/lib.rs:743-775`.

## Execution order

1. Rust module `src-tauri/src/linear/vault_notes.rs` (pure, unit-tested):
   - `parse_note(text: &str) -> Option<VaultNote>`: frontmatter between the first line `---` and the next line `---`; scalars `key: value` (strip one pair of surrounding double quotes), list items `  - value` under the last key; `type` must be `linear-issue` and `id` must match `^FRI-\d+$`. Returns fields: id, title (first `aliases` item, else id), project, linear_status, linear_status_type, linear_priority, milestone, estimate, labels, assignee, promoted_to, updated/completed dates if present, `body` (text after the closing delimiter line), `frontmatter_len` (byte offset where the body starts).
   - `is_editable(note) -> bool`: status type `backlog` or `triage` and `promoted_to` empty.
   - `content_hash(text) -> String` (sha256 hex; `sha2` is already a dependency).
   - `list_notes(vault_root) -> Vec<VaultIssueView>`: walk `vault_root/Projects/*/Linear/` one level (no recursion into `assets/`), files named `FRI-<digits>.md`, parse, skip failures; include `project_dir` (the `<project>` folder name) and `hash`.
   - `write_body(vault_root, project_dir, id, new_body, expected_hash) -> Result<()>`: validate `id` and `project_dir` (no `/`, `\`, `..`, non-empty), build the path, canonicalize and require it under `canonicalize(vault_root/Projects)` with parent dir named `Linear`; read; compare hash; re-parse and require `is_editable`; write `text[..frontmatter_len] + new_body` with `write_atomic` to the canonical path.
2. Tauri commands in `src-tauri/src/linear/mod.rs`, all `async` with file work inside `tauri::async_runtime::spawn_blocking` (pattern at `linear/mod.rs:110,233`), vault root from a new public helper next to `resolve_vault_root` (`commands/obsidian.rs:446-454`) that returns `Result<Option<PathBuf>, String>` (`None` = no vault configured; DB/lock failures stay errors) with the DB lock released before any file I/O:
   - `linear_vault_list_issues(workspace_id) -> Result<VaultListing, String>`: `{ vault_configured: bool, workspace_id, issues: Vec<VaultIssueView> }`, properties only, no body.
   - `linear_vault_read_note(workspace_id, project_dir, id) -> Result<VaultNoteView, String>`: properties, body, hash, `editable`.
   - `linear_vault_write_body(workspace_id, project_dir, id, body, expected_hash) -> Result<(), String>`: refuses when `id` is the `identifier` of a row with `stale = 0` in the `linear_issues` mirror table (read under the DB lock, then release it), then calls `write_body`. Error texts: "The note changed on disk. Reopen it to edit." and "This note is read-only."
   Register all three in `lib.rs`.
3. Config: `linear_show_vault: bool` (`#[serde(default)]`, false) in `config.rs` + `Default`; TS `Config` type + defaults.
4. Store `src/stores/linear.ts`: `linearShowVaultAtom` (persisted like show-completed), `linearVaultIssuesAtom`, `refreshLinearVault(store)` called when the switch turns on, when the panel opens with it on, and on the active workspace change (drop a response whose `workspace_id` is no longer the active workspace); `linearVaultDetailAtom` (`{workspaceId, projectDir, id}` or null; opening it clears `linearDetailIssueIdAtom`, and an effect in `LinearVaultDetail` closes it when `linearDetailIssueIdAtom` becomes non-null). A pure helper `mergeVaultRows(mirrorIssues, mirrorProjects, vault, filters, groupBy, hiddenStates)` returns vault rows with their group key, to concatenate with the mirror rows the existing `useMemo` (`LinearPanel.tsx:379-449`) already filtered, before `groupIssues`; the existing `useMemo` filters keep acting only on mirror issues. The helper: drop vault notes whose `id` equals a mirror `identifier`; ignore assigned-to-me and team for vault rows; match project and label filters by name; give each vault row `stateName`/`stateType` from the note so the existing fold logic (`src/lib/linearFold.ts`) applies show-completed and hidden states; group by status (join the mirror group of the same normalized state name, else `vault-state:<name>` ordered by `compareStates`), project (mirror project id resolved by name as `project:<id>`, else `vault-project:<name>`), assignee (or unassigned), or a "Vault" group (cycle grouping); do not drop folded rows (folding is the existing group logic's job); also return the vault rows' states so the panel adds them to the `stateFilterOptions` input (`LinearPanel.tsx:389`). `groupIssues` (`LinearPanel.tsx:~214-266`) uses the provided key for vault rows.
5. Panel `LinearPanel.tsx`: `V` handler next to A/H/E (same guards); `keyListenerActive` also requires `linearVaultDetailAtom` to be null (`LinearPanel.tsx:373-374`); rows from the mirror `useMemo` plus `mergeVaultRows`; vault rows render through a new `VaultIssueRow` (no `StatePicker`, no `RowAction` buttons, no closed-out badge), with `data-vault-issue-id` and never `data-issue-id`, and a vault marker (icon with tooltip "Vault note"); `onOpen` of a vault row sets `linearVaultDetailAtom` (covers click and `Enter` via `items[idx].click()`, `LinearPanel.tsx:727-731`); notice "Set an Obsidian vault in Settings to show vault issues." when `vault_configured` is false. Add `V` to the panel's key hints/tooltips.
   `LinearTaskDetail.tsx` verb listener (`:76-135`): return early while `linearVaultDetailAtom` is set (its row fallback already skips vault rows because they lack `data-issue-id`).
6. New `src/components/linear/LinearVaultDetail.tsx`: floating detail like `LinearTaskDetail` (same `FloatingPanel` pattern, own panel id); on open it calls `linear_vault_read_note`; header with id, title, status, priority, milestone, estimate, labels; body via `MarkdownView`; `M` (editable only) switches to a CodeMirror markdown editor and focuses it; the editor container sets `data-floating-popup` only while the editor has focus (pattern of `ClickUpTaskView.tsx:1306`) so `FloatingPanel`'s capture-phase Escape (`FloatingPanel.tsx:178-196`) does not close the card, and the detail passes `FloatingPanel` an `onClose` that leaves edit mode instead of closing while editing; its own `Esc`/`M` handling acts only when `event.target` is inside the card (`M` never inside a field or editor); save is a CodeMirror `Mod-s` keymap, ignored while a save is in flight, calling `linear_vault_write_body` with the atom's `workspaceId`, then a fresh `linear_vault_read_note` and a vault list refresh; refusal errors show inline. No Linear verbs.
7. Specs: none beyond this change's delta.

## Plan

- `VaultIssueView` serializes camelCase to match the TS style of `IssueView`.
- Group order for vault states follows the existing `compareStates`; a vault-only group's label is the note's `linear_status` value.

## Per-phase risk

- [Path traversal through `project_dir` or `id`] → strict validation plus canonical prefix check; tests with `..`, absolute paths and symlinks pointing outside.
- [Frontmatter corrupted by a save] → the splice keeps the exact bytes; a test compares the frontmatter bytes before and after.
- [Key collisions] → `V` and `M` are free in the Linear zone (facts); the panel listener is off while either detail is open, Linear verbs skip vault rows (no `data-issue-id`) and the open vault detail, and the vault detail owns `M`.
- [Large vaults] → the walk is limited to `Projects/*/Linear/`.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; `npx tsc --noEmit`; `pnpm test`.
- Walk: switch, detail, editing and refusal cases (tasks Verification group).

## Anchors after implementation

- `src-tauri/src/linear/vault_notes.rs`: `parse_note` :99, `is_editable` :178, `content_hash` :185, `list_notes` :210, `resolve_note_path` :254, `read_note` :281, `write_body` :297, `refuse_if_live` :318.
- `src-tauri/src/linear/mod.rs`: `live_identifiers` :341 (non-stale mirror identifiers), `linear_vault_list_issues` :354, `linear_vault_read_note` :374, `linear_vault_write_body` :394; registered at `src-tauri/src/lib.rs:751-753`.
- `src-tauri/src/commands/obsidian.rs:449` `resolve_vault_root_opt` (typed `Result<Option<PathBuf>>`; `commands::obsidian` is now `pub(crate)`).
- `src-tauri/src/config.rs:243` `linear_show_vault` (default false); TS `src/lib/types.ts`, `src/stores/config.ts`.
- `src/stores/linear.ts`: `linearShowVaultAtom` :343, `linearVaultDetailAtom` :365, `openLinearVaultDetailAtom` :367, `refreshLinearVault` :372, `mergeVaultRows` :396.
- `src/stores/linearVaultKey.ts`, `linearVaultRow.ts`, `linearVaultDetailKeys.ts`: pure helpers the components call.
- `src/components/linear/LinearPanel.tsx`: `V` handler :719, header toggle :1082, merge in the grouping `useMemo` :429, no-vault notice :1332, `VaultIssueRow` render :1424; `keyListenerActive` via `panelListKeysActive` :408.
- `src/components/linear/LinearTaskDetail.tsx:81` verb listener returns early through `linearVerbsBlocked`.
- `src/components/linear/LinearVaultDetail.tsx` mounted at `src/components/layout/Workspace.tsx:454`; `data-floating-popup` bound to editor focus, `Mod-s` CodeMirror keymap, `onClose` = `vaultDetailOnClose(mode)`.
- Deviation from the plan text: `mergeVaultRows` takes the unfiltered mirror list and applies the label and project filters itself only to decide which mirror groups a vault row may join (the locked project-filter test requires `vault-state:Backlog` when no mirror issue survives the project filter).
