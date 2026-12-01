## 1. Vault notes backend

- [x] 1.1 Test (Red): unit tests for `src-tauri/src/linear/vault_notes.rs` covering "V shows the vault backlog" (parse of the FRI-469 fixture: id, title from aliases, project, status, labels), "A malformed note is skipped", "Editing a backlog note keeps the frontmatter" (frontmatter bytes identical after `write_body`), "A promoted backlog note is read-only", "A closed note cannot be written", "A path outside the Linear folders is refused" (`..`, `/`, absolute and symlink cases) and "A note changed since it was loaded" (hash mismatch), a symlinked note written through its canonical path, the mirror-identifier refusal of "A note of a live issue is refused" and "A note whose issue left Linear stays editable" (stale row) at the command layer, the typed no-vault result, with fixtures in a tempdir vault
- [x] 1.2 Implement `parse_note`, `is_editable`, `content_hash`, `list_notes` and `write_body` in `src-tauri/src/linear/vault_notes.rs`
- [x] 1.3 Add the async `linear_vault_list_issues`, `linear_vault_read_note` and `linear_vault_write_body` commands in `src-tauri/src/linear/mod.rs`, register them in `src-tauri/src/lib.rs`, and add `linear_show_vault` to `src-tauri/src/config.rs`

## 2. Panel switch and rows

- [x] 2.1 Test (Red): pure helper and store tests (node env) for `mergeVaultRows`: "Switch off by default", "A live issue is not duplicated" (UUID id + FRI identifier), "The default filters show the vault backlog", "The label filter matches vault issues by name", project-by-name, team filter ignored, "Show-completed folds closed vault issues" (rows carry stateName/stateType; vault-only states reach the popover options), grouping by status (joining the mirror group of the same name) /project/assignee/cycle ("Vault" group) and vault group ordering by `compareStates`; a key-guard test that `V` is ignored with a modifier or inside an input; the project grouping resolving a vault project name to the mirror project id, hidden states hiding vault groups, "Linear verbs ignore a vault row" against the verb resolution in `LinearTaskDetail.tsx` / `linearTabVerb.ts`, a panel-level test that a vault row survives the default assigned-to-me and a team filter, and "A vault row shows no Linear controls" through the pure row-attribute helper
- [x] 2.2 Add `linearShowVaultAtom`, `linearVaultIssuesAtom`, `refreshLinearVault` and the merge/filter helper in `src/stores/linear.ts`, and the field in `src/lib/types.ts` / `src/stores/config.ts`
- [x] 2.3 Wire `V`, the merged rows, the vault marker and the no-vault notice in `src/components/linear/LinearPanel.tsx`

## 3. Vault detail and editing

- [x] 3.1 Test (Red): pure helper and store tests (node env) for the vault detail keys and atoms: `M` enters edit mode only for an editable note, `S`/`T` do nothing, "Esc leaves edit mode and keeps the detail open" (with focus in the editor and with focus on the card header), "Esc in the terminal is not taken by the detail" (focus outside the card: `Esc` and `M` not consumed), a second `Ctrl+S` during a pending save does nothing, opening the vault detail clears the Linear detail and setting the Linear detail atom closes the vault detail, a save error shows "The note changed on disk. Reopen it to edit."
- [x] 3.2 Build `src/components/linear/LinearVaultDetail.tsx` (read-only view, `M` editor with CodeMirror markdown, `Ctrl+S` save, `Esc` cancel) and mount it where `LinearTaskDetail` is mounted

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; `npx tsc --noEmit`; `pnpm test`; rustfmt with `--edition 2024 --config skip_children=true` on the touched Rust files
- [ ] 4.2 Walk: `V` in the Linear panel shows the vault backlog and closed issues with a vault marker, and `V` again hides them; the choice survives a restart
- [ ] 4.3 Walk: `Enter` on a vault issue opens its detail; on a backlog note `M` edits the body and `Ctrl+S` saves it (Obsidian shows the new body with the same properties); on a closed note `M` does nothing
