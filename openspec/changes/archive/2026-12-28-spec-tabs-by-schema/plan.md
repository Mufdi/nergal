# Plan: spec-tabs-by-schema

## Decisions

```mermaid
flowchart TD
  A[schema name in .openspec.yaml] --> B{safe name, not spec-driven-impl, definition readable}
  B -- yes --> C[declared artifacts that exist, then the rest in default order]
  B -- no --> D[default order, Specs last]
```

1. **Source of the order: the project's schema definition.** Alternative: a fixed table in the app. It gives a custom schema the wrong order (tasks before plan).
2. **Schema name: parsed from `.openspec.yaml`.** Alternative: derive it from the files. A custom schema and a half-written change defeat that. No fallback to the `schema:` of `config.yaml`: old changes without `.openspec.yaml` predate it.
3. **The files decide which tabs exist.** The schema only orders them. Alternative: a disabled tab for each missing artifact. The panel shows none today.
4. **`spec-driven-impl` uses the default order.** Its definition puts specs second, and the proposal keeps today's order.
5. **The backend sends the ordered keys in a new field `tabs`.** `artifacts` stays unchanged for `openspec.list` consumers. Alternative: order in the webview, which needs a second command to read the definition.
6. **Active tab: derived on each render, never written as a default.** Alternative: today's effect that stores a fallback. It would turn a default into a remembered tab.
7. **A single-spec panel keeps its tab choice in its own panel tab data (`subTab`).** Reopening a closed panel restores it, as for every tab; a panel opened from the list starts without it. Alternative: drop it in the reopen path, a special case for one tab type. Alternative: local state, lost on every panel switch. Alternative: a second key in the shared map, which outlives the close.
8. **The spec panel remounts per session: `key={sessionId}` on `SpecPanel`.** Choice, selected spec, change list and pending reads start clean. It keeps the reason the wrapper stays mounted, which is to follow the live session (`src/components/layout/RightPanel.tsx:556-559`). Alternative: reset each piece of state on a session change, which is easy to miss.
9. **No YAML dependency.** Strip quotes from the schema name before the character check. Read the `generates:` values at the smallest indentation where that key occurs. Deeper lines belong to instruction text. Strip quotes from the values. `<stem>.md` maps to that stem, a value starting with `specs/` maps to `specs`, anything else is skipped.

## Verified codebase facts

- The listed change has `name, status, created, artifacts, specs` (`src-tauri/src/commands/openspec.rs:17-23`).
- `.openspec.yaml` is read only for `created:` (`src-tauri/src/commands/openspec.rs:38-51`). No schema is read today.
- Artifacts are every top-level `*.md`, ordered proposal, design, implementation, tasks, then by name (`src-tauri/src/commands/openspec.rs:53-78`).
- Active and archived changes share the scan (`src-tauri/src/commands/openspec.rs:137-162`). `_master` is built apart (`src-tauri/src/commands/openspec.rs:185-193`).
- `openspec.list` serializes the same struct (`src-tauri/src/ctl/commands/git_files/openspec.rs:26-34`). Its test checks only name, status and master specs (`src-tauri/src/ctl/commands/round2_conformance_tests.rs:208-231`).
- The panel builds tabs from `artifacts` and appends `specs` (`src/components/spec/SpecPanel.tsx:412-422`).
- The default tab is `proposal`, or `specs` for master and single-spec tabs (`src/components/spec/SpecPanel.tsx:74-75`).
- The fallback effect stores the first artifact, ignores a remembered `specs` and guards an empty list (`src/components/spec/SpecPanel.tsx:113-115`).
- The remembered tab wins over the single-spec default (`src/components/spec/SpecPanel.tsx:75`).
- A click on a spec opens its own panel tab with `specPath` (`src/components/panel/SpecListView.tsx:148-156`), with its own `SpecPanel` (`src/components/layout/RightPanel.tsx:470-474`).
- Only the active panel tab is mounted (`src/components/layout/RightPanel.tsx:225`), so component state does not survive a panel switch.
- Opening an existing panel tab id only activates it and keeps its data (`src/stores/rightPanel.ts:170-181`).
- Tab ids carry no session and the wrapper is keyed by tab id alone, so the panel outlives a session switch (`src/components/panel/SpecListView.tsx:151`, `src/components/layout/RightPanel.tsx:474`).
- A closed tab keeps its `data`, and reopening restores it (`src/stores/rightPanel.ts:225`, `src/stores/rightPanel.ts:357-361`).
- A list without the change leaves `change` null (`src/components/spec/SpecPanel.tsx:109-116`). The existing message is in `src/components/spec/SpecPanel.tsx:667-671`.
- `SpecContentWrapper` is private to `RightPanel.tsx` (`src/components/layout/RightPanel.tsx:554-566`).
- The tabs of the active session are readable from `activeTabsAtom` (`src/stores/rightPanel.ts:121`).
- The panel loads the active tab before the change list arrives (`src/components/spec/SpecPanel.tsx:382-393`), and nothing drops a stale response.
- `Shift+Left/Right` cycles the `tabs` array, so it follows the new order (`src/components/spec/SpecPanel.tsx:439-447`).
- The tab bar is hidden with one tab (`src/components/spec/SpecPanel.tsx:573`).
- Annotation counts key on `<change>/<tab>.md`, so `plan` needs nothing new (`src/components/spec/SpecPanel.tsx:167`).
- The remembered tab is per change name and in memory only (`src/stores/rightPanel.ts:385`).
- `SpecListView` reads no artifact names (`src/components/panel/SpecListView.tsx:83-85`). "Open in IDE" passes the current path through (`src-tauri/src/commands/files.rs:200-210`).
- Component tests use happy-dom and Testing Library (`docs/conventions.md:28-38`). The panel imports `invoke` from the Tauri core package (`src/components/spec/SpecPanel.tsx:7`), so mock that module.

## Execution order

1. `src-tauri/src/commands/openspec.rs`: add `pub tabs: Vec<String>` to the struct. `scan_change_dir(dir, status, openspec_dir)` fills it. `_master` gets `["specs"]`. Tests go in a new `src-tauri/src/commands/openspec_tabs_tests.rs` and go through `scan_change_dir` with temporary directories. The archived scenario goes through `openspec_list_core` (`src-tauri/src/commands/openspec.rs:121-124`): an in-memory database (`src-tauri/src/db/mod.rs:211`), a workspace (`src-tauri/src/db/workspaces.rs:6`), a session (`src-tauri/src/db/sessions.rs:6`) and `set_workspace_openspec_dir` pointing at the temporary directory. Risk: the name builds a path. Validate it before the join.
2. `src/components/spec/SpecPanel.tsx`: add `tabs: string[]` to the interface and build the bar from it, `specs` keeping its label, icon and count. Give `plan` an icon other than the default one.
3. Same file, active tab. New prop `tabId`. The chosen value is `subTab` of that panel tab for a single-spec panel, else the shared map entry. A tab switch writes to the same place. The default is `specs` for master and single-spec panels, else `tabs[0]`. A chosen value that is not in a non-empty `tabs` yields the default. With an empty `tabs`, the default stays `proposal`, as today. Remove the fallback effect.
   - Load nothing until the list settled. A settled list without the change, or a failed list, renders the existing "moved or archived" message before any tab content.
   - The load effect drops the response of a load that it replaced: content, error and loading stay untouched.
   - Move `SpecContentWrapper` to a new `src/components/spec/SpecContentWrapper.tsx`, so a test can render it. It passes `tabId` and `key={sessionId}` to `SpecPanel`.
4. `src/stores/rightPanel.ts`: add one action that sets `data.subTab` on a panel tab of the active session.
5. `docs/patterns.md:212`: no change; the cycling contract holds.

## Builder coordination

Group A is Rust (tasks 1 to 3). Group B is the panel (tasks 4 to 7). They share only the field name `tabs`. Another change may edit nearby code in other worktrees; none edits these files today.
