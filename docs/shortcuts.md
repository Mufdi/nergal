# Keyboard shortcuts — layer conventions, never-bind list, deliberate shadows

Nergal's global dispatcher intercepts keydown at window-capture *before* the
agent PTY, so every shortcut it claims permanently shadows that combination
for the agent CLI underneath. This file records the *rules* that keep that
trade-off sane: where a new binding belongs, what must never be bound, and
which shadows are accepted on purpose. The binding table itself — what each
key currently does — lives in `src/stores/shortcuts.ts` (source of truth) and
`docs/patterns.md` §1 (quick reference). Read both before adding or changing a
shortcut.

## The 4-layer model

| Layer | Keys | Allocation rule |
|-------|------|------------------|
| **Core** | bare `Ctrl+{key}` | Reserved for OS/browser/editor-mirroring globals only (session switch, palette, save, close, fullscreen, the leader key itself). Effectively closed — don't add here. Two deliberate exceptions jump straight to a zone: `Ctrl+Ñ` focus terminal (`code: Semicolon`) and its sibling `Ctrl+{` focus right panel (`code: Quote`, the key right of Ñ). |
| **Surfaces** | `Ctrl+Shift+{letter}` | Panels/nouns the user opens dozens of times a session. Nearly saturated (`u` is reserved by IBus, see below); a new panel almost never gets a free slot. `Ctrl+Shift+F` is find in the focused terminal; the Files panel lives at `leader Shift+F`. |
| **Leader** | `Ctrl+Space` then `{key}` | **Default home for new features.** Flat namespace in v1 — a family gets a direct letter (`leader p`), not a sub-prefix (`leader g p`); depth-2 groups are a documented future evolution, not implemented. |
| **App-scope** | a marked subset of Core/Surfaces | Not a separate keyspace — a `scope: "app"` tag on an existing Core/Surfaces entry that yields to the agent CLI under `keyboard_ownership: "agent"` while terminal/quake holds focus. |

**Direct-Alt exceptions** sit outside the four layers: `Alt+←/→` walk the
zones and panes, `Alt+↑/↓` scroll (app-scope), and `Alt+}` opens a shell pane,
the sibling of `Ctrl+}` for quake (`Alt+}` first shows a shell that lost its
pane in an interface reload, before it starts a new one). Both `}` combos are layout-dependent and
match real Ctrl/Alt only, so AltGr typing of `}` never fires them. Don't grow
this set: a new action still starts in the leader.

**Promotion rule**: a shortcut is born in the leader. It only moves up to
`Ctrl+Shift` once it has *daily-use evidence* — used constantly enough that
the extra keystroke measurably costs flow, not just "feels important." This
is deliberate friction: the Surfaces tier is small and finite, so promotion
must be earned, not assumed at design time.

## Never-bind list

Nergal must never claim these, globally or in the leader's continuation set,
because they belong to something underneath that has priority. Grouped by
**stable class** (these rot slowly) rather than per-key inventory (that rots
every CLI release — the full per-key audit lives in the vault, see
Provenance below).

- **Terminal signals** — `Ctrl+C` (SIGINT), `Ctrl+D` (EOF), `Ctrl+Z`
  (SIGTSTP), `Ctrl+\` (SIGQUIT). Intercepting any of these interrupts or kills
  the agent process from under the user; this is exactly the misclick class
  D2's passthrough design exists to prevent (a leader continuation that isn't
  a real binding is a safe no-op, never a forwarded raw key).
- **IME / DE reservations** — `Ctrl+Shift+U` (IBus Unicode input, Linux),
  `Ctrl+Space` as an OS-level toggle (macOS input-source switch, Windows CJK
  IME) — this is exactly the leader key itself, hence the documented fallback
  keys and per-OS pre-flight below, not an outright ban.
- **Readline families** — `Ctrl+A/E` (line start/end), `Ctrl+K/U` (kill to
  end/start), `Ctrl+W` (kill word), `Ctrl+R` (reverse search), `Ctrl+L` (clear
  screen), `Ctrl+P/N` (history). These are muscle memory for anything backed
  by GNU readline or a readline-alike (shells, many CLI prompts) — nergal only
  claims a member of this family when it's also mirroring an OS/browser
  convention (e.g. `Ctrl+L` inside the browser panel's own URL bar).
- **CLI leaders** — whatever prefix/editing keys the *currently installed*
  agent CLIs claim for themselves (history navigation, external-editor
  invocation, their own internal command palettes, etc.). This class is
  intentionally under-specified here: it's exactly the set that changes
  release to release, which is why re-verification is event-driven (see
  Provenance) instead of a standing per-key list in this file.

## Deliberate shadows + mitigations

Nergal's default (`keyboard_ownership: "nergal"`) claims `Ctrl+B/W/S/L`,
`Alt+↑/↓` and `Ctrl+Enter` (fullscreen terminal) globally, shadowing native
agent bindings (background-command, delete-word, save-session, clear-line,
scroll-history, and Claude Code's send-now since v2.1.275 — whatever the active
CLI does with them). Send-now stays reachable through `leader .` then
`Ctrl+Enter`, or CC's own `Ctrl+X Ctrl+S`. While the app has not pushed kitty
keyboard flags (flags 0, or flags that hold neither bit 1 nor bit 8), Claude
Code does not enable modifyOtherKeys, so in every session the PTY input path
writes `Shift+Enter` as LF and Ctrl+Backspace is Ctrl+W (the legacy encoder
output); for Claude Code sessions it also writes `Ctrl+Enter` as `CSI 27;5;13~`
itself (`claude_code_key_override` in `src-tauri/src/pty.rs`), while other
agents and shells keep the encoder's `\r`. Once the app pushes kitty flags
with bit 1 or bit 8 (Claude Code and Codex push flags 5) those overrides stop and the session encodes keys itself
(`src-tauri/src/terminal/kitty_keyboard.rs`): modified Enter, Tab, Backspace
and Escape, Ctrl/Alt chords and F13+ go out as kitty `CSI u`, text and plain
Enter/Tab/Backspace stay as plain bytes, and arrows and F1-F12 keep the legacy
xterm forms. modifyOtherKeys has no effect while the flags are active and is
cleared locally when the flags go inactive. Key release events are not sent.
`NERGAL_DISABLE_KITTY_KEYBOARD=1` restores the previous behavior for new
sessions. Two mitigations, layered:

1. **`leader .` passthrough** — the next keystroke after `leader .` (Ctrl may
   stay held) forwards
   verbatim to the active PTY, so a shadowed agent shortcut is always at most
   one extra prefix away. This is the general-purpose escape hatch and works
   regardless of ownership mode.
2. **`keyboard_ownership: "agent"`** — flips the small `scope: "app"` set to
   yield to the PTY whenever the terminal/quake zone holds focus, recovering
   native muscle memory for users who lean on those specific agent bindings
   constantly. Toggle in Settings → Keymap; see `docs/patterns.md` §1.4.

### Activity drawer: bare `C` and `D`

With the keys in the activity drawer, `C` clears the list that holds the cursor
(the completed tasks of the mini panel, or the timeline) and `D` deletes the
selected task. `←` and `→` move the cursor between the two lists. `leader a` opens
the drawer, focuses an open one, and closes it once it has the focus; `Ctrl+W`
closes it too. The drawer stops both letters, so no panel behind it acts on them, and the
sidebar does not take them for its selected row. A `D` with the mouse over a
sidebar row still deletes that row (`docs/patterns.md` §8). Neither letter is a
registry entry; `leader t` (Clear Completed Tasks) works from anywhere.

### Text size: `Ctrl` with `+`, `-`, `0`

`text-size-increase`, `text-size-decrease` and `text-size-reset` size the text of
the focused terminal or right panel, in both ownership modes. This shadows
`Ctrl+-` of whatever runs in the terminal, accepted because `Ctrl+-` is the
zoom chord of browsers and editors, and the agent keeps its undo on
`Ctrl+Shift+-`. `leader .` then `Ctrl+-` still sends `Ctrl+-` to the PTY.

The default chords match the typed character (`+`, `-`), an unshifted `=` on the
US key, the numpad keys and the `0` digit, because `+` and `-` sit on different
physical keys per layout. A binding of another action on the same physical key
wins, a rebound action loses all its default chords, and a `Ctrl+0` binding
saved before these actions existed stays. A native browser page does not
receive these chords from Nergal.

### Browser page: `Ctrl+Shift+R`

While a browser page holds focus, `Ctrl+Shift+R` is a hard reload of that page
and `revise-or-resolve` does not run: the browser chord wins in
`buildIntercepts` (the chord appears once, as kind `action`) and the key is
replayed nowhere. Mitigation: click out of the page, open the palette or press
`Ctrl+L` first; `revise-or-resolve` runs everywhere else, and the palette entry
stays available.

### Browser panel: `Ctrl+Tab`

While keyboard focus is in the browser panel (its page, URL bar, tab strip or
toolbar) and the session has two or more browser tabs, `Ctrl+Tab` and
`Ctrl+Shift+Tab` cycle the browser tabs instead of the right-panel tabs. A page
reports the chord through the GTK key filter; the chrome goes through
`tabCycleTarget` in the global `next-tab` and `prev-tab` handlers. Mitigation:
with one browser tab the chords cycle the right-panel tabs as before, and a
click on another panel tab leaves the browser from any tab count.

### Toasts: `F6`

While at least one toast shows, bare `F6` moves the keyboard to the toast
region instead of reaching the terminal; with no toast, or with a modifier, the
terminal gets it. It is not a registry entry: a user binding on `F6` wins
outside the region. `F6` inside a native browser page does nothing, and so does
`F6` while a modal dialog or the command palette is open.

While the focus is on a toast only the toast keys work (see
`docs/patterns.md` §17). No shortcut runs there, the chord in an `Undo (…)`
label included: use it from outside the region, or press the button.

## Mode-independent exceptions

Four chord groups stay fixed regardless of `keyboard_ownership` — they aren't
part of the nergal/agent dispute this switch arbitrates:

- **Quake tab-management overrides** — `Ctrl+W` / `Ctrl+Shift+T` while a quake
  shell holds focus are hardcoded nergal-owned in both modes: a quake shell is
  nergal UI hosting a plain shell, not the agent CLI, so the ownership switch
  (which is about the *agent* dispute) doesn't apply. The shell's own readline
  `Ctrl+W` is still reachable via `leader .`.
- **Shell pane close** — `Ctrl+W` with a shell pane (`Alt+}`) focused in the
  terminal zone closes that pane and kills its shell, in both modes, for the
  same reason as quake: the pane hosts a plain shell, not the agent CLI.
  Readline's `Ctrl+W` stays reachable via `leader .`. With the sidebar zone
  focused, `Ctrl+W` keeps its normal meaning (soft-close the session).
- **Browser-iframe Tauri reserved set (iframe fallback only)** —
  `Ctrl+T/W/Tab/Shift+Tab`, `F5`, `Ctrl+R`, and `Ctrl+Shift+0`
  (`browser:toggle-mode`) are registered as OS-level globals in
  `src-tauri/src/browser.rs` (`RESERVED_SHORTCUTS`) so they fire even while a
  cross-origin `<iframe>` traps keyboard focus — ordinary registry shortcuts
  (leader included) go silent there. A native page view (the default on Linux)
  does not use this set: its GTK key filter intercepts the chords the frontend
  pushes with `browser_webview_set_key_intercepts` (`buildIntercepts` in
  `src/lib/browser/keyIntercepts.ts`, rebuilt from the resolved registry, so a
  rebound shortcut is followed). Chords outside that set, such as `Ctrl+B`,
  `Ctrl+S`, `Ctrl+Enter` and the editing chords, reach the page. `Alt+ArrowLeft`
  and `Alt+ArrowRight` stay in the set as zone moves, so they keep moving zone
  focus from a page. `Ctrl+Shift+0`
  is a deliberate survivor here even though the *global* zen shortcut moved to
  `leader 0`: it's a different mechanism (OS-level bypass, iframe-scoped) kept
  alive specifically because the registry can't reach the iframe.
- **Browser agent stop**: `leader k` (`browser-agent-stop`, a regular registry
  entry) turns the agent permission off for every session whose browser
  indicator is showing, the same as the status-bar chip. The Stop button in the
  pill stops only the session it belongs to. The OS-level chord
  `Ctrl+Alt+Shift+.` is not in the frontend registry: the backend registers it
  only while an agent action runs and it stops every session with an indicator.
  On Wayland the grab may not fire, so the pill, the chip and `leader k` are the
  guaranteed paths.
- **Translate document**: `leader j` (`toggle-translation`) switches the shown plan,
  spec artifact, vault note, markdown preview or PR guide (its description, titles and
  explanations) between the original and its translation. It does nothing in other
  views, and agents cannot run it. With a PR open in the panel and in the full view,
  only the full view answers it.
- **Markdown preview**: `leader shift+m` (`toggle-markdown-preview`) switches the
  active markdown file tab between Source and Preview, and a vault note tab
  between its reading view and its editor (a read-only note says why instead; an
  agent never opens the editor). A spec tab switches the shown artifact between
  reading and editing under the same rules. It does nothing on other
  tabs. While the keyboard focus is in the scratchpad panel, it switches the
  scratchpad between live preview and source instead. One chord for both directions: `Shift+←/→`, the chip pattern, selects
  text in the editor.
- **Markdown view links**: `Tab`, `Shift+Tab`, `Enter` and `Escape` on the
  links and image placeholders of a rendered markdown view, handled by
  `src/lib/markdownLinkKeys.ts` ahead of the dispatcher. Not registry entries
  and not rebindable; `docs/patterns.md` §18 has the contract.
- **Tracker search**: `Ctrl+F` focuses the search field of the Linear or ClickUp
  panel while the keyboard focus is in that panel, not while a dialog, a floating
  detail or the terminal has it. A panel listener, like the Settings search: not
  a registry entry and not rebindable.

## Leader mechanics summary

- **Two discrete key-presses**, not a held chord: `Ctrl+Space` then a second
  key. 2000 ms timeout; `Esc` or re-tapping `Ctrl+Space` cancels.
- **Which-key popover** mounts after a 150 ms hesitation (derived live from
  the resolved registry, grouped by family) — fluent users resolve the chord
  before it ever appears.
- **Continuation resolution**: a plain key fires its continuation;
  `Ctrl+<continuation-letter>` is tolerated as the same continuation (sloppy
  chording — VS Code users often keep Ctrl held from the leader press);
  `Ctrl+<anything else>` is a safe no-op with a which-key hint — it never
  reaches the PTY. `leader .` enters **raw mode**: the next keystroke forwards
  verbatim to the active PTY (zone-aware: session terminal or quake shell).
- **Rebindable with declared bans** (post-walk revision 2026-07-03): `leader`
  and `focus-terminal` are ordinary rebindable rows in Settings → Keymap
  (they were UI-locked in the original design; the user opted for rebind +
  validation instead). Protection comes from `RESERVED_COMBOS` in
  `src/lib/keymap.ts` — a declared list of OS/DE-owned combos (IBus unicode
  input, GNOME open-terminal / lock-screen / workspace-switch) that
  `validateCombo` rejects with the reservation as the reason. Still locked:
  `command-palette` and `session-1..9`. Documented leader fallback: `ctrl+.`.
- **Focus terminal key label**: the binding targets the physical key right of
  L (`code: Semicolon`) — Ñ on Spanish/LA layouts, `;` on most others. Where
  the Keyboard API exists (Chromium-based webviews) the label adapts via
  `initKeyboardLayoutLabels()`; WebKitGTK lacks the API, so Linux shows the
  Ñ default. The match is by `event.code` either way, so the label is purely
  cosmetic.

## Per-OS leader pre-flight

`Ctrl+Space` is not universally free:

- **macOS**: default input-source-switch shortcut (System Settings → Keyboard
  → Keyboard Shortcuts → Input Sources). Disable it there, or rebind the
  leader row in Settings → Keymap (fallback: `ctrl+.`).
- **Windows**: common CJK IME toggle (Microsoft Pinyin, Japanese IME, …).
  Same fallback applies.
- **Linux / IBus**: verified free on the dev machine 2026-07-02 — GNOME/IBus
  default to `Super+Space` for input-source switching, not `Ctrl+Space`.

## Agent classification

Every id in `src/stores/shortcuts.ts` has a row in the `ACTIONS` table of `src-tauri/src/ctl/commands/ui_actions.rs` (the `ui.action` command lists and runs them). A row has a class (view, session, zone, dialog, editor or excluded) and a destructive rule (always, never, or depends on the focus zone). A new shortcut id without a row fails the Rust test that parses `shortcuts.ts`; add the row in the same change. Ids that another command replaces (`session-1..9` by `session.open`, `command-palette` by `palette.set`, `terminal-find` by `session.search-output`) are excluded and name that command.

`keymap.set` (agent control) validates a binding with the same validator as the Settings keymap editor, so the never-bind list and the reserved combos above apply to it unchanged. It adds no binding of its own, and rebinding a protected action asks the user like `ui.action` does.

## Provenance

Audited 2026-07-02 against the four installed agent CLIs: Claude Code 2.1.199,
Codex 0.142.0, OpenCode 1.17.9, pi 0.73.1. The full per-CLI keybinding
inventory (the part that actually rots release to release) lives in the vault
— `Obsidian23/Records/Projects/Nergal/Shortcuts restructure proposal.md`, Apéndice B —
not here. Re-verification is event-driven, not scheduled: the CC
release-review sweep protocol (`project_cc_release_review.md` in Claude's
memory) gains a "new keybindings?" checklist item, so a per-key recheck only
happens when a CLI release actually changes something, and `validateCombo` +
this file's never-bind classes are what a new binding gets checked against at
that moment.
