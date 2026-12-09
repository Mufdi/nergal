## Context

Both panels show the row action buttons with `hidden group-hover:flex group-data-[nav-selected=true]:flex` (`src/components/linear/LinearPanel.tsx:1928`, `src/components/clickup/ClickUpPanel.tsx:1310`). ClickUp also hides the list name on the cursor (`ClickUpPanel.tsx:1305`). The verbs and their keys are named in `LINEAR_ACTION_LABELS` (`src/stores/linear.ts:630`) and `CLICKUP_ACTION_LABELS` (`src/stores/clickup.ts:380`). The sidebar's fixed footer uses `HintBar`/`Hint` (`src/components/ui/hint-bar.tsx`) fed by a pure list (`src/lib/sidebarHints.ts`).

## Goals / Non-Goals

**Goals:** icons on hover only; a fixed footer per panel whose keys match the handlers.

**Non-Goals:** changing any key binding; the sidebar's armed/unarmed footer logic (these footers are always on while the panel shows a list).

## Decisions

### D1. Row classes in a pure module, without the `nav-selected` variants

The row action container and the ClickUp list-name classes move to `src/lib/panelRowClasses.ts` as exported string constants without `group-data-[nav-selected=true]` variants; both panels import them. Vitest runs in node without a DOM (`vitest.config.ts:13`), so the classes are tested as strings. Hover keeps `group-hover:flex`. The stale WHY comments at `LinearPanel.tsx:1926-1927` and `ClickUpPanel.tsx:1301-1303` are rewritten.

- Alternative: hide the icons only while the last input was a key press. Rejected: extra state for no gain; hover still works the moment the mouse moves.

### D2. Footer content from the handlers' own key lists

The verb handlers live in `LinearTaskDetail.tsx:93` and `ClickUpTaskDetail.tsx:80` as local `VERB_KEYS` arrays. They move to `src/lib/linearVerbs.ts` / `src/lib/clickupVerbs.ts` as exported maps `{ code, key, label }[]`; the handlers and the hint lists read the same map, so the footer cannot drift. Exact footer lists:

- Linear: `↑/↓` move, `Enter` open, `T` tab, `S` send, `W` worktree, `P` pin, `B` bind, `R` re-inject, `C` close out, `V` vault. `O` is left out: it acts on vault rows only (`LinearTaskDetail.tsx:137`).
- ClickUp: `↑/↓` move, `Enter` open, `T` tab, `S` send, `W` worktree, `P` pin, `B` bind, `R` re-inject, `C` close out, `O` open in browser.

Conditional verbs (`R` needs a bound or pinned row, `C` needs a bound row in ClickUp and an active session in Linear, `O` needs an https URL) stay listed: the footer names the key, the handler decides whether it applies. The footer renders below the scroll container, outside it, so it never scrolls.

- Alternative: hard-code the hints in JSX. Rejected: no test could catch a footer that drifts from the handlers.

### D3. Visible with a list, sized by width

The footer shows when the panel is not loading and lists at least one row (`!isLoading && visibleCount > 0`); an empty list ("No issues") shows no footer. A sync-error banner does not hide it, since the list stays usable. Width bands reuse `hintWidthBand` (`src/lib/sidebarHints.ts:44`): `full` shows labels, `keys` shows keys only, `hidden` shows nothing. That bounds the `HintBar` wrap (`hint-bar.tsx:8`) to one or two lines.

## Risks / Trade-offs

- [The footer takes one or two lines from the list] → Bounded by the width bands; the sidebar pays the same cost.
- [ClickUp is frozen] → Exception approved by the user on 2026-12-09; the change is CSS plus a footer, no API work.
