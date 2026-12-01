## Context

The Linear panel renders from the SQLite mirror only (`refreshLinearMirror`, `src/stores/linear.ts:646-659`), filtered client-side (`LinearPanel.tsx:379-449`). Since 2026-11-20 a daily sweep (`linear-vault` skill, outside this repo) moves every non-live issue to a vault note `Projects/<project>/Linear/FRI-n.md` with a flat YAML frontmatter (scalars, lists as `  - "x"`) and the issue body below it. The vault root is per workspace (`ObsidianConfig.vault_root`, `src-tauri/src/obsidian/config.rs:7`). Nergal reads vault notes (`read_vault_note`, `commands/obsidian.rs:520`) but has no command that edits a note body. Facts with line refs: `implementation.md`.

Settled with the user (2026-12-01): no promote from the panel (CLI only); the switch key is `V` inside the panel zone, remembered like show-completed; editing uses a markdown editor inside the detail (`M`, `Ctrl+S`, `Esc`).

## Goals / Non-Goals

**Goals:**
- See backlog and closed history next to live issues, keyboard-first.
- Edit the body of backlog and triage notes without touching the frontmatter, following the sweep's mutability rules (`Wiki/Linear.md`).

**Non-Goals:**
- State changes, promote, comments or any Linear verb on vault notes.
- Opening a vault note as a document tab.
- A general YAML parser or editing frontmatter.

## Decisions

### D1. Vault issues are a separate list merged in the panel

- Chosen: a backend command returns `VaultIssueView` rows; the frontend maps them into the panel's row model with a `source: "vault"` marker and a synthetic group key per status (`vault-state:<status>`), ordered after live states by status type. Mirror ids win on duplicates.
- Alternative: import vault notes into the mirror tables. It mixes two sources of truth and the mirror sync would have to ignore them.
- Alternative: a separate "Vault" panel. Splits the same issue history across two places; the issue asked for one panel with a switch.

### D2. Read the vault from the active workspace's config

- Chosen: the command takes the active workspace id and resolves `vault_root` with the existing `obsidian::config::resolve`. No vault → empty list plus a notice.
- Alternative: a new global "Linear vault path" setting. Duplicates configuration the user already has.

### D3. Minimal frontmatter reader for the sweep's format

- Chosen: a small parser for the block between the first two `---` lines that reads `key: value` scalars (quoted or bare) and `  - "item"` list entries, enough for the keys the panel needs. Unknown shapes are ignored; a missing closing delimiter makes the note invalid (skipped).
- Alternative: add `serde_yaml`. A new dependency (and `serde_yaml` is deprecated) for one known, machine-written format.

### D4. Body writes splice text, never re-serialize

- Chosen: on save the backend re-reads the file, checks that its content hash equals the hash returned at load, re-checks editability from that same content, keeps the bytes up to and including the closing `---` line unchanged, appends the new body, and writes atomically (`atomic_write::write_atomic`). The target path is built from the vault root, a project directory read from the listing, and an identifier matched against `^FRI-\d+$`, then canonicalized and checked to stay under `<vault_root>/Projects/*/Linear/`.
- Alternative: write through the Obsidian CLI. Nergal never shells out to it today, and it adds a dependency on the app running.
- Alternative: last-writer-wins without the hash check. It would silently drop an edit made in Obsidian while the detail was open.

### D5. Editor reuse

- Chosen: CodeMirror 6 with `markdown()`, the setup the scratchpad editor already uses (`src/components/scratchpad/ScratchpadEditor.tsx:117`). `M` enters edit mode only for editable notes; `Ctrl+S` saves; `Esc` leaves edit mode without saving.
- Alternative: a plain textarea. Loses markdown highlighting that every other editor in the app has.

```mermaid
flowchart LR
  V[V key in panel] --> S{linear_show_vault}
  S -- on --> L[linear_vault_list_issues ws]
  L --> R[vault_root/Projects/*/Linear/FRI-*.md]
  R --> P[parse frontmatter + body + hash]
  P --> M[merge with mirror rows, mirror wins]
  M --> D[Enter: vault detail, read-only body]
  D -- M on backlog/triage, not promoted --> E[CodeMirror editor]
  E -- Ctrl+S --> W[linear_vault_write_body id, body, hash]
  W --> C{same hash, editable, path under Linear/}
  C -- yes --> A[splice body after frontmatter, atomic write]
  C -- no --> X[refuse, notice]
```

## Risks / Trade-offs

- [The sweep's frontmatter format changes] → the parser reads only scalar and list lines; a changed shape drops fields, not notes, and fixture tests pin the current format.
- [Writing in the user's vault] → only bodies of editable notes, after a hash check, atomically, inside `Projects/*/Linear/`.
- [Hundreds of notes] → one directory walk per refresh of the switch, files are small; read only when the switch is on.
- [The sweep later rewrites wikilinks in an edited backlog note] → the sweep's own link pass updates its stored hash; editing an unlocked backlog note raises no sweep alert (verified in the sweep script).

## Revision 1: iprev round 1

- **Verbs and keys.** Vault rows carry `data-vault-issue-id`, never `data-issue-id`, so the Linear verb listener (`LinearTaskDetail.tsx:76-135`, which falls back to the selected row's `data-issue-id`) cannot act on them; it also ignores events while the vault detail is open. `onOpen` branches to the vault detail. The panel's `keyListenerActive` also checks the vault detail atom.
- **Filters (decided, reversible UI).** Assigned-to-me and the team filter do not hide vault rows: backlog notes are mostly unassigned, and the sweep writes the assignee's display name while the viewer field holds the full name. Project and label filters match by name. Project and assignee grouping use the note's values; cycle grouping puts vault rows in a "Vault" group.
- **Dedup by identifier.** A vault note is dropped when its `id` equals a mirror issue's `identifier` (the mirror `id` is a UUID).
- **Fresh read.** A new command reads one note (body, properties, hash) when the detail opens; the listing returns properties and no body.
- **Esc.** `FloatingPanel` closes on a capture-phase `Escape` (`FloatingPanel.tsx:178-196`); edit mode marks the editor with the existing `data-floating-popup` escape hatch so `Esc` reaches the editor, which leaves edit mode.
- **Save key.** `M` focuses the editor; save is a CodeMirror `Mod-s` keymap, so the global `save-file` shortcut never reaches another tab's editor.
- **Commands.** All three commands are `async` and run file work in `spawn_blocking`; the vault root comes from the existing `resolve_vault_root` (`commands/obsidian.rs:446-454`), with the DB lock released before file I/O.
- **Live issue guard.** The write command refuses an id that is an identifier in the mirror.
- **Workspace switch.** `refreshLinearVault` drops a response whose workspace is no longer active.
- **Symlinks.** The write targets the canonical path, so a symlinked note keeps its link.
- **Rollback.** The config field is additive; reverting the binary is safe. A saved body has no undo in Nergal: Obsidian's file recovery or the vault's git restores it. The editor keeps the loaded body until save, and `Esc` discards edits.

## Revision 2: iprev round 2

- **Live-issue guard.** The write guard matches only non-stale mirror rows (`identifier = ? AND stale = 0`): the mirror keeps stale rows of swept issues indefinitely (`mirror.rs:239-286`, `poller.rs:384-388`), and the panel already hides them.
- **Own row component.** Vault rows render through a `VaultIssueRow` with no `StatePicker`, no `RowAction` buttons and no closed-out badge, so neither keys nor the mouse reach a Linear verb or a state change.
- **Pipeline.** The existing `useMemo` (`LinearPanel.tsx:379-449`) keeps filtering only mirror issues. `mergeVaultRows` filters vault rows on their own rules and returns them with their group key; the panel concatenates both lists before `groupIssues`, which uses the provided key for vault rows. In project grouping a vault row resolves its project name to the mirror project id (`project:<id>`) and falls back to `vault-project:<name>`. The hidden-states popover (`linearHiddenStatesAtom`, keyed by normalized state name) also hides vault groups with the same normalized status name.
- **Esc.** `data-floating-popup` is bound to the editor's focus (pattern of `ClickUpTaskView.tsx:1306`), and the vault detail handles `Esc` itself while in edit mode, so the key always leaves edit mode whatever holds focus.
- **One detail at a time.** Opening either detail clears the other atom. `linearVaultDetailAtom` stores the `workspaceId` it was opened with, and saves use it.
- **Save in flight.** `Mod-s` is ignored while a save is pending; after a save the detail reloads the note and its new hash.
- **Typed vault root.** A public helper returns `Result<Option<PathBuf>>`: `None` means no vault configured (`vault_configured: false`); a DB or lock error is an error, not the no-vault notice.

## Revision 3: iprev round 3 (round cap reached; fixes folded in without a fourth round)

- **Invariant for Esc:** in edit mode, `Esc` never closes the detail and never discards text silently; it only leaves edit mode. Mechanism: the vault detail passes `FloatingPanel` an `onClose` that, in edit mode, leaves edit mode instead of closing, so the capture-phase listener (`FloatingPanel.tsx:178-196`) cannot close the card whatever holds focus. The detail's own `Esc` and `M` handling acts only when `event.target` is inside the card, and `M` never inside a field or editor, so keys typed in the terminal are untouched.
- **Fold, not filter.** Vault rows carry `stateName` and `stateType` from the note, so `isGroupFolded` / `foldedByStateFilter` (`src/lib/linearFold.ts`) fold closed and hidden vault groups with the existing header, count and peek. Vault rows feed `stateFilterOptions`, so vault-only states (Shipped, Canceled, Duplicate) appear in the popover.
- **Group order and merge.** In state grouping a vault row joins the mirror group of the same normalized state name when one exists; otherwise it gets a `vault-state:<name>` group carrying its state, ordered by the existing `compareStates` (`RANK_BY_TYPE`, `linearStateOrder.ts:20-29`). The rows keep their vault marker inside a shared group.
- **One detail at a time.** Opening the vault detail clears `linearDetailIssueIdAtom`; an effect in `LinearVaultDetail` closes the vault detail when `linearDetailIssueIdAtom` becomes non-null, so the existing setters (`TopBar.tsx:391`, `LinearPanel.tsx:284`, `LinearConfirmDialogs.tsx:33`, `LinearClosureDialog.tsx:60`) need no change.

## Revision 4: walk findings (2026-12-01)

The user walked the panel and asked for four changes. (1) `T` opens a vault issue as a right-panel tab, like a Linear issue; the spec no longer lists "open as tab" among the verbs a vault row ignores. The tab is its own tab type keyed by workspace, project dir and issue id, and reuses the vault detail body, so `M` editing and the read-from-disk rule hold in both places. (2) The vault detail uses the Linear detail's card size, resize behavior and layout, so the two look and size the same. (3) The vault marker becomes the Obsidian icon. (4) That icon is also a button, and the bare key `O` (free in the Linear zone) opens the note in Obsidian through the existing `openInObsidian` helper; the detail and the tab get the same button with its `O` hint. `T` and `O` act only in view mode, so typing them in the editor inserts the letter.

## Revision 5: walk round 2 (2026-12-01)

The user walked Revision 4 and found four gaps.

1. **Row tab button.** `VaultIssueRow` renders the same "Open as tab (T)" icon button as the Linear row (same icon, tooltip, placement), beside the Obsidian icon, and its click calls the existing open-tab action without opening the detail. Alternative: a shared row-action component for both rows; rejected because the vault row deliberately has none of the Linear row's verbs.
2. **Detail keyboard nav.** The next-key computation of `LinearTaskView`'s cursor moves into a pure helper, `nextNavKey(keys, current, direction)` in `src/stores/detailNavCursor.ts`, used by both details; Linear behavior does not change (no cursor or missing cursor goes to the first key, clamped at the ends, empty list gives `null`). The DOM glue (`[data-nav-key]` in DOM order, `data-nav-selected`, click moves the cursor and refocuses the container, ignore TEXTAREA/INPUT and nested popups, `scrollIntoView` nearest) stays per component because it is tied to each card's refs. The vault side maps a key to an action through a pure `vaultNavAction(key, { editable, inTab })` in `linearVaultDetailKeys.ts`, with keys `open-tab`, `obsidian` and `edit`; the cursor is inactive in edit mode. Alternative: replicate the Linear math inline; rejected because it duplicates logic that cannot be unit tested where it lives. Alternative: a full shared hook; rejected to avoid touching Linear's picker and history handling.
3. **Bottom resize corners.** The corner handles of `FloatingPanel` are absolutely positioned with no z-index, so the vault body's `HintBar` (`z-10`, full width at the bottom) paints over the bottom two. The fix keeps the handles above the body in the panel (or removes the overlap), so the Linear detail and every other panel are unaffected.
4. **Focus after Esc.** Leaving edit mode unmounts the focused CodeMirror editor, so focus falls to `body`; the panel's Esc handler requires containment, and the detail's keys need focus inside the card. `leaveEdit` returns focus to the card container once the editor is gone.

