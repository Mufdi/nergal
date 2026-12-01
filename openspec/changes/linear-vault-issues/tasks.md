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

## 4. Walk fixes: tab, Obsidian, detail layout

- [x] 4.1 Test (Red): pure helper tests (node env): `resolveVaultDetailKey` gives `open-tab` for bare `T` and `open-in-obsidian` for bare `O` in view mode inside the card, `none` for both in edit mode, inside a field, with a modifier, outside the card, and `T` inside the vault tab ("T in the vault detail opens a tab", "T and O do nothing while editing"); a row verb helper in `src/stores/linearVaultRow.ts` resolves `T` and `O` on a selected vault row and nothing on a Linear row or while typing ("T opens a vault issue as a tab", "O opens the vault note in Obsidian", "O on a Linear row does nothing"); the vault tab descriptor gives one stable tab id per workspace, project dir and issue id; the existing "S/T do nothing" and "Linear verbs ignore a vault row" tests drop `T`
- [x] 4.2 Open a vault issue as a right-panel tab (new tab type, its own component reusing the vault detail body with `M` and `O`) from `T` on a vault row and `T` in the vault detail
- [x] 4.3 Replace the vault marker with `ObsidianIcon` as a button that opens the note in Obsidian (`openInObsidian`, `src/lib/obsidian.ts`) without opening the detail; bind `O` on a selected vault row, in the vault detail and in the vault tab; add the same Obsidian button with an `O` hint to the detail and the tab
- [x] 4.4 Give the vault detail the Linear detail's card size, resize behavior and layout (header, properties and labels placement, body)

## 5. Walk fixes round 2: row tab button, detail nav, resize, focus

- [x] 5.1 Test (Red): `nextNavKey` in `src/stores/detailNavCursor.ts` (first key from no or missing cursor, one step down and up, clamped at both ends, empty gives `null`) and `vaultNavAction` in `src/stores/linearVaultDetailKeys.ts` (`open-tab`, `obsidian`, `edit` map to actions; `edit` only when editable; `open-tab` not in the tab; unknown key gives `none`) ("Arrow keys move a cursor over the vault detail's actions", "Enter and Space activate the selected element", "The vault tab has the same keyboard navigation")
- [x] 5.2 Add the "Open as tab (T)" icon button to `VaultIssueRow`, same icon, tooltip and placement as the Linear row, next to the Obsidian icon; its click opens the tab without opening the detail ("A vault row shows the open-as-tab button", "Clicking the open-as-tab button opens the tab")
- [x] 5.3 Make `LinearTaskView`'s cursor use `nextNavKey` without changing Linear behavior; give the vault detail and the vault tab the `data-nav-key` cursor with `data-nav-selected`, `ArrowUp`/`ArrowDown` on `e.code`, `Enter`/`Space` activation through `vaultNavAction`, click-to-move with container refocus, inactive in edit mode and in nested popups
- [x] 5.4 Make the vault detail's bottom resize corners reachable (the body's `HintBar` covers them) ("The vault detail resizes from all four corners")
- [x] 5.5 Return focus to the vault detail card when `Esc` leaves edit mode ("Esc out of edit mode keeps focus in the vault detail")

## 6. Verification

- [x] 6.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; `npx tsc --noEmit`; `pnpm test`; rustfmt with `--edition 2024 --config skip_children=true` on the touched Rust files
- [ ] 6.2 Walk: `V` in the Linear panel shows the vault backlog and closed issues with a vault marker, and `V` again hides them; the choice survives a restart
- [ ] 6.3 Walk: `Enter` on a vault issue opens its detail; on a backlog note `M` edits the body and `Ctrl+S` saves it (Obsidian shows the new body with the same properties); on a closed note `M` does nothing
- [ ] 6.4 Walk: `T` on a vault row and in the vault detail opens the issue in a tab; `O` and the Obsidian icon (row, detail, tab) open the note in Obsidian; the vault detail has the Linear detail's size, layout and resize handle
- [ ] 6.5 Walk: in the Linear panel list, a vault row shows the "Open as tab (T)" icon next to the Obsidian icon, like a Linear row; clicking it opens the vault tab and does not open the detail
- [ ] 6.6 Walk: open a vault detail and press `ArrowDown` repeatedly; the highlight moves over Open as tab, Open in Obsidian and Edit body (on an editable note), stops at the ends, and `Enter`/`Space` runs the highlighted action; the same in the vault tab (without Open as tab)
- [ ] 6.7 Walk: drag the bottom-left and bottom-right corners of the vault detail; the card resizes as the Linear detail does
- [ ] 6.8 Walk: in the vault detail press `M`, type, press `Esc`; the body shows read-only and `ArrowDown`, `O` and `M` work immediately without clicking the card
