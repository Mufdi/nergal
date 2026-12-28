Linear: FRI-789

## Why

In a rendered markdown view, the panels consume `Tab` and `Shift+Tab`. The user can open a link or load an image placeholder only with the mouse.

## Scope

- `Tab` and `Shift+Tab` move between the links and image placeholders of a markdown view.
- `Enter` activates the focused one. `Esc` gives the focus back to the view.
- The focused link or placeholder shows a visible ring.
- One shared mechanism covers the plan, spec, vault note, file preview, Linear, ClickUp and transcript views.
- `docs/patterns.md` and `docs/shortcuts.md` describe the keys.

## Non-goals

- The release notes in Settings keep their behaviour. Settings is a dialog with its own `Tab` order.
- No new global shortcut and no registry entry.
- `Tab` does not reach other controls of a panel, such as header buttons.
- No focus recovery when other code replaces the content, such as a new plan text, a tab change or a note tab that reads its note again. No element has the focus then, as today. The focus zone stays. In the plan and the note tab, their letters keep working. In the Linear views they do not, until the focus is back. In the right panel, `Ctrl+{` focuses the panel, and `Tab` then enters the links again. In the floating Linear detail, a click on the body gives the focus back.

## Decisions

These are settled defaults of the orchestrator. They are reversible.

- `Tab` and `Shift+Tab` follow the document order of the links and placeholders, as native order does.
- `Enter` activates. `Esc` gives the focus back to the view itself.
- After the last one, and before the first one with `Shift`, `Tab` does what it does today. There is no wrap.
- `Esc` restores today's behaviour at once, with no need to walk through every link. The next `Tab` enters the links again.
- A view without links behaves as today.
- The ring uses plain focus and is inset, because WebKitGTK skips the keyboard-only ring after a scripted focus.
- The keys of each view keep working while a link has the focus, except `Enter` and `Esc`.
- One mechanism serves all markdown views. No view has its own copy.

Planner decisions, also reversible:

- The focus stays on a link after `Enter`, also in views that move the focus on a click.
- `Enter` sends a click to the link. The existing click handler and its URL checks decide what opens.
- Only an action of the user inside the view moves the focus: a note link that opens another note, and a loaded image.
- A click may also show the ring on a note link, because that link takes the focus on a click.

## Capabilities

- New: `markdown-link-keyboard`.
- Modified: none. `markdown-file-preview` keeps its requirements: images stay inert until activated, and relative links do nothing.

## Risk

risk_tier: critical — `Enter` becomes a second way to open URLs and notes from markdown that other people or agents wrote. The mechanism also stops key events before every other handler. It adds no new open path, URL scheme, IPC command or lock.
