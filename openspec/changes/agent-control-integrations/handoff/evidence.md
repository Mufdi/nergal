## Build (FRI-700, frontend)

Built against the six locked Red files (55 tests). Full `pnpm test` is 287 files / 2572 tests green and `tsc --noEmit` is clean.

- `src/lib/keymap.ts`: `validateCombo` failures now carry `kind` (`invalid`, `reserved`, `collision`) and `clashId` (collision only). Success is still exactly `{ ok: true }` and the reason strings are unchanged. New `canonicalKeys(keys)`: modifier order ctrl, shift, alt as `eventToKeys` emits it, chord continuation canonicalized, null when unparseable.
- `src/lib/ctl/keymapHandlers.ts`: `keymap.list` (rows `id, label, keys, default_keys, locked, overridden`), `keymap.set`, `keymap.reset`, `keymap.reset-all`. Check order in `set`: unknown_shortcut, keymap_locked, canonicalize (keymap_invalid), then the `validateCombo` kind mapped to keymap_invalid, keymap_reserved or keymap_collision. A binding equal to the default (compared canonically on both sides) removes the override. Saves only `{ keymap_overrides }`.
- `src/lib/ctl/appearanceHandlers.ts`: `theme.custom-create` (base must be a built-in, else `unknown_theme`; `primary` must match `#rrggbb`, else `invalid_args`; fonts are curated ids mapped to stacks per slot, else `unknown_font`; optional `label`), `theme.custom-update`, `theme.custom-delete` (deleting the active theme also saves `theme_mode` = its `base_id`).
- `src/lib/ctl/notificationHandlers.ts`: `notification.history` (default 50, cap 100, entries `message, type, ts`), `notification.clear`.
- `src/lib/ctl/domainRefresh.ts` and `domainRefreshRunner.ts`: domains `linear` (re-reads the mirror through `refreshLinearMirror`), `scratchpad` (`reloadTabsFromBackend`), `vault-pins` (re-reads `list_pinned_notes` for the named session, or for every session already in the map when none is named; it does not open note tabs).
- `src/lib/ctl/frontend-reasons.json`: added `keymap_collision`, `keymap_reserved`, `keymap_locked`, `keymap_invalid`, `unknown_shortcut`, `unknown_font` (`unknown_theme` and `invalid_args` were already there).
- `KeymapSection.tsx`: unchanged. The agreement test already passes against it (it validates through `validateCombo`, uses `LOCKED_SHORTCUT_IDS` and the default-removes-override rule).

Readings chosen: `keymap.set` accepts a non-canonical combo and stores the canonical form (per the Red test); an unbindable leader continuation is `keymap_invalid`.

Left for the Rust builder or the lead:

- The three handler maps are NOT spread into `ctlHandlers` in `src/lib/ctl/handlers.ts`. `handlers.test.ts` (locked) would fail "has no handler outside frontend-commands.json" and its `EXPECTED` list lacks the nine names, and `frontend-commands.json` was off limits. When the Rust rows exist: add the nine names (`keymap.list`, `keymap.set`, `keymap.reset`, `keymap.reset-all`, `theme.custom-create`, `theme.custom-update`, `theme.custom-delete`, `notification.history`, `notification.clear`) to `frontend-commands.json`, add `...keymapHandlers, ...appearanceHandlers, ...notificationHandlers` to `ctlHandlers`, and extend `EXPECTED` in `handlers.test.ts` (additive ruling, implementation.md section 3).
- `scratchpad.editors` (internal frontend row) has no handler yet; out of this scope.
- Rust side: `ctl/bridge.rs` reads `frontend-reasons.json`, so no edit is expected for the new reasons. The `ctl:domain-changed` emitters for `linear`, `scratchpad` and `vault-pins` belong to the Rust executors.
