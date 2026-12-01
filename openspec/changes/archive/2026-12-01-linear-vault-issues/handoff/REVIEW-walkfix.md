# Review: FRI-598 walk-fix (1d756a2e..e60e923f)

tsc is clean and `vitest src/stores` passes (368 tests).

## Important

1. src/components/linear/LinearVaultDetail.tsx:20-24 (PANEL_ID "linear-vault-detail"). Size parity fails for users with a saved geometry.
   - The Linear detail persists under "linear-issue-detail" (LinearTaskDetail.tsx:39). The vault card keeps its own key.
   - The old card defaulted to 720x600 with minimums 520x360. A row saved by the old card (for example 720x600) loads through `Math.max(saved, MIN)` and stays smaller than 780x660.
   - Fix: use panel id "linear-issue-detail" in the vault detail, so both cards share one geometry row. Export the id, defaults and minimums from one module and import them in both files.
   - `inCard` derives from PANEL_ID, so it follows the change. The two floating cards never mount together, because the vault detail closes when the Linear detail opens.
   - If sharing is unwanted, rename the key (for example "linear-vault-detail-v2") so the old row is ignored.

2. Resize cause: no code difference found.
   - The old card passed the same FloatingPanel props as the Linear detail: geometry, onGeometryChange, minWidth and minHeight. The corner handles live inside FloatingPanel.
   - The new card uses the same props, the same defaults and the same minimums, so it resizes as the Linear detail does.
   - The diff does not show why the old card felt fixed. Confirm at the walk by dragging a corner after the fix in finding 1.

## Nits

3. src/components/linear/LinearVaultNote.tsx:101-111. The load effect calls `setMode("view")` on mount. For the tab variant that writes `linearVaultTabEditingAtom = false`.
   - Opening a second vault tab while another one is editing unblocks the global save shortcut for the first.
   - Fix: reset the atom only in the unmount cleanup, and skip the initial `setMode("view")` call for the tab variant.

4. src/components/linear/LinearVaultNote.tsx:263-345 (`PropertiesRail`). It is a look-alike of the Linear rail, not the canonical component.
   - Classes and section order match the Linear rail. `SectionCaps` and `ToolbarAction` are reused.
   - Linear's rail is bound to the issue controller, so this duplication is acceptable. Re-check the card padding at the walk.

## Checked, no issue

- Layout: modal uses the same aside (w-48, order-2) and main structure. The tab uses the same max-w-3xl column as the Linear issue tab.
- Keyboard:
  - T and O use `event.code`, no modifiers, and only in view mode outside fields (`resolveVaultDetailKey`).
  - Tab handling requires the target inside the tab wrapper. T is excluded inside the tab.
  - LinearTaskDetail blocks all verbs while the vault detail is open, so there is no double handling.
  - On a Linear row, T keeps its behavior and O returns early. Vault rows carry no `data-issue-id`.
  - The tab unmount cleanup resets `linearVaultTabEditingAtom`.
- Backend `linear_vault_note_path`:
  - It runs through `vault_blocking`, like its siblings, and is registered in lib.rs.
  - `resolve_note_path` canonicalizes the path. It requires `Projects/<dir>/Linear/FRI-n.md` inside the canonical Projects folder, so a symlink that escapes is rejected.
  - It reads no file contents and uses no unwrap or expect.
- Row Obsidian button: `stopPropagation`, aria-label "Open in Obsidian", `tabIndex=-1` (keyboard users use `O`), and the codebase Tooltip.
- Comments are WHY-only. UI copy is English. No machine paths, TODO or FIXME found in the diff.

## Resolution (2026-12-01)

- 1 fixed: the vault detail reads and writes the Linear detail geometry row (shared constants in src/components/linear/linearDetailGeometry.ts); both cards re-read it when they open. The DOM panel id stays distinct.
- 2 resize: no code cause found; checked at the walk (5.4).
- 3 fixed: the load effect resets the tab editing flag only when this tab was editing.
- 4 accepted: PropertiesRail stays a local copy because the Linear rail is bound to the issue controller; padding checked at the walk.
