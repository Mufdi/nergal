# Coding conventions

Project-specific rules. Standard language conventions are not duplicated here.

## Rust style

- `for` loops over iterator chains when iteration is non-trivial.
- `let ... else` for early returns.
- Shadow variables to refine through pipelines (`let raw = ...; let parsed = ...`); do not invent prefixed renames.
- Newtypes over bare `String` / `bool` for domain identifiers.
- Match all enum variants explicitly. No catch-all wildcards on owned enums.
- No `unwrap()` / `expect()` outside tests — propagate with `anyhow` and `?`.
- `///` doc comments on every public item (RFC 1574 style: summary sentence, then optional sections / examples).
- No `//` inline comments explaining WHAT — only WHY.

## React / TypeScript

- Jotai atoms for all shared state. Keep atoms primitive and composable.
- Subscribe with `useAtomValue()`; mutate with `useSetAtom()`.
- Frontend → backend via `invoke<T>(command, args)`. Never construct shell commands client-side.
- Backend → frontend via Tauri `listen()`. Translate to atom updates in `src/stores/hooks.ts`.
- TailwindCSS utility classes; shadcn/ui primitives.
- Terminal lives outside React. `terminalService.ts` owns the canvas + glyph atlas and renders rows from its own grid-update channel (`terminal_attach`). Do not introduce xterm.js.
- Keyboard shortcuts use `event.code` (not `event.key`) — WebKitGTK Linux bug.
- Verify `src/stores/shortcuts.ts` before adding a binding. Collisions silently break existing flows.
- Keyboard-nav popovers: scroll must follow the index cursor (`scrollIntoView({ block: "nearest" })`) with a sticky hints header + `scroll-mt-*` rows — see `docs/patterns.md` §5.6.

## Component tests

Write a logic test (`*.test.ts`, node environment) when the behaviour lives in a store, a helper or a reducer-like function. It is faster and fails closer to the cause.

Write a component test (`*.test.tsx`) when the behaviour only exists once React renders: what the UI offers or hides, what a click or a key press leads to, or what mounting and unmounting acquire and release.

- Start the file with `// @vitest-environment happy-dom`. The default environment stays node.
- Render with `@testing-library/react` and act with `@testing-library/user-event`. Assert on what is rendered, not on component internals.
- Mock only the Tauri boundary (`@/lib/tauri` or `@tauri-apps/*`).
- Give each test its own Jotai store (`<Provider store={createStore()}>`). Code that reads `appStore` directly shares it across the tests of one file, so use distinct ids or reset the atoms.
- `src/test/setup.ts` unmounts rendered trees between tests.

happy-dom is not WebKitGTK, so a passing component test does not replace a walk for these:

- The WebKitGTK keyboard bugs behind the `event.code` rule do not reproduce. user-event builds its own `key` and `code` values.
- WebKitGTK does not apply `:focus-visible` after a programmatic `.focus()`. No test here sees that.
- There is no layout: sizes are zero. CodeMirror measurement, scrolling and the canvas terminal still need a walk.

## Comments

Only WHY, never WHAT. A useful comment explains:

- A hidden constraint or invariant.
- A workaround for a specific upstream bug (link the issue or describe the symptom).
- A non-obvious motivation for a design choice.
- A pointer to authoritative context (`see openspec/specs/X/spec.md §Y`).

Restating the next line of code is not a comment.

## Project hygiene

- No TODO / FIXME — open an issue or an OpenSpec change instead.
- Absolute paths in tool calls.
- Run independent operations in parallel when reasonable.
- Read before Write/Edit.
