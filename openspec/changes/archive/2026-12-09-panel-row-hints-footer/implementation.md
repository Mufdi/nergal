## Verified codebase facts (do not re-assume)

- Linear row actions: `src/components/linear/LinearPanel.tsx:1926-1928` (`hidden shrink-0 items-center gap-0.5 group-hover:flex group-data-[nav-selected=true]:flex`).
- ClickUp list name and row actions: `src/components/clickup/ClickUpPanel.tsx:1301-1310`.
- Linear list handler: `LinearPanel.tsx:675-850` (↑/↓ also without modifier at `:775`, Enter, Space subtree `:756`, ←/→ groups `:802`, Ctrl+C copy `:690`, A/H/E `:737`, V vault `:722`, Shift+←/→ view `:373`). Linear verbs: `LinearTaskDetail.tsx:90-180`, `VERB_KEYS` at `:93`; `O` is vault-only (`:137`); `R` conditional (`:167`), `C` needs an active session (`:173`).
- ClickUp list handler: `ClickUpPanel.tsx:453-610` (no verbs there). ClickUp verbs: `ClickUpTaskDetail.tsx:78-118`, `VERB_KEYS` at `:80`; `R` conditional (`:107`), `C` needs a bound row (`:109`).
- Labels: `LINEAR_ACTION_LABELS` (`src/stores/linear.ts:630-640`), `CLICKUP_ACTION_LABELS` (`src/stores/clickup.ts:380`).
- Vitest runs in node, `src/**/*.test.ts` only (`vitest.config.ts:13`); row components are not exported (`LinearPanel.tsx:1636`, `ClickUpPanel.tsx:1070`).
- Loading states live inside the scroll containers (`LinearPanel.tsx:1363`, `ClickUpPanel.tsx:866`); the ClickUp sync error is a banner above the list (`ClickUpPanel.tsx:851`).
- `docs/design.md:306-307` lists the `HintBar` consumers.
- Shared footer components: `src/components/ui/hint-bar.tsx` (`HintBar`, `Hint`); sidebar example `src/components/layout/Sidebar.tsx:249-258` and the pure list `src/lib/sidebarHints.ts`.

## Plan

1. `src/lib/panelRowClasses.ts`: `ROW_ACTIONS_CLASS` (`hidden shrink-0 items-center gap-0.5 group-hover:flex`) and `CLICKUP_LIST_NAME_CLASS` without `nav-selected` variants; `LinearPanel.tsx`, `VaultIssueRow.tsx` and `ClickUpPanel.tsx` use them; the two stale comments are deleted.
2. `src/lib/panelVerbs.ts`: neutral `PanelVerb` (`vaultOnly?`) and one base verb list with per-panel overrides; `src/lib/linearVerbs.ts` (O is `vaultOnly`, label "Obsidian") and `src/lib/clickupVerbs.ts` build on it; `LinearTaskDetail.tsx` and `ClickUpTaskDetail.tsx` derive `VERB_KEYS` from them.
3. `src/lib/linearHints.ts` (`linearHints({ showVault })`: nav, non-vault verbs, `v` vault, then `o` Obsidian only with the vault switch on) and `src/lib/clickupHints.ts`; `src/lib/panelHints.ts` `hintAriaLabel` names each key for screen readers.
4. `src/components/ui/PanelHintFooter.tsx` owns the `ResizeObserver` and `hintWidthBand` mode; it renders after the scroll container when not loading, a row is visible and the list keys are active (Linear `panelListKeysActive`, ClickUp no detail open and not `holdingForUser`).
5. `docs/design.md`: both panels in the `HintBar` consumers, and a hover-only note in the row-affordance section. English copy.

## Edge cases

- Vault rows in Linear show no verb buttons already; the footer still lists the Linear verbs (they act on mirror rows).
- Loading, empty list and "not configured" states render no footer; the sync-error banner keeps it.
