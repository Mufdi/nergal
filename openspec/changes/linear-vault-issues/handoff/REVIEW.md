## Frontend

Verdict: 🟢 (no blockers; two Important items worth fixing before the walk).

### Important

- `src/components/linear/LinearVaultDetail.tsx:311` No loading state while `linear_vault_read_note` runs. The card opens empty with a blank title. `LinearTaskView` shows `ProgressBar` plus "Loading…". Fix: render `<ProgressBar className="max-w-32" />` while `!note && !loadError`.
- `src/stores/linear.ts` (`refreshLinearVault`) A failed listing only calls `console.warn`. With V on, the user sees no vault rows and no error. Fix: surface an inline notice next to the no-vault notice at `LinearPanel.tsx:1330`.

### Nits

- `src/components/linear/VaultIssueRow.tsx:29` `aria-selected` is invalid on `role="button"` and is always false. Drop it. The cursor lives in `data-nav-selected`, as in the mirror rows.
- `src/components/linear/VaultIssueRow.tsx:45` The title lacks the Tooltip the mirror row has at `LinearPanel.tsx:1789`, so truncated titles cannot be read in full.
- `src/components/linear/LinearVaultDetail.tsx:40` `editorTheme` omits the orange selection rules from `ScratchpadEditor.tsx:42-55`. Selected text shows the default color, unlike the Scratchpad.
- `src/components/linear/LinearVaultDetail.tsx:203` Keymap `Mod-s` matches `event.key` inside CodeMirror, not `event.code`. Acceptable for CodeMirror, but non-Latin layouts will miss the save. The `save` action in `linearVaultDetailKeys.ts` is unused.
- `src/components/linear/LinearVaultDetail.tsx:387` "Read-only" gives no reason (live mirror id vs missing file). Add a title or a short reason.

### Checked and consistent

- List nav: `data-nav-item`, no `focus()` on rows, Enter goes through `.click()` at `LinearPanel.tsx:789`.
- No `data-issue-id` on vault rows, so Linear verbs cannot target them.
- V uses `event.code`, rejects modifiers and fields, and is gated on the linear zone.
- The header toggle matches the other `data-header-action` buttons. It uses `Tooltip` with "(V)" and `aria-pressed`.
- Row icons come from lucide, `LinearStatusIcon` and `PriorityIcon`. Copy is English only.
- The no-vault notice sits above the list. `linearVaultConfiguredAtom` starts true, so it does not flash.
- `FloatingPanel` is used with `HintBar`, `Hint` and `Button` xs. Save errors use `role="alert"`.
- Panel list keys and Linear detail verbs stand down while the vault detail is open. No raw `Loader2`.

### Needs the user's eye in the live app

| ID | Qué revisar | Dónde revisar |
|---|---|---|
| F1 | La fila vault tiene la misma altura, espaciado, tipografía y alineación de columnas que una fila mirror | Linear panel, V activo, filas vault junto a filas mirror |
| F2 | El ícono Archive y su tooltip "Vault note" no desbordan con 2 labels y título largo | Linear panel, fila con labels |
| F3 | El cursor de teclado (↑/↓) cruza filas mirror y vault, y Enter abre el detalle vault | Linear panel, V activo |
| F4 | El botón de cabecera muestra estado activo y tooltip "(V)"; la tecla V lo alterna | Linear panel, header |
| F5 | Esc en edit sale a view sin cerrar la card; Esc en view cierra y devuelve el foco al panel | Detalle vault, tecla M luego Esc |
| F6 | El foco entra al editor, Ctrl+S guarda, y el conflicto de hash muestra el error sin perder el texto | Detalle vault, edit |
| F7 | El editor se ve como el Scratchpad (fuente, caret naranja, selección) en ambos temas | Detalle vault, edit |
| F8 | El aviso sin vault aparece solo si no hay vault configurado | Linear panel, V activo, sin vault en Settings |
| F9 | El foco no queda en un anillo raro al volver del detalle (WebKitGTK) | Linear panel tras cerrar el detalle |

## Adversarial

- reviewer: adversarial (bugs + security + compliance)
- reviewed_at: 2026-12-01T16:42:03Z
- verdict: FAIL

### Diff scope

- Files changed: 32 · LOC: +2789 / -21 (`git diff 1dcd0a4b..HEAD`).

### Pass 1 — Bugs

- [Important] `src/components/linear/LinearVaultDetail.tsx:180-189` — In edit mode, Ctrl+S with focus in the card but outside CodeMirror does not save the note. The `save` action is ignored. The global `save-file` (`src/stores/shortcuts.ts:497`) then fires. It writes whatever file tab `CodeEditor` holds (`src/components/editor/CodeEditor.tsx:107-115`). This breaks design Revision 1: "the global save-file shortcut never reaches another tab's editor". Focus lands there after clicking a chip, the header or the Save button. → Handle `save` in the detail listener, with `preventDefault` and `stopPropagation`, or guard `save-file` on the vault card.
- [Important] `src/components/linear/LinearVaultDetail.tsx:212` + `:217-220` — `basicSetup` binds Mod-f to the CodeMirror search panel. Ctrl+F is not a global binding, so it opens. Its input blurs the content DOM, so `data-floating-popup` drops. Esc there reaches `FloatingPanel`, which leaves edit mode. All unsaved text is discarded. This breaks `docs/patterns.md` §7: nested popups own Escape. → Track focus with `focusin`/`focusout` on the whole `.cm-editor`. Or drop the search keymap. Skip leave-edit when CodeMirror consumed Esc.
- [Important] `src/components/linear/LinearVaultDetail.tsx:234-251` + `src/components/linear/LinearTaskDetail.tsx:148-170` — Switching details steals focus from the new card. Clicking a vault row with the Linear detail open is one case. The closing detail queues a rAF that focuses the panel. It runs after the new card's autoFocus rAF. `openLinearVaultDetailAtom` (`src/stores/linear.ts:367`) never calls `suppressLinearDetailCloseFocus`. Then M and Esc do nothing until the user clicks the card. Opening a Linear issue from the vault detail fails the same way. → Suppress the close-restore when the other detail is opening, in both directions.

### Pass 2 — Security

No finding crosses a trust boundary. Path checked: webview → `linear_vault_write_body` → write in the vault.

- `id` must match `FRI-<digits>`. `project_dir` rejects separators and `..` (`src-tauri/src/linear/vault_notes.rs:250-256`).
- The path is canonicalized, then must sit under canonical `Projects`, inside a `Linear` folder, with an issue file name (`:258-278`).
- The write goes to the canonical target through `write_atomic`, which keeps the permission bits (`:315`).
- Editability and the hash are re-checked from the same bytes that get spliced (`:303-314`). The live-issue guard reads only `stale = 0` rows (`src-tauri/src/linear/mod.rs:345`).
- The canonical check does not pin depth: `Projects/A/x/Linear/FRI-1.md` passes through a symlink. Only the vault owner can plant one, so no boundary is crossed.
- The body renders through the existing sanitizing `MarkdownView` with gated images. It is the same content as Linear descriptions, so this adds no surface.
- All three commands run file I/O in `spawn_blocking` (`mod.rs:329-337`). The DB lock is released before the file I/O.

### Pass 3 — Compliance

- [Nit] `src/components/linear/LinearVaultDetail.tsx:97-118` + `:232` — Unsaved edit text is dropped silently in three more paths. A theme change rebuilds the editor from the saved body. Clicking the same row passes a new `target` object, which resets the mode. Esc during a save that then fails also loses the text. → Key the reset on `projectDir`/`id`. Keep the doc text across a theme rebuild.
- [Nit] `src/stores/linear.ts:453` + `:458` — The keys `vault-project:<name>` and `vault-assignee:<name>` come from frontmatter names. The main spec says group keys derive only from server ids and state names (`openspec/specs/linear-task-panel/spec.md:227`). The delta does not modify that requirement. → Add a MODIFIED clause in the delta, or document the exception.
- [Nit] `docs/patterns.md:96` — §1.5 lists the Linear verbs as `S/W/P/B/R/C/T`. The panel `V` switch and the vault detail `M` edit key are missing there and from §8. → Add both letters with their zone.
- [Nit] `src/stores/linear.ts:372-381` — `linearVaultIssuesAtom` is not cleared on a workspace switch. A failed listing keeps the previous workspace's rows. Opening one sends the new workspace id with the old `projectDir`. → Clear the rows when the workspace changes, before the refresh.
- [Nit] `openspec/changes/linear-vault-issues/tasks.md:9` + `:15` — Tasks 2.1 and 3.1 are `[x]` and say "mounting" `VaultIssueRow` and the detail in `FloatingPanel`. The tests are pure helpers in the node env. The `stale = 0` SQL (`mod.rs:345`) is only tested as a set. evidence.md records the deviation; tasks.md does not. → Reword both tasks to match the tests.

Acceptance criteria (delta spec; each scenario has an implementation and a test or the open walk):

- [x] Switch off by default — `src-tauri/src/config.rs:243`, `src/stores/config.ts`; `linearVaultAtoms.test.ts`.
- [x] V shows the vault backlog — `LinearPanel.tsx:719`; `linearVaultKey.test.ts`, `parse_reads_the_fri_469_fixture`.
- [x] V does nothing while typing — `linearVaultKey.ts:8-13`; `linearVaultKey.test.ts`.
- [x] No vault configured — `LinearPanel.tsx:1330-1334`, `VaultListing::no_vault`; `no_vault_listing_is_typed_and_empty`.
- [x] Show-completed folds closed vault issues — `linear.ts:396`, `LinearPanel.tsx:438`; `linearVaultMerge.test.ts`.
- [x] A malformed note is skipped — `vault_notes.rs:99`; `list_notes_returns_valid_notes_and_skips_malformed_ones`.
- [x] A live issue is not duplicated — `linear.ts:396` (`liveIdentifiers`); `linearVaultMerge.test.ts`.
- [x] Default filters show the vault backlog — `linear.ts:396`; `linearVaultMerge.test.ts`.
- [x] Label filter by name — `linear.ts:396`; `linearVaultMerge.test.ts`.
- [x] Linear verbs ignore a vault row — `linearVaultRow.ts:5`, `LinearTaskDetail.tsx:81`; `linearVaultKey.test.ts`, `linearVaultRow.test.ts`.
- [x] Opening a closed vault issue — `LinearPanel.tsx:789-793` → `LinearPanel.tsx:1372`; walk 4.3 open.
- [x] Editing keeps the frontmatter — `vault_notes.rs:297-315`; `write_body_keeps_the_frontmatter_bytes_identical`.
- [x] Promoted note read-only — `vault_notes.rs:178`; `write_body_refuses_a_promoted_backlog_note`.
- [x] Closed note cannot be written — `vault_notes.rs:303-311`; `write_body_refuses_a_closed_note`.
- [x] Path outside the Linear folders refused — `vault_notes.rs:254-279`; traversal and symlink tests.
- [.] Esc leaves edit mode, detail stays open — `LinearVaultDetail.tsx:159-162`; pure-helper test only. It fails from the search panel (Important above).
- [x] Esc in the terminal is not taken — `LinearVaultDetail.tsx:174`; `linearVaultDetailKeys.test.ts`.
- [x] Live-issue note refused — `mod.rs:340-349`, `:403`; `live_identifier_guard_refuses_a_note_of_a_live_issue`.
- [x] Issue that left Linear stays editable — `mod.rs:345`; `live_identifier_guard_allows_a_note_whose_issue_left_linear` (set only).
- [x] Vault row shows no Linear controls — `VaultIssueRow.tsx:15-66`; `linearVaultRow.test.ts`.
- [x] Note changed since loaded — `vault_notes.rs:302-305`, `LinearVaultDetail.tsx:150`; `write_body_refuses_when_the_file_changed_since_it_was_loaded`.

### Harness entropy check

- Speculative abstractions: `resolveVaultDetailKey` returns `close` and `save`, which no caller handles (see the first Important).
- WHAT-comments: none found in the added code.
- New dependencies: none.

### Verdict

FAIL — Path handling is sound and the frontmatter splice is safe. No security finding crosses a boundary. Three Important key and focus defects remain. Ctrl+S outside the editor triggers another tab's file save. Esc from the CodeMirror search box discards the edit. Switching between the two details leaves the new card unfocused. Fix those before the walk (tasks 4.2/4.3).

## Fixes

1. Ctrl+S outside the editor (adversarial Important): fixed. The detail handles `save` in a capture-phase listener; the global `save-file` handler returns early while `vaultDetailOwnsSave` is true (new `linearVaultDetailModeAtom`).
2. Esc in a nested popup (adversarial Important): fixed. `isNestedPopupTarget` and `targetInNestedPopup` added; `data-floating-popup` now follows focus-within of the editor host, so FloatingPanel's capture Esc leaves the search panel alone.
3. Focus when switching details (adversarial Important): fixed. `linearDetailIssueIdAtom` is a derived atom over a base atom (same public API); both directions arm their close-focus suppression, consumed by the closing detail's focus-restore.
4. Loading state: fixed (ProgressBar and "Loading…").
5. Listing error: fixed. `linearVaultErrorAtom`, inline alert in `LinearPanel`, rows cleared before awaiting (also covers the workspace-switch nit).
6. VaultIssueRow `aria-selected` and title Tooltip: fixed.
7. Editor selection rules: fixed.
8. Read-only reason: fixed ("Read-only: closed issue", "promoted to FRI-n", "issue is live in Linear").
9. Draft loss: fixed. Same target keeps its object; theme change reconfigures a Compartment; `leaveEdit` is a no-op while a save is in flight.
10. Group keys: fixed. `project:<id>`/`assignee:<id>` kept when a mirror entity matches; MODIFIED delta added for the "Folded groups persist" requirement allowing `vault-project:<name>` and `vault-assignee:<name>`.
11. docs/patterns.md: fixed (`V` and `M` in §1.5 and §8).
12. tasks.md 2.1 and 3.1 wording: fixed.
13. `stale = 0` SQL: fixed. `src-tauri/src/linear/live_identifiers_tests.rs` runs the real migrations in memory and proves a stale row is excluded and a live one included.
Nit "Mod-s matches event.key in CodeMirror": no_change_needed as a separate item; the CodeMirror keymap was removed and the detail's listener uses `event.code`.
