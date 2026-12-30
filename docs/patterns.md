# nergal — Interaction Patterns

Canonical interaction patterns: keyboard navigation, selection flows, and
reusable UI behaviors. Visual styling (colors, typography, surfaces, motion)
lives in [`design.md`](./design.md) — this file covers *how things behave*,
that one covers *how things look*. Read both before adding UI.

Every keybinding listed here must exist in `src/stores/shortcuts.ts` (the
registry) or be a documented component-local handler (§2). Shortcuts always
match on `event.code`, never `event.key` (WebKitGTK Linux bug). **Before
adding any binding, check `shortcuts.ts` for collisions** — they break flows
silently.

---

## 1. Shortcut taxonomy

### 1.1 The scoping principle

**The modifier a shortcut needs is decided by where focus lives.** The terminal
(the agent PTY) consumes bare keystrokes, so any shortcut that must fire *while
the terminal is focused* — i.e. a **global** — needs a modifier (or the leader
prefix, §1.3). A focus zone that is NOT the terminal (panel, sidebar, quake, a
modal, a floating module) does not forward bare letters to the agent, so **bare
letters are free there** for contextual verbs. This is what lets us recycle the
same letter (or even the same combo) across surfaces.

That splits every binding into two families and three scoping levels:

| Level | Where it fires | Mechanism | Examples |
|-------|----------------|-----------|----------|
| **Global / transversal** | anywhere, incl. terminal focused | `shortcuts.ts` registry (Core/Surfaces/Leader — always modified or leader-prefixed) | session switch, open panels, ship, push |
| **Modal capture** | while a `Dialog` is mounted | global dispatcher bails (`dialogOpen` guard in `useKeyboardShortcuts.ts`); the modal owns ALL keys | Ship, Merge, AgentPicker, AskUser, confirms |
| **Surface override** | while a panel / floating module owns focus | component-local handlers (§8) + selective combo recycling; true globals still pass through | ClickUp verbs, plan-review verbs, scratchpad tabs |

The difference between *modal capture* and *surface override*: a `Dialog` is a
**modal task you must finish or dismiss**, so it captures everything. A panel or
`FloatingPanel` is a **non-modal companion**, so it overrides only the keys it
claims and lets the few global/transversal shortcuts keep working.

### 1.2 Family A — global shortcuts, the 4-layer model

Registered in `shortcuts.ts`. Every entry carries a `scope` (`"global"` default,
or `"app"`) and, for leader entries, a `group` (which-key family). Pick the
layer by intent — full allocation rules, the never-bind list, and deliberate
shadows live in [`docs/shortcuts.md`](./shortcuts.md); this table is the quick
reference.

| Layer | Keys | Meaning | Rule |
|-------|------|---------|------|
| **Core** | `Ctrl+{key}` | Global + OS-mirroring | if the OS / a browser / an editor already binds it, match them (`Ctrl+1..9` sessions, `Ctrl+B` sidebar, `Ctrl+K` palette, `Ctrl+,` settings, `Ctrl+S` save, `Ctrl+W` close, `Ctrl+Enter` fullscreen, `Ctrl` with `+`/`-`/`0` text size, `Ctrl+Tab` cycle, `Ctrl+Space` leader; deliberate exceptions: `Ctrl+Ñ` focus terminal and its sibling `Ctrl+{` focus right panel, the key right of Ñ, `code: Quote`) |
| **Surfaces** | `Ctrl+Shift+{letter}` | **Open / toggle a PANEL** (nouns) | plan, diff, spec, git, right panel, file-picker, annotation mode, obsidian (`O`), revise/resolve/apply; digit row `Ctrl+Shift+1..9` jumps to indexed projects |
| **Leader** | `Ctrl+Space` then `{key}` | **ACTION verb** / secondary surface (the long tail) | two discrete presses, 2 s timeout, which-key popover after a 150 ms hesitation; flat namespace in v1 (`leader p`, `leader m`, …) — see §1.3 |
| **App-scope** | a subset of Core/Surfaces keys | yields to the agent CLI when disputed | `Ctrl+B/W/S/L`, `Alt+↑/↓` — gated by `keyboard_ownership`, §1.4 |

**Browser pages intercept a narrow chord set.** A native browser page is a
separate GTK widget, so its keys never reach the webview's key handlers. The
frontend pushes the chords Nergal owns (leader, `Ctrl+K`, `Ctrl+L`, the
`Ctrl+Tab` family, `Ctrl+1..9`, the four zone-focus chords, the
`Ctrl+Shift+{key}` surfaces, quake and shell pane, plus the eight browser
chords) and each carries a kind: `overlay` and `move` hand focus to the host,
`action` leaves it on the page. Every other chord reaches the page. Browser
chords call the browser atom actions; the rest are replayed as a `keydown` on
`document.body`, so the dispatcher's `elementOf(e.target)` guards must hold for
any target. See `docs/shortcuts.md` for the `Ctrl+Shift+R` shadow.

**Text size**: `Ctrl+-` shrinks, `Ctrl++` grows and `Ctrl+0` resets the text
of the focused terminal or right panel (the three `text-size-*` actions). Other
surfaces ignore them. See `docs/shortcuts.md` for the key matching and the
accepted shadow.

**Toasts**: bare `F6` moves the keyboard to the toast region while a toast
exists (§17). It is not a registry entry.

**Palette-only** entries (`keys: ""`, e.g. provider-status) have no keyboard
binding at all — reachable only from the command palette. The keymap editor
shows them as a fifth group alongside the four layers above.

The old `Ctrl+Alt+{letter}` tier is retired entirely (2026-07 restructure):
every action that lived there moved to the leader layer, freeing the whole
tier and dissolving the Windows `AltGr ≡ Ctrl+Alt` collision class.

### 1.3 The leader layer

`Ctrl+Space` (rebindable; OS-reserved combos rejected by validation)
opens a tmux/vim-style second-key namespace for anything that doesn't earn a
Surfaces slot: integrations (ClickUp `leader c`, Linear `leader l`, browser
`leader b`, cross-session `leader x`, files `leader shift+f`, agent activity `leader shift+a`), git actions (`leader p/m/r`), session
lifecycle (`leader n/w`, `leader shift+w`), vault (`leader q/v`), and misc
(`leader s` scratchpad, `leader o` ports, `leader k` stop the browser agent, `leader h` notifications, `leader d`
annotations, `leader t` clear tasks, `leader 0` zen, `leader e` open in IDE,
`leader g` focus the worktree-request popup, `leader shift+m` switch a markdown file tab between Source and Preview, a vault note or a spec artifact between reading and editing, or the scratchpad between live preview and source while the focus is in it, `leader j` translate the shown
document or the text of a PR guide), and session panes
(`leader ←/→` focus the neighbor pane from any zone, `leader i` open the next
tab in a new pane, `leader u` close the focused pane, which is also how a pane
session goes back to a tab).
New features are **born in the leader**; promotion to `Ctrl+Shift` requires
daily-use evidence (see `docs/shortcuts.md`).

`Ctrl+Shift+F` is find in the focused terminal (center pane or quake shell): it
opens the find bar and focuses its input, moving focus to the terminal first when
it sat elsewhere. The Files panel moved to `leader Shift+F`.

`leader .` is explicit passthrough: the *next* keystroke forwards verbatim to
the active PTY (session or quake shell, by focus zone), so every agent
shortcut nergal shadows stays reachable — worst case costs one extra prefix.
Full state-machine semantics (sloppy-chording tolerance, safe no-ops, timeout,
cancel) are documented in `docs/shortcuts.md`, not duplicated here.

### 1.4 App-scope + keyboard ownership

Config `keyboard_ownership: "nergal" | "agent"` (default `"nergal"`) decides
who wins the small set of `scope: "app"` entries (`Ctrl+B/W/S/L`, `Alt+↑/↓`).
The binding map is identical in both modes — in `"nergal"` mode nergal claims
them globally (still reachable in the agent CLI via `leader .`); in `"agent"`
mode they pass through to the PTY whenever `focusZoneAtom` is terminal/quake.
Toggle it in Settings → Keymap.

### 1.5 Family B — bare-letter verbs (surface-scoped)

Single letters, no modifier, that act on the focused surface's current item.
This is §8 — see there for the full guard contract. Used by ClickUp
(`S/W/P/B/R/C/O/T`), Linear (`S/W/P/B/R/C/T`; `V` toggles vault issues in the panel, `T` opens a vault row or the vault detail as a tab, `O` opens the vault note in Obsidian from a vault row, the detail or the tab, `M` edits the body in the vault detail and tab), Conflicts (`O/T`), PrViewer
(`A`, `V` mark the file as viewed or, in the Guide view, the open section as reviewed, `C` copy the active chunk, `Shift+C` copy the file or the open section, `U` update an earlier guide, `G` switch between the Diff and Guide views, `O` open a session on the branch, `M` merge, confirm-gated), the session diff (`V` mark the file as viewed, `C` copy the active chunk, `Shift+C` copy the diff), PR list (`O` open a session on the branch of the row), Obsidian note
(`P` pin · `O` open in Obsidian), and plan/spec review
(`A` approve · `R` revise · `C` comment · `X` clear, confirm-gated), and the
sidebar (`R` rename · `D` delete · `X` clear chats, on the keyboard-selected
session row only), and the activity drawer (`C` clears the list that holds the
cursor, `D` deletes the selected task in the tasks mini panel). Bare-letter
verbs are **NOT** registry entries; their affordance is the tooltip advertising
the letter (§6). **Entering** an engaged state keeps a modifier (annotation mode
is `Ctrl+Shift+H`) because it's triggered from *outside* the engaged surface;
once inside, the verbs go bare.

### 1.6 Navigation tiers

Three movement granularities, consistently bound:

| Tier | Keys | Mechanism |
|------|------|-----------|
| Between modules (sidebar ↔ terminal ↔ panel) | `Alt+←/→` | `shortcuts.ts`: `focus-left` / `focus-right`; inside the terminal zone with 2+ panes they walk the panes first and leave the zone only at the edge panes (`paneWalk`) |
| Between modules, straight to the panel | `Ctrl+{` | `shortcuts.ts`: `focus-panel`; acts only when the right panel is open and visible and DOM focus is not already inside it |
| Within a list (rows of the focused module) | `Alt+↑/↓` | `shortcuts.ts`: `nav-up` / `nav-down` (`scope: "app"`) |
| Between sibling views inside a panel (chips, tabs) | `Shift+←/→` | Component-local handlers (§2) |

`Ctrl+1..9` jumps to indexed sessions (in the jumped-to project while the
sidebar holds focus, else the active session's project — `numericTargetWorkspace`);
`Ctrl+Shift+1..9` jumps to indexed projects. Number keys `1–9` also jump to
indexed items inside decision modals and pickers.

Opening a session follows one placement rule (`openPlacement` in
`src/lib/sessionOpenIntent.ts`): a plain click or `Enter` opens it in the
focused pane, `Ctrl+click` or `Ctrl+Enter` opens it beside. It applies to
sidebar rows, collapsed-sidebar icons, TopBar tabs and the new-session modal.
`Ctrl+Enter` in the sidebar zone with a session row selected opens beside
instead of toggling fullscreen (`ctrlEnterOwner`); with a workspace row
selected or in any other zone it still toggles fullscreen.

### 1.7 Candidates for bare-letter migration

When you next enter these surfaces for another reason, evaluate moving their
modified actions to bare letters per §1.5: the **Git panel** (`S` stage, `P`
push, `X` discard — commit stays modified, it needs a message). Don't do it as
an isolated change.

### 1.8 User keymap overrides (Settings → Keymap)

Family A shortcuts are **remappable per user**. Defaults live in
`shortcutRegistryAtom`; user overrides live in `config.keymap_overrides`
(`{ shortcutId → keys }`, persisted in `config.json`). The merge happens once,
in `resolvedShortcutsAtom` — **every consumer reads the resolved atom, never the
raw registry**: the dispatcher (`useKeyboardShortcuts`) matches on it and the
command palette renders it. Add a new shortcut consumer the same way.

- **Locked ids** (`LOCKED_SHORTCUT_IDS` in `lib/keymap.ts`): `command-palette`
  and `session-1..9`. Structural bindings; overrides are ignored even if
  hand-edited into `config.json`, and the editor shows a lock. `leader` and
  `focus-terminal` are deliberately NOT locked (post-walk revision 2026-07-03):
  they rebind like any row, protected by the declared `RESERVED_COMBOS` bans
  (IBus, GNOME terminal/lock/workspace combos) that `validateCombo` rejects
  with the reservation as the reason.
- **Chord syntax**: `keys: "leader <combo>"` (e.g. `"leader n"`,
  `"leader shift+w"`); `comboSignature` is namespaced (leader vs global) so
  collision checks don't cross-contaminate. Leader continuations don't require
  a Ctrl/Alt modifier — the prefix already isolates the namespace.
- **Capture + validation** (`lib/keymap.ts`): `eventToKeys` turns a live event
  into a registry keys string (`event.code`, not `key`); `validateCombo`
  enforces a Ctrl/Alt modifier for global-namespace combos (bare/Shift-only
  would swallow terminal typing), rejects the declared OS/DE reservations
  (`RESERVED_COMBOS`: IBus `Ctrl+Shift+U`, GNOME `Ctrl+Alt+T/L/arrows`), and
  blocks collisions against the full effective keymap (locked included).
  Collision = warn + block, never silent reassign.
- **Capture guard**: while recording, `keymapCaptureActiveAtom` is set and all
  global keyboard consumers (the dispatcher + the Settings dialog nav handlers)
  bail so the keystroke reaches only the recorder. Set it the same way for any
  future press-to-record surface.
- **Shell pane** (`Alt+}`): opens a plain shell in `~` as a pane beside the
  focused one. While a live shell waits without a pane (it did not fit after an
  interface reload), the pane shows the oldest one instead of a new shell.
  A deliberate direct-Alt exception outside the 4-layer model, like
  `Ctrl+}` for quake: the `}` glyph is layout-dependent. Real Alt only (AltGr
  never matches); `comboSignature("alt+}")` is `null`, so the keymap editor does
  not detect collisions for it. `leader u`, `leader w` and `Ctrl+W` in the
  terminal zone close a focused shell pane and kill its shell (no undo). That
  close is **mode-independent**, like the quake `Ctrl+W` override: it applies
  under both `keyboard_ownership` modes, so `Ctrl+W` is not readline's
  delete-word there (`leader .` still passes a key through to the shell).
- **Special-cased shortcuts** keep working: `Ctrl+}` (quake) and `Alt+}` (shell
  pane) keep their layout-dependent dual key/code match **only at their default** — once overridden,
  the dual-match is skipped and the registry loop resolves the new combo. The
  context-local terminal-emulator overrides (scratchpad/quake `Ctrl+Tab/W/T`,
  Tab routing) are **not** registry entries and are out of remap scope.

Out of scope for v1: bare-letter §8 verbs are not remappable.

## 2. Chip-strip navigation

A horizontal strip of pill chips switches sibling views inside one panel.
Canonical implementation: `src/components/git/chips/ChipStrip.tsx` (GitPanel:
Files / History / Stashes / PRs / Conflicts / Branches). Other instances:
`src/components/spec/SpecPanel.tsx:389` (spec tabs) and
`src/components/clickup/ClickUpPanel.tsx` (`VIEW_ORDER`: My tasks / Status /
List / Assignee — `Shift+←/→` cycles, handler at `:175`).

Exception: the Source / Preview strip of a markdown file tab (`src/components/editor/MarkdownPreview.tsx`) toggles with `leader shift+m` only, because in Source the editor uses `Shift+←/→` to select text.

Behavior contract:

- `Shift+←/→` cycles chips, wrapping at both ends.
- The handler is **component-local** (window `keydown` listener mounted with
  the panel), not in the `shortcuts.ts` registry — the binding only makes
  sense while the panel is visible.
- The handler MUST ignore events originating in editable fields: `INPUT`,
  `TEXTAREA`, `.cm-editor` (CodeMirror), `[contenteditable]`. Copy the guard
  from `ChipStrip.tsx:30-36`.
- Chips show an inline count badge when their view has items; "hot" states
  (e.g. conflicts > 0) may override colors per `design.md` §1.2.
- Each chip's `title` advertises the binding: `` `${label} (Shift+←/→)` ``.

**Decision — `useChipStripNav` hook (2026-06-06, updated 2026-06-13)**: the
Shift+arrow handler is now duplicated in **three** places (ChipStrip, SpecPanel,
ClickUpPanel, ~15 lines each). The "extract on the third instance" trigger has
fired — **extract `useChipStripNav(items, active, onSelect)`** into `src/hooks/`
and migrate all three. Deferred as accepted tech-debt (logged here); pick it up
in a refactor pass, not mid-feature.

## 3. File picker

`Ctrl+Shift+K` toggles a panel-scoped fuzzy file picker
(`toggle-file-picker` in `src/stores/rightPanel.ts`, `filePickerOpenAtom`).
Popover-as-modal surface (`design.md` §3.9), `max-w-xs`, centered. Selecting
a file opens it as a document tab.

Use this pattern (not a native dialog) whenever the user picks a *file inside
the workspace* for an in-app action.

## 4. Placeholder keymap hints

Inputs whose primary affordance is a keyboard flow embed the keymap in the
placeholder, e.g. the command palette (`Type a command…  ↑↓ navigate · Enter
to run`) and decision-modal footers (`↑↓ navigate • Enter to select • Esc to
cancel`). Rules:

- Hints live in placeholder/footer text at `text-[10px] text-muted-foreground`
  — never as always-visible labels next to the input.
- Use the glyphs `↑↓ ← →` plus key names; `Kbd` chips are for buttons and
  tooltips, not placeholders.
- Hint **bars** (a standing key legend at the bottom of a view: git chips, PR
  viewer, Conflicts, their file pickers) use `HintBar` + `Hint`
  (`@/components/ui/hint-bar`): sticky bottom, 10px labels, 10px `Kbd` chips,
  wraps when narrow. Placeholders keep the plain glyph text above. The sidebar
  workspaces card has a keyboard-armed variant (mounted only after keyboard use
  in the sidebar zone, hidden below 120 px): see `docs/design.md` § HintBar.

## 5. Keyboard navigation primitives

nergal is keyboard-first. Two systems collaborate (moved here from
`design.md` §5 — behavior, not styling):

### 5.1 Focus zones

The Workspace divides the UI into **zones** (sidebar, terminal, panel,
quake, activity). Each zone is marked with `data-focus-zone="<name>"` on a focusable
container. Keystroke handlers in zones use
`e.currentTarget.querySelector("[data-nav-item]")` to locate items.

`zone-flash` (`design.md` §4) plays when the focus zone changes, giving
visual confirmation.

The `quake` zone (the drop-down shell overlay) is deliberately **excluded
from the `alt+left/right` cycle** — it's an overlay, reached only via its
own shortcut (`Ctrl+}`, which cycles hidden→open+focus →focus →hide). It
keeps the accent-border focus convention of the other zones. The `activity`
zone (the drawer under the terminal) follows the same rules with its own
shortcut (`leader a`): it opens, takes the focus back, then closes, and
`alt+left/right` leaves it as if from the terminal.

**Dismissing an overlay returns focus to the terminal prompt.** When a modal,
floating panel, popover, or command palette is *dismissed* (Escape, backdrop
click, or its close button — not an action that intentionally moves focus
elsewhere, like opening a panel), restore the terminal:
`setFocusZone("terminal"); requestAnimationFrame(() => terminalService.focusActive())`.
The `requestAnimationFrame` defers the focus until after the overlay unmounts.
Precedents: `VaultSearchModal`, `CommandPalette` (Escape + backdrop),
`QuickCapturePanel` (`onClose`), the ports popover (`closeAndFocusTerminal`,
Escape only — its click-away dismiss is intentionally non-consuming so the
click can focus whatever it lands on). Action-triggered closes leave focus to
the action's handler.

### 5.2 Nav-item attributes

Inside any zone, list items participate in arrow-key navigation by setting:

| Attribute | Required? | Purpose |
|-----------|-----------|---------|
| `data-nav-item` | yes | Marks the element as navigable |
| `data-nav-selected` | runtime | Set/cleared by handler; styles via CSS rule in `globals.css` |
| `data-nav-expanded` | tree only | `"true"` / `"false"` for arrow-left/right collapse |
| `data-nav-chevron` | tree only | If present, arrow-left/right delegates to this child |
| `data-collapsed-icon` | collapsed sidebar icons | Opts out of the global selection tint; its cursor (a stronger background) is scoped to `[data-focus-zone='sidebar']:focus-within` so nothing stays tinted after focus leaves |
| `data-cursor-label` | collapsed sidebar icons | Text shown as a `::after` label beside the marked icon while the sidebar owns focus; hidden under the mouse so it never overlaps the tooltip |
| `data-icon-workspace-id` | collapsed sidebar icons | Workspace owning the icon; the project-jump shortcut marks the first icon of that workspace |

**The CSS rule that visualizes selection** is in `globals.css` (search for
`[data-nav-selected]`):
```
background: var(--secondary) !important;
color: var(--foreground) !important;
```

### 5.3 Modal-specific keyboard

Decision-list modals (Resume, ProjectPicker) bind their own `keydown` at
`window` level with **capture: true** — base-ui Dialog tries to intercept
Enter/Escape and we override that. They also focus a `tabIndex={0}` div with
`focus:ring-1 focus:ring-orange-500/50` so the user sees which list is active.

Every modal must respond to `Esc`; decision modals must respond to `↑↓+Enter`
and (where ≤9 options) `1–9`.

**Confirm modals** (`confirm()` from `@/lib/confirm`, rendered by the single
`<ConfirmHost/>` in Workspace) are the canonical yes/no — a promise-based
(`await confirm({...}) → boolean`) Base UI dialog matching the branch-rename
mini-modal (`TextInputDialog`): iconless, `Kbd` chips in the footer buttons.
Don't hand-roll a confirm `Dialog`, and don't reach for a bare `Dialog` when a
`confirm()` suffices. `body` renders as HTML — escape user-controlled substrings
upstream. A confirm raised by external input (agent action, deep link) passes
`enterConfirms: false`: Enter does nothing, `esc` cancels, `ctrl+enter` confirms
(its chip sits on the confirm button), and keyboard confirms wait for `confirmDelayMs` like the
button. SweetAlert2 was removed (2026-06-25); `@/lib/swal` no longer exists.

**Footer buttons carry their shortcut chip.** Cancel (`variant="secondary"`)
shows `<Kbd keys="esc" />`; the primary shows `<Kbd keys="enter" tone="onPrimary" />`
— or `ctrl+enter` for text-field / content-heavy modals (ShipDialog,
SettingsPanel, the closure dialogs). **Wire the key for real before adding its
chip — a chip that doesn't fire is a lie.** Footer uses `flex-nowrap gap-1.5`;
full surface + variant rules live in `design.md` §3.8. Canonical references:
`TextInputDialog`, `ConfirmHost`.

### 5.4 Terminal interception

The canvas terminal intercepts `keydown` at the React-pane layer **before**
forwarding input to wezterm-term. nergal shortcuts swallow the event there;
anything unclaimed reaches the agent TUI. Adding a global shortcut therefore
changes what the terminal *doesn't* receive — another reason collisions in
`shortcuts.ts` must be checked first.

### 5.5 Index-cursor over heterogeneous controls

When a surface mixes *different kinds* of controls — a colored status chip, a
date trigger, list rows, a textarea — rather than uniform list rows, use an
**index cursor** instead of real per-element DOM focus. Canonical:
`src/components/session/AgentPickerModal.tsx` (the new-session modal: agent
cards + launch-option rows + env shells). Second instance:
`src/components/clickup/ClickUpTaskDetail.tsx` (status / due / subtasks /
checklist / comment); the closure dialog (`ClickUpClosureDialog.tsx`) uses the
same cursor over its status chips + comment.

Behavior contract:

- **One focus on the container** (`tabIndex={0}`, `outline-none`), never on the
  individual items. Putting DOM focus on each element shows per-element focus
  rings — the wrong convention here (and the card itself must carry
  `outline-none` so it shows no focus outline).
- **Highlight = background, not a ring.** Plain rows highlight via the
  `[data-nav-selected]` CSS rule (§5.2 — `bg-secondary`). Elements that carry
  their *own* background (a colored status chip) can't show a bg highlight, so
  use a subtle `ring-1 ring-foreground/50` — the same affordance as
  AgentPickerModal's selected agent card border. Never an accent/orange ring
  per element.
- **The cursor is state, not DOM focus** → the scroll container won't follow
  it. Manually `scrollIntoView({ block: "nearest" })` the selected element when
  the cursor moves.
- **DOM order is the source of truth.** Read the ordered `[data-nav-key]` (or
  `[data-nav-item]`) nodes from the container and **filter to visible**
  (`offsetParent !== null`) — `display:none` hover-only buttons (e.g. an
  assignee remove button) otherwise stall the cursor on an unfocusable node.
- **Mouse keeps the cursor live.** Clicking an item moves the cursor to it and
  refocuses the container (WebKitGTK doesn't focus buttons on click), so arrows
  resume — except when clicking into a textarea/input, which keeps its focus.
- A **textarea owns its own arrows**; `Esc` inside it backs out to the
  container. A nested popup (§7) owns the arrows entirely while open.

### 5.6 Popover scroll follows the cursor

A keyboard-nav popover with a scrollable list (status-bar popovers:
`NotificationHistory`, `LocalhostPortChips` in `src/components/layout/StatusBar.tsx`)
needs the scroll to track the index cursor — §5.5's "cursor is state, not DOM
focus" means the container won't scroll on its own. Two parts:

- **Follow the cursor**: an effect keyed on `[activeIdx, open]` that does
  `popoverRef.current?.querySelector('[data-nav-selected="true"]')?.scrollIntoView({ block: "nearest" })`.
  `block: "nearest"` is a no-op for already-visible rows, so mouse-hover doesn't
  jump the list.
- **Preserve the top hints on wrap** (last→first): don't reset `scrollTop`.
  Make the hints header `sticky top-0 z-10 bg-card` and give each row a
  `scroll-mt-*` equal to the header height (e.g. `scroll-mt-7` for a `~20px`
  hint bar). `scrollIntoView` then lands the first row *below* the sticky
  header instead of clipping it.

---

## 6. Immediate tooltips — the project hover, never native `title`

Every hover tooltip in the app uses the `Tooltip` component under a
`<TooltipProvider delay={0}>` — instant + styled, **not** the OS-delayed native
`title`. This covers two cases:

**(a) Icon-only action buttons** (panel toolbars, list-row actions, chip
strips). Canonical: `TopBar.tsx`; reused in `ClickUpPanel.tsx` (`RowAction`) and
`ClickUpTaskDetail.tsx` (`ToolbarAction`).

**(b) Any truncated text.** Whenever text is `truncate`-clipped (branch chip,
cwd, status-bar segments, ClickUp/Linear list-row names, file paths), it MUST
carry the full value in a `Tooltip` — the truncation is only acceptable because
the full string is one hover away. Canonical: the git branch chip in
`StatusBar.tsx` (`max-w-40 truncate` + `TooltipContent` with the full branch).

Contract:

- A `<TooltipProvider delay={0}>` must be an ancestor. Most surfaces already
  have one (app root in `main.tsx`, or the panel root); add one wrapping the
  component root if not. Never nest providers.
- Each tooltip is `Tooltip` → `TooltipTrigger render={<el … />}` →
  `TooltipContent`. Use `render` so the SAME element (tag, className, handlers)
  is preserved and layout doesn't change.
- The tooltip text advertises the one-letter shortcut when one exists, e.g.
  `"Close out task (C) — mark done & unbind"`, `"Assigned to me (A)"`; for
  truncated text it's just the full value.
- Native `title` is reserved ONLY for non-hover a11y labels (e.g. an `<iframe
  title>` accessibility name) — never as a visible hover tooltip.

**Rows of a long list share one tooltip.** A mounted `Tooltip` holds about 50 KB
of heap, so ten per row in a list of 200 rows cost 100 MB and push WebKit towards
the kernel's limit of memory maps. Put `data-tip="…"` on the element and one
`<RowTooltip scope={rootRef} />` (`ui/row-tooltip.tsx`) in the panel root.
Canonical: `LinearPanel.tsx`.

**Exception: text inside a CodeMirror editor.** A live preview link carries its
address in `title`, because a decoration cannot hold a React tooltip.

**Keys follow the DOM selection in WebKit, not the focus.** `src/lib/editorSelectionGuard.ts`
clears the selection of a CodeMirror editor when the focus leaves it, so an overlay
or the terminal does not type into the text behind it.

**Tab inside an editor indents.** To reach the buttons of a save notice with the
keyboard, press `Ctrl+M` (CodeMirror's tab focus mode), then `Shift+Tab`. The
button group of the notice keeps native `Tab`, so a second `Shift+Tab` goes from
`Load disk version` to `Keep mine`. From the reading view of a note or a spec
artifact, `Shift+Tab` reaches the same buttons.

## 7. Nested popups own Escape

A `FloatingPanel` closes on `Esc` only when **no nested popup is open inside
it**. An in-panel dropdown/popover (status picker, date picker) must mark its
open surface with `data-floating-popup`; `FloatingPanel`'s Escape handler skips
the close when `card.querySelector("[data-floating-popup]")` is present, and the
popup's own capture-phase Escape handler closes itself. Without this, `Esc`
tears down the whole panel instead of the dropdown the user meant to dismiss.
The same attribute gates the click-to-refocus logic (§5.5) so clicking a
popup's ephemeral options doesn't move the index cursor.

The same marker also covers **in-card editing fields**: a description/comment
textarea sets `data-floating-popup` while editing/focused so `Esc` cancels the
edit (and hands the cursor back to its nav element) instead of closing the whole
panel — the FloatingPanel's window-capture Escape fires before the textarea's
own bubble handler otherwise, so the field can't intercept it without this.

## 8. Bare-letter verbs scoped to a focus zone

A focused panel/surface exposes its actions as **single bare letters** (no
modifier) that act on the current item, scoped to that zone so they don't fire
globally. Precedents: ConflictsPanel (`O`/`T`), PrViewer (`A`, `V` mark the file as viewed or, in the Guide view, the open section as reviewed, `G` switch between the Diff and Guide views, `O` open a session on the branch, `M` merge, confirm-gated; `G` also works while its file picker is open; in the Guide view `A` is off, `V` acts only on a written guide, `j`/`k` follow the reading order and `Ctrl+←/→` move between the sections; the switch to the Guide view, by `G` or its button, is the only gesture that starts a guide without its own button, so that start lives in the handler (`switchToGuideAtom`), never in an effect; outside the full view every key needs the focus or the zone in the panel, and `G` starts a guide only from the viewer itself: from another control of the panel it just switches the view; `U` starts one under the same rule, only while the guide is for an earlier version), PR list (`O` open a session on the branch of the row),
the session diff `V` (mark the file as viewed, in the view that answers the chunk keys; not in the diff of a commit, and the Linear zone keeps its own `V`) and `C`/`Shift+C` (copy the active chunk as a patch, or the whole diff; never from the sidebar, the activity drawer or a tracker zone),
ClickUpPanel + ClickUpTaskDetail (`S`/`W`/`P`/`B`/`R`/`C`/`O`/`T` — send / spawn /
pin / bind / reinject / close-out / open / open-as-tab), LinearPanel `V` (toggle vault
issues, linear zone) and the Linear vault detail `M` (edit the note body, only in the
card, outside fields, editable notes in view mode); `T` and `O` act on a selected vault row,
in the vault detail and (`O` only) in the vault tab, never in edit mode. These are
**component-local window handlers**, not entries in `shortcuts.ts` (the binding
only makes sense while the surface is engaged).

Contract:

- Guard hard before acting: bail on any modifier (`ctrl/alt/meta/shift`), bail
  inside editable fields (`INPUT`, `TEXTAREA`, `.cm-editor`, `[contenteditable]`),
  and bail unless the event target is inside the owning
  `data-focus-zone` (`target.closest("[data-focus-zone='…']")`). Copy the guard
  from `ClickUpTaskDetail.tsx`'s verb handler.
- Also bail when `e.defaultPrevented` or a leader chord is pending
  (`appStore.get(leaderPendingAtom)`), so a verb never steals the second key
  of a chord. PrViewer `A`/`M` also accept Shift (their chips render
  upper-case); every other verb keeps the no-Shift rule.
- Resolve the target item the same way the surface shows its cursor: the open
  floating detail's task wins; otherwise the panel's `data-nav-selected` row
  (`[data-focus-zone='…'] [data-nav-selected][data-task-id]`).
- **Only `preventDefault()` when the verb actually acts** — conditional verbs
  (reinject needs a live target, close-out needs the bound task) must let the
  key through when they don't apply, so they don't silently swallow it.
- Every verb's affordance advertises its letter in the tooltip (§6), e.g.
  `"Send as prompt (S)"`. Pick letters that don't collide within the zone
  (`event.code`, per the top-of-file rule) — when two zones overlap (the detail
  mounts inside the clickup zone), the panel's own letter toggles
  (e.g. show-closed) must vacate the letter the verb claims (show-closed moved
  `C → H` to free `C` for close-out).

**Sidebar `X` (clear chats) and the deliberate `leader x` / `x` pair.** `leader x`
opens the Cross-session panel; bare `X` in the sidebar zone deletes the selected
session's conversations. They do not collide because the leader chord wins
(`leaderPendingAtom` guard) and bare `X` is scoped to the sidebar zone. Unlike
sidebar `D`/`R`, `X` has no hovered-row fallback: PlanPanel/SpecPanel bind bare
`KeyX` too, so a row the mouse merely rests on must never trigger it. It also
bails inside the session context menu (`[role="menu"]`) and while a dialog is open (`[data-slot="dialog-content"]`) and always asks for
confirmation (`confirm()` for one conversation, a picker dialog with an "All
conversations" option for several).

**Sidebar `D` belongs to the row under the mouse.** With the focus outside a text
field, a `D` over a workspace or session row is consumed whether or not the row can
be deleted, and a held `D` does nothing, so it never reaches another panel's `D`
(stash drop, branch delete, worktree deny). A pending leader chord keeps the key.
An open confirmation dialog stops bare keys from reaching the panels behind it.
Canonical: `sidebarRowKeys.ts` and `ConfirmHost.tsx`.

**Activity drawer: two lists, one zone.** The tasks mini panel sits at the left of
the event list, and each list is a `data-nav-list` container. `↑`/`↓` stay in the
list that holds the cursor, `←` goes from the events to the first task (an open
group closes first) and `→` goes back to the first event. A mouse press on a list
moves the cursor there, and the hint bar names the keys of that list. `C` clears the completed
tasks or the timeline, and `D` deletes the selected task without a confirm, once
per press. The listener is on the drawer itself and stops `C` and `D`, so the
panels that listen on `window` do not act on them. The drawer is the `activity`
zone of `focusZoneAtom`; the sidebar also checks the event target before its
selected-row `D`/`R`, since the atom can lag behind the DOM focus. A `D` with the mouse over a sidebar row still belongs to that row.
Canonical: `ActivityDrawer.tsx` and `TasksMiniPanel.tsx`.

**Where surface-override handlers live (the §1.1 "surface override" level):** the
canonical home is a **component-local window handler** in the surface itself —
ClickUp detail, ConflictsPanel, PlanPanel/SpecPanel all do this, so the keys
mount/unmount with the surface and the guard reads the live DOM. A non-modal
`FloatingPanel` follows the same rule: override only the keys it claims (the
scratchpad recycles `Ctrl+Tab`/`Ctrl+W`/`Ctrl+T` for its tabs) and let global
shortcuts pass. **Deferred tech-debt**: scratchpad and quake currently host their
combo overrides as hardcoded blocks *inside* `useKeyboardShortcuts.ts` rather
than component-local. It behaves correctly (non-modal, selective) but the
location is inconsistent — migrate to component-local when you next touch those
components, not as an isolated refactor (keyboard-routing changes carry
regression risk for zero behavior change). QuickCapture (single textarea) and
MentionPicker (presentation-only overlay; keys owned by the host field's hook)
need nothing — they already match the model.

## 9. Expandable index-cursor trees

A list whose items nest (ClickUp subtasks, recursive) renders each row with a
**leading chevron slot**: a chevron when the item has children, else a
same-width spacer so every row's content stays column-aligned. Indentation is
`paddingLeft: base + depth * 16`. Canonical: `ClickUpPanel.tsx` (`renderNode`).

- **Default state differs by surface**: the panel defaults **collapsed**
  (`expandedTaskIds`, absent = closed); the detail modal renders the tree
  **always expanded** (it doesn't share the collapse-set).
- **Space** toggles the keyboard-cursor row when it has a subtree
  (`data-has-subtree`); the chevron toggles on click (`stopPropagation`). An
  expand/collapse-**all** affordance flips the whole set (header button + `E`),
  refocusing the panel root afterwards so the bare-letter shortcuts keep firing.
- Children come from a **global parent→children map** over the full (unfiltered)
  pool, so a visible parent shows ALL its children even when a filter
  (assigned-to-me) would exclude them; a `seen` set guards malformed cycles.

## 10. Header-action row keyboard nav

A panel header with a focusable control (a `Select`) followed by a row of icon
buttons (sort / filters / toggles) is reachable without a mouse: from the
control, **→ enters the button row**; **←/→ move along it**; **← from the first
returns to the control**. Mark each button `data-header-action`; a capture-phase
window handler (beats the Select's own keys + the list-cursor nav) drives it and
**skips disabled buttons** (`:not([disabled])`). The list-nav handler
early-returns when focus sits on a `data-header-action` button so native
Enter/Space activate it. A button that disables itself on click (e.g. a
reset-to-default) must refocus the panel root so the zone keeps its shortcuts.
Canonical: `ClickUpPanel.tsx` + `LinearPanel.tsx`.

**Vertical ladder of the Linear and ClickUp panels.** From top to bottom: team or
space select → project select (Linear project view only) → search field → list.
`↓` steps down one rung and `↑` steps up one; `↑` on the first row goes to the
search field and `↓` in the field puts the cursor on the first row. `Ctrl+F`
jumps to the field. In it, `Enter` opens the first row that is not a group header
and `Escape` clears the text, then returns to the list. The field is
`TrackerSearchField.tsx`; its keys compare `e.key`.

**Focus must stay visible during this nav.** The buttons are advanced by
programmatic `.focus()`, and WebKitGTK draws the native focus outline as a
**rectangle that ignores `border-radius`** — illegible on a 24px rounded icon
button, so the keyboard cursor looks "lost". The fix is global, not per-button:
`[data-header-action]:focus` in `globals.css` pins the same box-shadow ring as
`.nergal-focus-ring`. Any new toolbar button gets it for free by carrying the
`data-header-action` marker — don't rely on the native outline.

### 10.1 Keyboard-navigable multi-select popover (label/tag filter)

A header-action button that opens a **multi-select** popover (Linear's label
filter) must be fully operable from the keyboard, mirroring the `Select`
mechanics (§3.8) the user already knows from the ClickUp status picker:

- The trigger is reachable via the §10 row; **↓ on the trigger opens** the
  popover, and an effect moves focus to the first option on open.
- The popup is `role="listbox"` (`aria-multiselectable`); options are
  `role="option"` `aria-selected` with **`tabIndex={-1}`** (roving focus driven
  by `.focus()`, not Tab order).
- A keydown handler on the listbox: **↑/↓** move the focused option (clamped at
  the ends), **Space/Enter** toggle it via the option's native `onClick` (no
  close — it's multi-select), **Esc** closes and returns focus to the trigger.
- Options highlight on `:focus` with `focus:bg-accent` (matches the `Select`
  popup's `data-highlighted`), NOT the rounded-button ring.
- The panel's list-nav and §10 ←/→ handlers already early-return when focus sits
  inside `[role='listbox']`, so they don't fight the popover.

Canonical: the label filter in `LinearPanel.tsx`.

## 11. View panels join the right-panel tab cycle

A standalone **"tool" view panel** (ClickUp / git / diff / browser — the view
*is* the content) shows as a **virtual tab** in the `TabBar` and takes a slot in
the `Ctrl+Tab` cycle after the document tabs. Landing on it clears the active
document tab (`activeTabId = null`) so `RightPanel` falls through to render
`activePanelView`. **"document" launcher panels** (spec / file / plan — lists
that *open* document tabs) are gated out (`PANEL_CATEGORY_MAP[view] === "tool"`):
no virtual tab, no cycle slot — otherwise the launcher list surfaces as a
confusing ghost slot. The virtual tab closes via its X, middle-click, or
`Ctrl+W`. Canonical: `TabBar.tsx` + `cyclePanelTab` / `closeCurrentTab` in
`shortcuts.ts`.

The **Artifacts** panel (`ArtifactsPanel.tsx`) is a list with an inline preview: `↑/↓` move the `data-nav-selected` cursor, `Enter` previews, `Escape` returns to the list, `O` opens the claude.ai link in the external browser (a bare letter under the rules of §8). The preview is a sandboxed frame; because a focused frame swallows every key, leaving it with the mouse blurs it and focuses the panel root.

## 12. Copyable identifiers

A short identifier shown in a row (the ClickUp task id) is copyable two ways:
**click** the id (a `span role="button"` with `stopPropagation` so the row's own
click doesn't fire) and **`Ctrl+C`** while the keyboard cursor is on the row
(read from a `data-task-copy-id` attribute; handled before the modifier-bail,
skipped inside editable fields). Both route through one store action that writes
via the robust `terminal_clipboard_write` command (the plugin's Wayland backend
stalls async tasks) and raises a confirmation toast. In a detail surface the id
is also a first-class nav element (`data-nav-key`) that copies on Enter/click.

## 13. Detail content as both a floating modal and a document tab

A rich detail view (the ClickUp task) renders identically in two shells from one
**shared controller hook + a layout-parametrized body**, so neither shell
duplicates the fetch / optimistic-write / drill-in / cursor logic.
`useClickUpTaskController({taskId, setTaskId})` owns all of it; the consumer
supplies the controlled task: the **modal** passes the atom
(`clickupDetailTaskIdAtom`), the **tab** passes local state (so its drill-in
history is independent of the modal). `ClickUpTaskBody({c, layout})` renders the
same `data-nav-key` cursor elements in DOM order (properties lead so the cursor
starts at status/due) — two columns for `layout="modal"`, one column for
`layout="tab"`. Canonical: `ClickUpTaskView.tsx` (controller + body + shared
header pieces) + `ClickUpTaskTab.tsx` + `ClickUpTaskDetail.tsx`.

**The state-driven index cursor.** Actionable elements carry `data-nav-key`
(`status`/`due`/`sub:<id>`/`att:<id>`/`rel:<id>`/`copyid`/`open`/…) and highlight
via `data-nav-selected` (styled globally under any `[data-focus-zone]`). The
container (focused, `tabIndex={0}`) owns `onKeyDown` (↑/↓ walk `navKeysInOrder()`
= visible `[data-nav-key]` in DOM order; Enter/Space → `activateNav`) and
`onClick` (move cursor to the clicked element + refocus the container, since
WebKitGTK doesn't focus buttons on click). The cursor is **state, not DOM
focus** — buttons never steal focus during arrow-nav, so Enter doesn't
double-fire. `LinearTaskView.tsx` mirrors this exactly (read-only: nav keys are
`copyid`/`open`/`sub:`/`att:`/`rel:`, no status/due editing). In its floating
detail the properties sit beside the text, so while the text scrolls `↑/↓` stay in
the column of the cursor, starting in the text, and `→`/`←` enter and leave the
properties; when the text fits, `↑/↓` walk everything. To make a new
element reachable, give it a `data-nav-key` + `data-nav-selected` and a branch in
`activateNav` — nothing else.

Contract:

- **Surface-specific stays with each consumer.** The modal keeps FloatingPanel
  geometry, the close-focus restore, and its verb / `Ctrl+←/→` window listeners.
  The tab scopes its own verb + history listeners to its **wrapper subtree**
  (`wrapperRef.current.contains(target)`) so multiple open task tabs don't all
  fire.
- **The focusable container must persist across loading → loaded** (don't early-
  return a different element) or the index cursor loses its single focus. Render
  the placeholder *inside* the always-mounted container.
- **Convert-to-tab** is the `T` verb / a toolbar button. From the floating detail
  it closes the modal — and sets a `suppressCloseFocusRef` so the close-focus
  restore does NOT yank focus back to the panel; the new tab keeps it. From a
  panel row it just opens (nothing to close).
- **Dual-zone gotcha:** both the panel root *and* the floating detail carry
  `data-focus-zone="clickup"`, so "did this fire from the modal?" is
  `inClickupZone && !inPanelZone` (the floating detail mounts outside the right
  panel's `panel` zone). Don't key it on `inClickupZone` alone.
- The tab type is a **non-singleton document tab** (`clickup-task`, id
  `clickup-task:<taskId>`): multiple tasks coexist, reopening one reactivates it,
  in-memory like every tab (survives session-switch, not restart).
- Linear follows the same contract: `LinearIssueTab`, tab type `linear-issue`, id
  `linear-issue:<issueId>`, opened with `T`, the row action or the detail toolbar's
  "Open as tab". The panel and the modal both carry `data-focus-zone="linear"`.
  `resolveLinearTabVerb` decides from the `panel` zone which one a `T` belongs to.
- **SWR detail cache** (module-level `Map` in the controller): revisiting a task
  renders the cached detail **immediately** (no loader, no reload flash) then
  revalidates silently; a loader only shows on a true cold load. A
  `detail → cache` effect keeps it fresh so optimistic writes persist across
  revisits.

## 14. Loading indicators: ProgressBar (regions) vs PulseDots (inline)

Two indeterminate indicators; **never a raw lucide `Loader2` spinner**.

- **Region / panel / list loaders** → `<ProgressBar>` (a slim indeterminate
  sliver) with the descriptive text, centered: `flex flex-col items-center
  justify-center gap-2 px-6` with the bar `className="max-w-32"`. Canonical:
  `ProgressBar.tsx`.
- **Inline action-in-progress** (a button mid-action, an icon slot, a status
  marker) → `<PulseDots>` (dots pulsing in a wave; `bg-current` so they inherit
  the surrounding text tone). Label form: `Posting <PulseDots/>`; icon-slot /
  status form: `<PulseDots count={1} dotClassName="size-…"/>`. Canonical:
  `PulseDots.tsx` + the `nergal-dot-pulse` keyframes in `globals.css`.

Rule of thumb: if it fills a region while content loads → ProgressBar; if it
sits inline next to (or replaces) a glyph while an action runs → PulseDots.

## 15. Terminal mouse

When the running app enables mouse tracking (`?1000h`/`?1002h`/`?1003h`), middle
and right clicks go to the app and the native context menu is suppressed.
Shift bypasses reporting and opens the context menu (wezterm/xterm convention).
A view scrolled back into history sends no press: its rows are not the live
screen. The release of a button pressed at the live bottom still goes out. Canonical: `reportsMouse` + `auxReduce` in `mouseButtons.ts`.

### 15.1 Find bar and triple click

`Ctrl+Shift+F` opens a find bar over the focused terminal. Search is a snapshot:
output that arrives while the bar is open never moves the viewport or changes the
match list or counter; Enter searches again once a column resize or an alt-screen
switch makes the snapshot stale. The bar's own keys (`Enter`, `Shift+Enter`, `Esc`,
`Tab`) stay inside it and never reach the PTY. A triple click selects and copies
the whole logical line (the chain of wrapped rows) and is not reported to a
mouse-tracking app. Canonical: `terminalFind.ts`, `findState.ts`, `lineSelect.ts`.

### 15.2 Quote by Shift drag

In an agent terminal, a left drag that starts with Shift alone, on the first press
of a click series, pastes the selection into that terminal's prompt, unmarked, with a
space at the end. It never submits. While the session may be waiting for an answer, or when
bracketed paste is off, the selection goes to the clipboard with a toast.
Shell panes and every other drag or click keep the plain copy. Canonical:
`quoteSelection.ts`, `require_bracketed_payload` in `pty.rs`.

## 16. Browser page views: overlay marker and no toasts over the page

A native browser page is drawn by the OS above the whole React tree, so no
`z-index` can put a Nergal overlay over it. `BrowserHost` instead hides the
page while an overlay intersects the page slot, and restores it when the overlay
goes. Mark an overlay for that scan:

- Anything with `role="dialog"`, `alertdialog`, `menu` or `listbox` is found by
  its role.
- An overlay with none of those roles carries `data-nergal-overlay`: the command
  palette wrapper and scrim, which-key, the search modal, the confirm dialog,
  the toolbar ports menu, every `FloatingPanel` card except `panelId="browser"`,
  the fullscreen terminal container (only while fullscreen), the quake root
  (while it is not hidden), the `TabBar` overflow list and the editors dropdown.
  A new roleless popup, scrim or panel that can cover the browser slot must
  carry the marker or the page will draw over it.
- Tooltips are not scanned. Tooltips inside the browser panel use `side="top"`
  so they do not flicker the page.
- Toasts and the agent request card share one stack (`NoticeStack`), in the
  corner `notice_corner` (default `bottom-right`), or `notice_corner_browser`
  (default `bottom-left`) while a page is visible (`browserChildVisibleAtom`,
  `toasterPosition`). Nothing moves them away from a page docked on the chosen
  side, and the page covers them there. Browser
  notices (fallback, blocked download) use the inline notice row of the toolbar,
  never a toast. An open dialog sits between the two: toasts in front, the
  request card visible behind it.

Canonical: `src/lib/browser/overlayBlock.ts` (selectors and filtering) and
`src/components/browser/useBrowserChildViews.ts` (the scan and the state push).

---

## 17. Toasts

Raise through `toastsAtom` (`src/stores/toast.ts`); the write returns the id
and `dismissToast(id)` closes it. Every toast is recorded in the notification
history unless it sets `skipHistory`; a description that is not a string needs
`historyDescription`.

- **Lifetime**: 6 s by default, `duration: null` until closed. A toast that
  tracks an app action (Undo) is until-closed, and the app dismisses it.
- **Limit**: at most 3 toasts without an action and with a finite duration. The
  others are never pushed out.
- **Replacement**: only a toast with the same `id` is replaced, in place.
- **`onClose`** runs on every close except the action button and a replacement.
- **Focus**: raising a toast never moves it. A pointer press anywhere in the
  region keeps the focus where it was.
- **Keyboard**: `F6` enters the region while a toast exists and no modal dialog
  or command palette is open (zen full views count as non-modal). `Tab` walks
  newest first, `Esc` closes the focused toast. `F6`, `Shift+Tab` from the first toast, `Tab` past
  the last button, `Esc` on the region and closing the focused toast give the
  keyboard back to where it was, else to the focused terminal.
- **Long descriptions**: with the focus on a toast or its buttons, `↑/↓` and
  `PageUp/PageDown` scroll that toast's description when it does not fit.
- **Keys never leave the region**: `src/lib/toastKeyGuard.ts` stops every
  `keydown` from a toast at window capture, so panel handlers need no check.

A new app-level `keydown` listener must be registered at runtime (effects), not
at import time, or it would run before the guard.

---

## 18. Links in markdown views

Canonical: `src/lib/markdownLinkKeys.ts`, installed in `src/main.tsx` after the
toast guard and before React renders. A view opts in with `data-markdown-view`
on the root of its rendered markdown; no view handles these keys itself.

- **Stops**: links, note links and image placeholders, in document order,
  across all marked blocks under the same focusable ancestor (the view).
- **`Tab` / `Shift+Tab`**: move between stops; `Tab` from the view goes to the
  first one. At either end, and in a view with no stop, the key keeps its usual
  route. There is no wrap.
- **`Enter`**: clicks the focused stop once and keeps the focus on it. The
  click handler of the element decides what opens, with its own URL checks.
  Repeats of that press are swallowed.
- **`Escape`**: gives the focus back to the view; the next one acts as usual.
- **Passes untouched**: text fields, dialogs, a pending leader, keymap capture,
  `Ctrl`/`Alt`/`Meta`, a view with an open `data-floating-popup` (§7), and the
  notification history, ports list, provider status detail and command palette
  (a new popup that keeps the focus where it was joins `outsidePopupAtoms`).
- **Ring**: plain `:focus`, 2 px inset, in `globals.css`.
- **A new view**: mark the block, give a link without `href` `tabIndex={0}`,
  and keep the element renderers stable (module scope or a `memo` component),
  or a parent render remounts the link and drops the focus.

---

## Maintenance

When you add an interaction pattern used in 2+ places, document it here with:
the canonical implementation path, the behavior contract (what MUST hold),
and any pending extraction decision. Visual tokens stay in `design.md`.
