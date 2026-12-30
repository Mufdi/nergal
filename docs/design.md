---
# Machine-readable design tokens (R0162 format — google-labs-code/design.md:
# YAML front matter for agents, Markdown prose for rationale). Runtime source
# of truth is src/styles/globals.css; this block mirrors it for agent
# consumption. Update both together.
name: Nergal (nergal)
identity: >-
  Linear dark + factory.ai orange + JetBrains Air islands. Keyboard-first
  desktop wrapper for agent CLIs. Dense, IDE-like, dark-only.
mode: dark-only
colors:
  background: "#141415"        # root canvas; visible only as 1px gutter between islands
  card: "#0a0a0b"              # islands: panels, sidebar, top/status bar, modals, terminal
  popover: "#1c1c1e"
  secondary: "#1c1c1e"         # hover/active fills inside islands (= muted)
  secondary-foreground: "#a0a0a3"
  muted-foreground: "#5c5c5f"
  foreground: "#ededef"
  primary: "#f97316"           # affirmative accent; ONE purpose: active path / chosen option / focus
  primary-foreground: "#0a0a0b"
  destructive: "#ef4444"       # subtle by default: bg-destructive/10, never solid
  border: "rgba(255,255,255,0.08)"
  input: "rgba(255,255,255,0.12)"
encoded-colors:                # semantic states beyond active/passive — never swap for primary
  success: green-500           # additions, working state, ship
  error: red-500               # conflicts, deletions, close, errors
  warning: yellow-500          # pending annotations, thresholds, file-modified
  thinking: sky-400            # session active, not yet busy
  comment: blue-400            # comment annotations, tool-use activity
typography:
  family: "Geist Variable (--font-sans); mono only inside Kbd"
  scale-px: [16, 14, 12, 11, 10, 9]
  section-caps: "text-[10px] font-medium uppercase tracking-wider text-muted-foreground"
  aligned-numbers: tabular-nums
radius:
  sm: 0.225rem                 # kbd, palette key chips
  md: 0.300rem                 # small buttons, indicator dots
  lg: 0.375rem                 # DEFAULT: buttons, inputs, cards, islands
  xl: 0.525rem                 # modal surfaces only
  pill: 0.975rem               # badges only
spacing:
  island-gap: gap-1
  outer-gutter: p-1            # produces the floating-islands feel — never remove
  input-padding: px-2.5 py-1
  row-padding: px-3 py-1
surfaces:
  tiers: [background, card, secondary]   # exactly three; no new background colors
signature-patterns:
  active-row: "inset 2px orange left bar via box-shadow"
  choice-card: "border-orange-500 bg-orange-500/10 (picked but uncommitted)"
  status-dot: "size-1.5 rounded-full"
interaction-patterns: ./patterns.md
---

# nergal — Design System

> **Identity**: Linear dark + factory.ai orange + JetBrains Air islands.
> A keyboard-first desktop wrapper for Claude Code. Dense, IDE-like, dark-only. Surfaces nest in three tiers; orange (`#f97316`) is reserved for affirmative state and the user's path of action.

This file is the source of truth for **visual style**: tokens, surfaces,
component anatomy, motion. Read it before adding UI. Interaction behavior
(keyboard navigation, selection flows, chip-strips) lives in
[`patterns.md`](./patterns.md). The runtime tokens live in
`src/styles/globals.css`; this document explains *why* they exist and *when*
to use them, and the YAML front matter above mirrors them machine-readably
(R0162 format).

---

## 1. Foundations

### 1.1 Color tokens

All semantic colors are defined as CSS custom properties in `globals.css`.
**Reach for the semantic name first**; use Tailwind palette colors only for
status/encoding (see §1.2).

| Token | Value | Use |
|-------|-------|-----|
| `--background` | `#141415` | Root canvas. Workspace flex container. |
| `--card` | `#0a0a0b` | **Islands**: panels, sidebar cards, top bar, status bar, modal surface, dropdowns, terminal background. |
| `--popover` | `#1c1c1e` | Reserved (currently aliased to secondary; tooltip uses raw `#1c1c1e`). |
| `--secondary` / `--muted` | `#1c1c1e` | Hover/active fills inside islands; segmented-tab background. |
| `--secondary-foreground` | `#a0a0a3` | Secondary text on secondary surface. |
| `--muted-foreground` | `#5c5c5f` | Tertiary text, hints, meta. |
| `--foreground` | `#ededef` | Primary text. |
| `--primary` / `--accent` / `--ring` | `#f97316` | Affirmative accent. **One purpose**: signal "this is your active path / chosen option / focus target". |
| `--primary-foreground` | `#0a0a0b` | Text on saturated orange. |
| `--destructive` | `#ef4444` | Errors, destructive actions. **Subtle by default** (`bg-destructive/10`). |
| `--border` | `rgba(255,255,255,0.08)` | Card outlines, hairline separators. |
| `--input` | `rgba(255,255,255,0.12)` | Form-control border (slightly more visible than `--border`). |
| `--radius` | `0.375rem` | Base unit; all `--radius-*` derive from it. |

### 1.2 Encoded colors (hardcoded Tailwind)

These are **semantically meaningful** beyond "active/passive" and shouldn't be
swapped for `--primary`. Keep encoding consistent.

| Color | Encoding | Examples |
|-------|----------|----------|
| `orange-500` (= primary) | The user's chosen option, attention, dirty state | RadioCard selected, dirty branch dot, attention indicator |
| `green-500` / `green-400` | Success, additions, working state | Lines added, working spinner, ship button, replace/insert annotation |
| `red-500` / `red-400` / `red-300` | Conflicts, deletions, close, errors | Conflict badge, lines removed, close button, delete annotation |
| `yellow-500` / `yellow-400` (`#eab308` / `#facc15`) | Warnings, pending annotations, file-modified | Highlighter mark, pinpoint outline, rate-limit threshold |
| `sky-400` | "Thinking" / active not-yet-busy | Session in active mode; subagent activity rows |
| `blue-400` (`#60a5fa`) | Comment annotation, tool-use activity | Annotation type "comment" |
| `amber-400` | Minimize button | Cosmetic accent |

**Session palette** (`src/stores/sessionColors.ts`): each live session gets one of 8
colors, sticky while it stays live, and shares it across the cross-session panel and the
sidebar. A session without a live terminal uses the neutral muted fallback
(`text-muted-foreground`, `bg-muted-foreground/40`, `border-border/40 bg-secondary/30`).

| Slot | Hue | Slot | Hue |
|------|-----|------|-----|
| 1 | `sky-400` | 5 | `rose-400` |
| 2 | `emerald-400` | 6 | `cyan-400` |
| 3 | `violet-400` | 7 | `orange-400` |
| 4 | `amber-400` | 8 | `fuchsia-400` |

Each slot has a `text-*` (names), `bg-*` dot (liveness) and `border-*/30 bg-*/15` bubble
(received messages) class, written as literal strings so Tailwind keeps them. These hues
identify a session, they do not encode state; the status colors above keep their meaning.

**Diff palette** (`--diff-*` in `globals.css`): the diff panel, the PR viewer and the guide
read these variables, never Tailwind greens and reds, so every theme can tune them.

| Variables | Use |
|-----------|-----|
| `--diff-add`, `--diff-del` | Base of an added and a removed line |
| `--diff-{add,del}-row`, `-gutter`, `-word` | The base mixed with transparent: row fill, line-number column, changed words |
| `--diff-syntax-*` | One color per code token (`keyword`, `string`, `number`, `comment`, `type`, `function`, `property`, `tag`, `operator`, `meta`) |

Code text and line numbers must keep 4.5:1 over every fill in every theme.
`src/styles/diffContrast.test.ts` measures it; a theme that fails overrides the one variable
that is short, as `v9-dracula`, `v10-monokai` and `v11-tokyo-night` do.

**Rule**: Don't introduce a new encoded color without adding it here. If the
state is just "user's choice" or "current focus", use `--primary` instead.

### 1.3 Typography

Variable Geist is loaded via `@fontsource-variable/geist` and aliased to
`--font-sans`. Mono only inside `Kbd`.

| Class | Px | Use |
|-------|----|-----|
| `text-base` | 16 | Modal title, dialog headings, default body in some forms. |
| `text-sm` | 14 | Default body, form inputs, primary buttons, palette input, panel placeholders. |
| `text-xs` | 12 | Task subjects, palette commands, activity entries, icon-button tooltips. |
| `text-[11px]` | 11 | Sidebar rows, status bar text, session tabs, dense list items. |
| `text-[10px]` | 10 | Hints, meta info, footer help text, sidebar shortcut numbers. |
| `text-[9px]` | 9 | Kbd glyphs, ultra-dense meta. |

**Section caps** (used everywhere for "heading-as-divider"):
```
text-[10px] font-medium uppercase tracking-wider text-muted-foreground
```
Used in: Workspaces header, activity drawer tasks header, palette categories, AskUserModal
question headers.

**Numbers** that align in columns (counts, line diffs, ages, shortcut numbers):
add `tabular-nums`.

### 1.4 Radius scale

```
--radius-sm  = 0.225rem   (3.6px)  — kbd, palette key chips
--radius-md  = 0.300rem   (4.8px)  — small buttons (xs/sm), session indicator dots
--radius-lg  = 0.375rem   (6px)    — default: buttons, inputs, cards
--radius-xl  = 0.525rem   (8.4px)  — modal content (rounded-xl)
--radius-4xl = 0.975rem  (15.6px)  — Badge (pill)
```

**Rule**: Use `rounded` (default lg) for islands and panels. Use `rounded-xl`
only for modal surfaces. Use `rounded-4xl` only for badges/pills.

### 1.5 Spacing & sizing primitives

| Token | Use |
|-------|-----|
| `gap-0.5` | Stacked icon buttons (collapsed sidebar, right panel) |
| `gap-1` | **Inter-island gap** (panels, drawers stacked vertically) |
| `gap-1.5` | Tight inline groups (icon + label) |
| `gap-2` | Standard horizontal grouping |
| `gap-3` | Form field stacks, modal content blocks |
| `p-1` | Outer Workspace padding — creates the 1-px gutter between islands |
| `px-2.5 py-1` | Default input/button padding |
| `px-3 py-1.5` | List rows, palette items |
| `px-3 py-2` | Modal content blocks |

**Icon-button size tiers** (always include `aria-label`):
- `size-4` — collapsed-rail trigger (sidebar/right panel)
- `size-5` — inline utility in section headers
- `size-7` — default top-bar buttons, panel actions
- `size-8` — default Button primitive
- `size-9` — lg Button primitive

**Icon (svg) size tiers** inside buttons:
- `size-2.5` (10px) — inline hover-revealed actions inside list rows
- `size-3` (12px) — status bar icons, sidebar panel icons
- `size-3.5` (14px) — close button in drawer header
- `size-4` (16px) — default Button icon

---

## 2. Surface system

nergal has **three** background tiers. New surfaces must fit into one of them.

```
┌─ bg-background  #141415 ──────────────────────────────────┐
│  Root canvas. Visible only as the 1-px gutter between     │
│  islands (because of p-1 on the panel group).             │
│                                                            │
│  ┌─ bg-card  #0a0a0b ─────────────────────────────────┐   │
│  │  ISLAND. Panels, sidebar cards, top bar, status   │   │
│  │  bar, modal surface, dropdowns, terminal.          │   │
│  │                                                     │   │
│  │  ┌─ bg-secondary  #1c1c1e ────────────────────┐   │   │
│  │  │  Hover/active fill inside islands.         │   │   │
│  │  │  Segmented-tab background.                 │   │   │
│  │  └─────────────────────────────────────────────┘   │   │
│  └─────────────────────────────────────────────────────┘   │
└────────────────────────────────────────────────────────────┘
```

### 2.1 Island anatomy

```tsx
<div className="flex flex-1 flex-col overflow-hidden rounded bg-card">
  {/* Header (optional) */}
  <div className="flex h-8 shrink-0 items-center px-3 border-b border-border/50">
    <span className="text-[11px] font-medium text-foreground/80">{title}</span>
  </div>
  {/* Body */}
  <div className="flex-1 overflow-y-auto">…</div>
</div>
```

**Rules**:
- Always `rounded bg-card overflow-hidden` for the outer.
- Header height is `h-8` or `h-9`. Use `h-9` only when the island is a
  primary container (Workspaces card).
- Header dividers are always `border-b border-border/50` — never `border-b border-border`
  (full-strength border is too heavy on `bg-card`).
- Stacked islands use `gap-1` between them.

### 2.2 Layout grid

Master layout (`Workspace.tsx`) is a 3-panel `ResizablePanelGroup` with
**`p-1` outer padding** — this is what produces the JetBrains Air "floating
islands" feel. **Do not remove the `p-1`**.

| Panel | Default | Min | Max | Collapsed |
|-------|---------|-----|-----|-----------|
| Sidebar | 15% | 6% | 22% | 32 px |
| Center (Terminal + ActivityDrawer) | 42% | 25% | — | — |
| Right (TabBar + content) | 43% | 15% | 65% | 28 px |

The center column nests vertically with `gap-1` (terminal island +
ActivityDrawer island).

---

## 3. Component patterns

### 3.1 Buttons (`@/components/ui/button.tsx`)

Built on `@base-ui/react/button` + `cva`. Six variants × eight sizes. Always
prefer the primitive over hand-rolling.

**Variants**:
- `default` — orange primary, for the **single** affirmative action in a flow.
- `outline` — bordered, neutral; for cancel / secondary actions.
- `secondary` — `bg-secondary` filled; for non-primary toolbar buttons.
- `ghost` — transparent; for icon-only buttons in dense bars.
- `destructive` — `bg-destructive/10` (subtle, never solid); deletes/discards.
- `link` — text-only, primary color, underline-on-hover.

**Sizes**: `xs` (h-6) · `sm` (h-7) · `default` (h-8) · `lg` (h-9) ·
`icon` / `icon-xs` / `icon-sm` / `icon-lg`.

**Focus ring is universal**: `focus-visible:border-ring focus-visible:ring-3
focus-visible:ring-ring/50`. Don't override it.

**`aria-expanded:bg-muted`** is built into `outline`, `secondary`, and `ghost`
variants — when the button opens a popover/dropdown, it stays visually
"pressed".

### 3.2 Hand-rolled icon buttons (when not using `Button`)

Three places use raw `<button>` for icon-only chrome (TopBar, status bar,
panel headers). Stick to this template:

```tsx
<button
  onClick={…}
  className="flex size-7 items-center justify-center rounded
             text-muted-foreground hover:bg-card/50 hover:text-foreground
             transition-colors"
  aria-label={…}
>
  <Icon size={14} />
</button>
```

Active state: `text-foreground bg-card` (or `bg-secondary` if the parent is
already `bg-card`).

### 3.3 Inputs (`@/components/ui/input.tsx`, `textarea.tsx`)

Built on `@base-ui/react/input`. `h-8`, `bg-transparent`, `border-input`,
`rounded-lg`. Same focus ring as Button. Textarea uses `field-sizing-content`
to auto-grow.

**Inline-edit input** (used in SessionRow rename, sidebar new-session):
```
h-5 bg-transparent border-b border-border text-[11px] outline-none
```
This is the **typeform-style** edit input — only a bottom border, no rounded
box. Use it when an existing label transitions to editable in place.

### 3.4 Kbd (`@/components/ui/kbd.tsx`)

OS-aware (Mac glyphs `⌃⇧⌥⌘` vs `Ctrl+Shift+Alt+Super`). Two tones:
- `subtle` (default) — `border-border/40 bg-background/40 text-muted-foreground/70`
- `onPrimary` — for chips inside a saturated orange button.

`h-4 px-1 font-mono`. The `size` prop picks the glyph size: `sm` (default,
`text-[9px]`) for chips inside buttons and tooltips, `md` (`text-[10px]`) for
hint bars. Always pair with the actual keybinding string from
`stores/shortcuts.ts` so the registry is the single source of truth.

**`HintBar` / `Hint`** (`@/components/ui/hint-bar.tsx`): the shared key-hint
strip for git panel views, the keyboard-armed sidebar workspaces card and the
Linear and ClickUp panel footers (on while a list shows and its keys are
active, via `PanelHintFooter`). `HintBar` wraps (`flex-wrap`), `text-[10px]`
labels at full `text-muted-foreground` with `border-t border-border/40
bg-card/95`; `Hint keys={...}` renders one `Kbd size="md"` per key plus its
label. Placement rule: a `shrink-0` sibling placed after the scroll container
inside a flex-column root, so it sits at the bottom edge even with a short
list. Only a picker card (a scrolling overlay with no flex-column root) passes
`className="sticky bottom-0"`. In the PR viewer the bar sits between the diff
and the footer.

The sidebar uses a keyboard-gated variant: the strip mounts at the bottom of
the workspaces card only after keyboard use (a keyboard-signaled zone entry or
an arrow/`Enter` press in the zone) and unmounts when focus leaves, so a click
never shifts the list. Width rule on the card: labels from 200 px, keys only
from 120 px, hidden below. Chips beside a header's buttons (tasks mini panel of
the activity drawer) use `Kbd size="sm"` in an `aria-hidden` wrapper, and show
from a `@[240px]` container query.

The `CommandPalette` renders its own KeyBadges inline — they should migrate
to `Kbd` (open follow-up).

### 3.5 Badges (`@/components/ui/badge.tsx`)

Pill-shaped (`rounded-4xl`) `h-5 px-2 text-xs`. Six variants matching Button.
Use for:
- Mode chip in StatusBar (`secondary`, h-4 customization)
- Inline status tags

Don't use for actions (use Button instead) or for status dots (use a
`size-1.5 rounded-full` span — see §3.10).

### 3.6 Tabs (`@/components/ui/tabs.tsx`)

Built on `@base-ui/react/tabs`. Two visual variants:
- `default` — segmented control with `bg-muted` track.
- `line` — bottom-underline accent (`after:bottom-[-5px] h-0.5 bg-foreground`).

Use `default` for in-panel section switching. Use `line` for primary
navigation that must feel attached to its content.

The custom **`TabBar`** (`src/components/ui/TabBar.tsx`) is for the right
panel's open documents — **not** a substitute for `Tabs`. It supports
drag-reorder, conflict pinning, dirty indicator (`size-1 rounded-full
bg-foreground` replaces close button until hover), and middle-click close.

### 3.7 Tooltips (`@/components/ui/tooltip.tsx`)

`@base-ui/react/tooltip`. The root `TooltipProvider` in `main.tsx` is
`delay={0}` → **every** `<Tooltip>` is instant app-wide, no local delay overrides.
Surface uses **raw** `bg-[#1c1c1e] text-[#ededef] border border-white/10` instead
of semantic tokens — intentional (the popup must stay legible regardless of
parent surface). Animations: `fade-in-0 zoom-in-95` open/close.

**Rules**:
- Every icon-only / action button gets a tooltip. The tooltip is the source of
  truth for the action label + shortcut: `Commit (Ctrl+Shift+C)`, `Approve (A)`.
  Never use native `title=` on action buttons (OS-styled, slow); `title=` is fine
  on info-spans (truncated text, paths) and a11y attributes.
- For buttons, wrap with the **render-prop** form
  `<TooltipTrigger render={<button …/>}>{icon}</TooltipTrigger>` — the children
  form (`<TooltipTrigger><button/></TooltipTrigger>`) makes base-ui render its
  own `<button>`, nesting buttons (invalid HTML) and dropping the real button's
  `ml-auto`/`group-hover`/`data-nav-key`. (Legacy children-form call sites still
  exist, e.g. PlanPanel/SpecPanel — fix to render-prop when you touch them.)

### 3.8 Modal / Dialog (`@/components/ui/dialog.tsx`)

**Which surface — decide first.** Four overlay families, by intent:

| Surface | When | Modality | Keyboard (patterns.md §1.1) |
|---------|------|----------|------------------------------|
| **`Dialog`** | A focused task the user must complete or dismiss (Ship, Merge, AgentPicker, AskUser, settings) | Modal, backdrop, captures focus | Modal capture — global dispatcher bails |
| **`FloatingPanel`** | A persistent, draggable companion that survives across sessions (scratchpad, ClickUp detail, quick capture) | Non-modal, no backdrop | Surface override — recycles its keys, globals pass |
| **popover-as-modal** (§3.9) | Jump-*through* the UI without pausing it (command palette, file picker) | Quasi-modal, stronger blur | Own listener while open |
| **`confirm()`** (`@/lib/confirm`) | A quick yes/no confirm, especially destructive (delete, clear, remove) | Modal, iconless mini-modal, `Kbd` chips | Confirm/Cancel only |

Don't reach for a bespoke `Dialog` when a `confirm()` suffices, and don't
hand-roll a confirm `Dialog` — `confirm()` from `@/lib/confirm` is the canonical
yes/no. It's a promise-based bridge (`await confirm({...}) → boolean`) rendered
by the single `<ConfirmHost/>` mounted in Workspace, built on the same Base UI
`Dialog` as the branch-rename mini-modal. `body` is rendered as **HTML** —
callers MUST escape user-controlled substrings (see `escapeHtml` in
`stores/clickup.ts` / `stores/linear.ts`).

> ⚠️ **`FloatingPanel` size gotcha — persisted geometry overrides `DEFAULT_GEOMETRY`.**
> Each `FloatingPanel` persists its `{x,y,width,height}` per `panelId` in the
> `floating_panel_geometry` SQLite table, written on **every drag/resize** (a
> move freezes the *current* size too). On mount the persisted row wins over the
> component's `DEFAULT_GEOMETRY` constant — so **changing `DEFAULT_GEOMETRY` in
> code has NO visible effect for any user who has already opened that panel.**
> To actually change an existing panel's size you must ALSO clear/reset its
> persisted row (`DELETE`/`UPDATE … WHERE panel_id='<id>'` in
> `~/.config/nergal/nergal.db`). Sibling panels that should match (e.g. the
> ClickUp and Linear detail modals) drift purely from independent user resizes,
> not code — their `DEFAULT_GEOMETRY`/`MIN_*` constants are already identical.
> `[error] modal size change "didn't apply". Fix: reset the persisted row in floating_panel_geometry, don't only edit DEFAULT_GEOMETRY.`

Built on `@base-ui/react/dialog`. The canonical surface:

| Layer | Class |
|-------|-------|
| Overlay | `fixed inset-0 isolate z-50 bg-black/10 supports-backdrop-filter:backdrop-blur-xs` |
| Surface | `rounded-xl bg-background p-4 ring-1 ring-foreground/10 max-w-[calc(100%-2rem)] sm:max-w-sm` |
| Title | `text-base leading-none font-medium` |
| Description | `text-sm text-muted-foreground` |
| Footer | `-mx-4 -mb-4 bg-muted/50 border-t p-4 (col-reverse → row sm)` |
| Close | `XIcon` inside `Button variant="ghost" size="icon-sm"` top-right |

**Motion**: `fade-in-0 zoom-in-95` open / `fade-out-0 zoom-out-95` close, 100 ms.

**Two modal flavors are in use**:

1. **Form modal** (CommitModal, SettingsPanel): Title + content + Footer with
   `Cancel` (outline) and primary action (default). Footer is **always**
   right-aligned on `sm:` and column-reverse on mobile.
2. **Decision-list modal** (ResumeModal, ProjectPickerModal): No footer.
   Each option is a card-button (see §3.13). Footer text gives keyboard hints:
   `↑↓ navigate • Enter to select • Esc to cancel`.

`AskUserModal` is a hybrid — uses a footer for `Send` but the questions
are radio-cards (§3.13).

**Sizing**: Default `sm:max-w-sm`. AskUserModal inherits default (questions
scroll inside `max-h-[60vh] overflow-y-auto`). SettingsPanel uses `sm:max-w-md`.

**Buttons inside modals**:

- **Roles → variant**: primary action = `Button` default (filled); Cancel =
  `variant="secondary"`; destructive primary = `variant="destructive"`.
  One primary per footer.
- **`Kbd` chips**: every footer button carries its shortcut chip — Cancel shows
  `<Kbd keys="esc" />`, the primary shows `<Kbd keys="enter" tone="onPrimary" />`
  (or `ctrl+enter` for content-heavy / text-field modals like ShipDialog,
  SettingsPanel, the closure dialogs). Footer uses `flex-nowrap gap-1.5`.
  Canonical references: `TextInputDialog` (branch-rename mini-modal), `ConfirmHost`.
- **Order**: footer is right-aligned on `sm:` with the primary action **last**
  (rightmost), Cancel to its left; column-reverse on mobile so the primary sits
  on top. Decision-list modals have no footer (the cards are the actions).
- **Keyboard**: modals own their keyboard (§1.1 modal-capture). Auto-focus the
  first focusable, walk fields with arrows, `Enter` confirms the primary, `Esc`
  cancels. A primary that submits text binds `Ctrl+Enter` in the field. Wire the
  key for real before adding its chip — a chip that doesn't fire is a lie.

**Destructive confirm**: any destructive action that can be triggered by a
low-friction gesture (a bare-letter verb, a hover icon button) routes through
`confirm()` from `@/lib/confirm` with `destructive: true` before acting — e.g.
clearing plan/spec annotations (`X`). The confirm button takes `variant="destructive"`;
initial focus lands on Cancel so the safe choice is the default. Esc cancels,
Enter confirms (both advertised via `Kbd` chips in the footer). Don't gate
non-destructive or easily-reversible actions behind a confirm.

### 3.9 Command palette / file picker (popover-as-modal)

The `CommandPalette` and `FilePickerOverlay` aren't built on `Dialog`. Their
own pattern:

| Layer | Class |
|-------|-------|
| Overlay | `fixed inset-0 z-50 backdrop-blur-sm bg-black/30` (palette) or `absolute inset-0 z-30 backdrop-blur-sm bg-black/20` (panel-scoped picker) |
| Surface | `rounded-lg border border-border bg-card shadow-2xl max-h-[70vh]` |
| Width | `max-w-lg` (palette) / `max-w-xs` (file picker) |
| Position | `pt-[20vh]` (palette pinned high) / centered (picker) |

The blur is **stronger** than modals (`backdrop-blur-sm`, `bg-black/30`)
because the palette appears on top of an active context — the user is jumping
*through* the UI, not pausing it.

### 3.10 Status dots & progress

**Solid dot** (binary state) — `size-1.5 shrink-0 rounded-full bg-{color}`.
Use for: dirty branch (orange-500), conflict (red-500 + animate-pulse),
session attention.

**Animated dot** — three custom animations live in `globals.css`:

| Class | Use | Animation |
|-------|-----|-----------|
| `animate-session-thinking` | Active mode (sky-400) | Opacity pulse, 1.6 s |
| `animate-session-working` | Tool running (green-500) | Orbital ring, 0.8 s |
| `animate-session-attention` | Awaiting user (orange-500) | Ripple ping, 1.2 s |
| `animate-pulse` (Tailwind) | Conflict urgency (red-500) | Standard pulse |

**Static session states** from Claude Code's reported status (OSC 7501): `done` is a dot, a green ring with a transparent center (`ring-1 ring-inset ring-green-500 bg-transparent`). `error` is not a dot but a red `X` icon (lucide `X`, `size-3 text-red-500`), so it stays distinguishable from `working` and `attention` at 6px under reduced motion and red-green color blindness. Neither animates. `done` shares the working color but not its shape, so the two still differ under reduced motion.

Always wrap inside `SessionIndicator` rather than recreating animations inline.
The three animations above respect `prefers-reduced-motion`; the static `done` and `error` states have no motion to reduce.

**Pane legend** (`TerminalPane`): when the pane frame is drawn, the session's `SessionIndicator` (`xs`) plus its name sit on the top border like a fieldset legend, primary tone while the pane shows the accent border and muted otherwise. The frame reserves 16px of top padding (`pt-4`) for it and lives in an outer `relative` wrapper because the frame is `overflow-hidden`. The name is a render-prop `TooltipTrigger` span with a `z-[70]` positioner so the tooltip clears the fullscreen container.

**Progress bar** (StatusBar context window):
`h-2 w-12 rounded-full bg-muted` track + `h-full rounded-full transition-all`
fill. Color is **threshold-encoded**: ≥90% red, ≥70% yellow, else primary.

**Terminal progress sliver** (`TerminalProgressBar`, fed by the terminal's progress report): a 2px (`h-0.5`) `role="progressbar"` strip on the pane, the quake terminal and the session row. Color encodes the reported state: `bg-primary` normal and indeterminate, `bg-destructive` error, `bg-yellow-500` paused. Indeterminate (no value) slides a third-width bar with `nergal-progress-indeterminate`, animating `transform` only and dropping the animation under `prefers-reduced-motion`; determinate widths are not transitioned.

**Agent indicators** (browser agent access): three marks share the primary accent so "an agent is driving" reads the same everywhere.
- **Pill** (`BrowserToolbar`): `rounded-full bg-primary/15 text-primary` with the agent label and a `Stop` action that stops the agent on this page. The label hides below a `@[640px]` container width, leaving just `Stop`.
- **Strip** (`AgentStrip`, `BrowserPanel`): 2px `bg-primary` bar above the page, `bg-transparent` while idle so the page slot never shifts.
- **Status chip** (`BrowserAgentChip`, status bar): `rounded bg-primary/15 text-primary` with a `Bot` icon, "Agent using browser" and a `Stop` that stops every indicated session.

### 3.11 Drawers (ActivityDrawer, AnnotationsDrawer)

Drawer ≠ modal. Drawer = a horizontal island stacked with `gap-1` below the
main panel. Same `rounded bg-card`, but with `style={{ maxHeight: "30vh" }}`
to bound it.

Header: `h-8` with `border-b border-border` (full strength here, not /50,
because the drawer needs more visual separation from its content). Right side
holds inline actions: `Open as Tab` (text + ExternalLink icon), close (X).

The activity drawer shows the tasks of the session in a mini panel at the left of
its timeline (`w-64`, at most 40% of the drawer, `border-r border-border/30`).
Without tasks there is no panel and the timeline takes the full width. The drawer
takes the accent border while it has the focus, like the other focus zones, and
ends in a `HintBar` for the list that holds the cursor.

**Scrollbars** are 10px with a 2px clear border around the thumb, app-wide. The
thumb colours are `--scrollbar-thumb` and `--scrollbar-thumb-hover`, which the
`ScrollArea` primitive shares.

### 3.12 Lists & nav rows

**Sidebar/sessions row pattern**:
```tsx
<div
  data-nav-item
  data-nav-expanded={…}
  className={`group flex w-full items-center gap-1.5 px-3 py-1
              hover:bg-secondary/40 transition-colors ${
                isActive
                  ? "bg-secondary/60 text-foreground
                     shadow-[inset_2px_0_0_0_var(--color-primary)]"
                  : "text-foreground/70"
              }`}
>
```

**Active-row treatment** is the nergal signature: an **inset 2-px orange
left bar** via `box-shadow`, not a full background highlight. This is the
"current row in a list of peers" pattern.

**Hover-revealed actions**: wrap actions in `hidden group-hover:flex` and
hide the meta info on hover with `group-hover:hidden`. Used in SessionRow.
Panel row actions (Linear, ClickUp) show on hover only; the keyboard cursor
relies on the panel's footer hints instead.

### 3.13 Choice cards (radio-as-button)

When a modal asks the user to pick one of N discrete options (Resume mode,
project picker, AskUser options, commit language):

```tsx
<button
  className={`rounded-md border px-3 py-1.5 text-[11px] transition-colors ${
    selected
      ? "border-orange-500 bg-orange-500/10 text-foreground"
      : "border-border bg-card text-muted-foreground hover:text-foreground"
  }`}
>
```

**Rule**: Use **hardcoded `orange-500`** here (not `--primary`) because the
state needs maximum contrast against the modal background.

This is the **second selection pattern** in the system. The first is the
inset-bar active row (§3.12). They serve different cases:
- **Inset bar** → "this is the current/displayed item in a permanent list"
- **Orange-500 outlined card** → "this is the option you've picked but haven't
  committed yet"

### 3.14 Annotation marks (`globals.css`)

The plan-editor highlighter uses semantic colors via `mark.annotation-{type}`:

| Type | Color | When |
|------|-------|------|
| pending (default) | yellow `#facc15` | Selection-in-progress |
| comment | blue-400 `#60a5fa` | Inline comment |
| replace | green-400 `#34d399` | Suggested replacement |
| insert | green-400 `#4ade80` | Suggested addition |
| delete | red-500 `#ef4444` + line-through | Deletion |

Pinpoint hover/active states are dashed outlines — `outline: 1px dashed
var(--primary)` / `outline: 2px dashed #eab308`.

### 3.15 Window controls (TopBar)

Three traffic-light buttons, **color-encoded by destructiveness**:
- Minimize → `text-amber-500/60 hover:bg-amber-500/10 hover:text-amber-400`
- Maximize → `text-green-500/60 hover:bg-green-500/10 hover:text-green-400`
- Close → `text-red-500/60 hover:bg-red-500/10 hover:text-red-400`

All `size-7`. Don't extend this pattern to other buttons — it's reserved for
window chrome.

### 3.16 ClickUp status & priority glyphs

Two SVG glyphs mirror Linear's issue iconography (ClickUp panel + detail), using
ClickUp's own colors rather than a fixed palette.

**`StatusIcon`** (`src/components/clickup/StatusIcon.tsx`) — a circular workflow
glyph driven by the ClickUp status `type`, colored by the status color:
- `open` → hollow ring · `custom` → **proportional inner pie** (fill =
  `orderindex / (n-1)` of the list's ordered workflow; a small wedge — inner
  `r=2`, with a visible gap to the `r=6` ring — **not** a half-disc) ·
  `done`/`closed` → filled disc + white check.
- `type === null` (pre-migration rows) falls back to the legacy `size-1.5` dot.

**`PriorityIcon`** (`src/components/clickup/PriorityIcon.tsx`) — three ascending
signal bars filled to the priority level (low=1 … urgent=3, urgent in red); a
null priority renders three faint bars so list rows stay column-aligned.

The detail is a **two-column floating panel**: a scrolling main column
(description / sub-issues / comments) + a right **Properties rail** (task id,
status, priority, assignees, due, list + Labels + Fields). Status-group headers
in the panel carry a persistent `bg-secondary/40` band (Linear-style) instead of
the uppercase section-caps used for dividers elsewhere.

---

## 4. Motion vocabulary

| Class / pattern | Speed | Purpose |
|-----------------|-------|---------|
| `transition-colors` | default | Most hover/active state changes |
| `transition-all` | default | Buttons (broader: bg + ring + opacity) |
| `transition-opacity` | default | Hover-revealed actions |
| `transition-transform` | default | Chevron rotation |
| Dialog open/close | 100 ms | `fade + zoom-95` |
| Tooltip open/close | 150 ms (base-ui default) | `fade + zoom-95` |
| `nergal-toast-in` / `-out` | 160 / 120 ms 1× | Toast entry and exit, `fade + scale` |
| `session-thinking` | 1.6 s ∞ | Opacity pulse |
| `session-working` | 0.8 s ∞ | Orbital ring |
| `session-attention` | 1.2 s ∞ | Ripple |
| `zone-flash` | 0.8 s 1× | Inset ring on focus-zone change |
| `animate-spin` (Tailwind) | 1 s ∞ | Loader2 only |
| `animate-pulse` (Tailwind) | 2 s ∞ | Conflict urgency |

**Rules**:
- Never use `transition-all` with non-color properties without testing — it
  catches `transform` and `box-shadow` and can stutter on resize.
- All custom keyframe animations must include a
  `@media (prefers-reduced-motion: reduce)` opt-out.
- Don't add new infinite animations without a clear semantic role; the four
  above already encode "thinking / working / attention / urgency".

---

## 5. Keyboard navigation primitives

Moved to [`patterns.md`](./patterns.md) §5 (focus zones, `data-nav-item`
attributes, modal keyboard, terminal interception) — behavior, not styling.
The visual side stays here: `zone-flash` (§4) and the `[data-nav-selected]`
CSS rule in `globals.css`.

---

## 6. Decision rules (when to use what)

### 6.1 Surface choice

| Need | Use |
|------|-----|
| New top-level region of the workspace | new `ResizablePanel` + `bg-card` island |
| Container inside an existing island | no new surface — just spacing & dividers |
| Modal that takes a decision | `Dialog` from `@/components/ui/dialog` |
| Floating tool that doesn't pause work | popover-as-modal pattern (§3.9) |
| Drawer attached to a panel | sibling island with `gap-1`, `maxHeight` style |

### 6.2 Selection / active state

| Case | Pattern | Color |
|------|---------|-------|
| Currently displayed row in a permanent list | Inset 2px left bar | `var(--color-primary)` |
| Currently active panel button in a row of equals | `text-foreground bg-card` (subtle elevation) | — |
| User is picking from N discrete options (modal) | RadioCard | `border-orange-500 bg-orange-500/10` |
| Form input focused | Focus ring | `ring-ring/50` |
| Menu item hovered/highlighted | `bg-secondary` or `bg-secondary/50` | — |

### 6.3 Color choice

1. Need a **state encoded with semantic meaning** (success, error, warning,
   pending, working)? Use the encoded Tailwind color from §1.2.
2. Need to mark "the user's path" (chosen option, attention, dirty, focus
   target)? Use `--primary` (or `orange-500` if you need higher contrast on a
   modal surface).
3. Need a fill/border for chrome that has no semantic state? Use semantic
   tokens (`muted`, `secondary`, `border`).

### 6.4 Density & sizing

- A new **panel header** is `h-8` or `h-9`, `px-3`, body in `text-[11px]`.
- A new **modal** uses default sizing (`sm:max-w-sm`); only widen if the
  content genuinely needs columns.
- A new **button in a dense bar** is `size-7` icon, `text-muted-foreground`
  default, `text-foreground` active.
- A new **list row** is `px-3 py-1` (sidebar), `px-3 py-1.5` (palette) or
  `px-2 py-1` (menu, §6.5).

### 6.5 `DropdownMenu` primitive

`src/components/ui/dropdown-menu.tsx` wraps `@base-ui/react/menu` and
`@base-ui/react/context-menu` (`MenuRoot`, `MenuTrigger`, `ContextMenuRoot`,
`ContextMenuTrigger`, `MenuContent`, `MenuItem`, `MenuSeparator`). Surface:
`rounded-md border border-border bg-card py-1 shadow-lg` at `z-[60]`; item:
`text-[11px] px-2 py-1`, highlight `bg-secondary text-foreground`, a
`destructive` variant in `text-red-400`. The session menu
(`src/components/session/SessionMenu.tsx`) is its first user. The TopBar
editor picker and the TabBar overflow menu use it too.

---

## 7. Open decisions & gaps

These are unresolved or inconsistent and must be addressed *as a system* the
next time the relevant component is added or revised. Don't add ad-hoc fixes.

### 7.1 No `Select` component

`SettingsPanel.tsx:108` and `git/ShipDialog.tsx:692` use the native HTML
`<select>`. There's no shadcn-style primitive yet.

**Recommended path** (when next select is needed): build
`src/components/ui/select.tsx` on `@base-ui/react/select`, mirroring the
`dialog.tsx` structure (`data-slot`, base-ui primitive + Tailwind tokens).
Surface should use the popover pattern (§3.9): `rounded-md border border-border
bg-card shadow-lg`. Item active state: `bg-secondary text-foreground`.

### 7.3 Toasts (settled)

One facade (`stores/toast.ts`, `toastsAtom`) and one region
(`ui/toaster.tsx`), built on the `@base-ui/react` Toast parts. Nothing else
imports the library. Behaviour and keyboard rules live in
[`patterns.md`](./patterns.md) §17.

| Part | Style |
|------|-------|
| Stack | pinned at the `notice_corner` setting (`notice_corner_browser` while a browser page is visible): `bottom-3` or `top-11`, `left-3` or `right-3`, no level of its own: toasts are `z-[60]` (above dialogs, below tooltips and the which-key hint at `z-[70]`), the request card is `z-[59]` and goes to 49, behind the dialog, while a dialog or the command palette is open; at most the window height minus 56 px; the request card sits at the window edge |
| Region | `w-88`, scrolls when the stack is full |
| Toast | `bg-popover`, `border-2 border-primary` (`border border-border` with the setting `toast_accent_border` off), `rounded-lg`, `shadow-lg`, `p-2.5`; flat list, newest at the bottom |
| Icon | `size-3.5`: success `text-green-500`, error `text-destructive`, info `text-primary` |
| Title / description | `text-xs font-medium` as written / `text-[11px] text-popover-foreground/75`, both wrap anywhere; a description scrolls past 8 lines |
| Action, close | always visible; bordered `text-[11px]` button and an `XIcon` button (24 px hit area, `text-popover-foreground/75`); error toasts also say `Error:` to screen readers |
| Focus ring | `focus:ring-2 focus:ring-inset focus:ring-ring` |

**Motion**: `nergal-toast-in` 160 ms and `nergal-toast-out` 120 ms keyframes
(opacity + scale), both off under `prefers-reduced-motion`.

### 7.4 Empty-state size inconsistency

`text-xs`, `text-sm`, and `text-[11px]` are all used for "No X" empty states
across the codebase (TaskPanel, RightPanel, Sidebar, ActivityDrawer).

**Standard** (apply going forward): `text-xs text-muted-foreground` centered
in a `flex h-full items-center justify-center` parent. Update existing
inconsistencies opportunistically, not as a refactor PR.

### 7.5 Modal vs popover surface inconsistency

- `Dialog`: `bg-background ring-1 ring-foreground/10 rounded-xl`
- `CommandPalette`, `FilePickerOverlay`, dropdowns: `bg-card border border-border rounded-{md,lg}`

These are intentionally different (`Dialog` is a true modal pause; popovers
are navigational), but the ring vs border distinction is weak. **Rule going
forward**: paused-state surface uses `ring-1 ring-foreground/10`; navigational
surface uses `border border-border`.

### 7.6 `KeyBadges` in CommandPalette duplicates `Kbd`

`CommandPalette.tsx:192` reimplements OS-aware keyboard chips. Migrate to
`Kbd` next time the palette is touched, so OS detection lives in one place.

### 7.7 Status-dot color inconsistencies

Active session dot uses `sky-400`, but tool-use activity uses `bg-blue-500`.
Both are "blue states". Pick one (`sky-400` recommended, since it ties to the
canonical `session-thinking` state) and update the activity timeline.

---

## 8. Anti-patterns

Avoid these. They're things the codebase already gets right and we want to
keep right.

- **No new background colors.** Three tiers is the system.
- **No solid `bg-destructive`.** Always use `bg-destructive/10`/`/20`.
- **No emoji in UI text** (the codebase has none today). Status uses
  iconography + color, not emoji.
- **No icons larger than `size-4` in chrome.** If you need bigger,
  reconsider — chrome should be dense.
- **No `border-radius` larger than `rounded-xl`** except for badges
  (`rounded-4xl` pill).
- **No new `transition-all`** on layout-affecting properties (transform,
  height, width). It causes resize stutter; use targeted transitions.
- **No hardcoded primary color.** Use `var(--color-primary)` or `text-primary`
  / `bg-primary` — except in modal RadioCards where contrast-on-dialog
  requires `orange-500` (§3.13).
- **No new infinite animations** without a semantic role (§4).
- **No modals without keyboard navigation.** Every modal must respond to
  Esc; decision modals must respond to ↑↓+Enter and (where ≤9 options) 1–9.
- **No icon-only buttons without `aria-label`.** Tooltip is recommended too,
  but the aria-label is the floor.

---

## 9. Stack reference

Component primitives and their role in the system:

| Library | Used for | File |
|---------|----------|------|
| `@base-ui/react` | All headless interactive primitives | dialog/tabs/tooltip/scroll-area/separator/input/button/badge/toast |
| `tailwindcss@4` + `tw-animate-css` | Styling, animations | `globals.css` |
| `class-variance-authority` | Variant systems for Button/Badge/Tabs | inside each `ui/*.tsx` |
| `react-resizable-panels` | Workspace 3-panel layout | `ui/resizable.tsx` |
| `lucide-react` | All iconography | inline imports |
| `@fontsource-variable/geist` | Typeface | `globals.css` |
| `web-highlighter` | Plan annotations | `plan/AnnotatableMarkdownView.tsx` |

When adding a new primitive type, prefer `@base-ui/react` first — every
existing primitive is built on it, and consistency in headless behavior
(focus management, portal rendering, data-state attributes) matters more than
a marginally better API in another library.

---

## Maintenance

When you add or significantly change a component:
1. If it follows an existing pattern in §3 — no DESIGN.md change needed.
2. If it introduces a new primitive (e.g. fills the §7.1 Select gap) — move
   the entry from §7 (Open) to §3 (Component patterns) with the actual tokens.
3. If it introduces a new color, animation, or surface tier — update §1, §4,
   or §2, mirror it in the YAML front matter, *and* note why the new addition
   was necessary.
4. If it's interaction behavior (keyboard, selection flow) — it belongs in
   `patterns.md`, not here.

Keep the prose under ~700 lines (front matter excluded). If a section needs
more depth, link to a focused sub-doc rather than expanding here.
