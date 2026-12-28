# Build evidence: markdown-link-keyboard (FRI-789)

Run from the worktree root.

## Commands

`pnpm vitest run src/lib/markdownLinkKeys.test.tsx`

```
 Test Files  1 passed (1)
      Tests  20 passed (20)
```

`pnpm vitest run`

```
 Test Files  437 passed (437)
      Tests  3505 passed (3505)
```

The log also holds a happy-dom `Failed to load iframe page "about:blank"` trace from `ArtifactsPanel.test.tsx`; the file passes.

`npx tsc --noEmit`: exit 0, no diagnostics.

`pnpm build`: exit 0.

```
dist/assets/index-C1wVx6_e.js    2,561.50 kB | gzip: 789.54 kB
(INEFFECTIVE_DYNAMIC_IMPORT warnings for modules this change does not import dynamically)
✓ built in 10.17s
```

`git hash-object src/lib/markdownLinkKeys.test.tsx`: `e694c79f766e07e304e9930efb0f80a91ce489fd`, equal to `handoff/.red-tests`.

## Deviations from the plan

- `Tab` tries the following stops until one takes the focus, so a hidden stop cannot hold the user before it.
- The loaded-image wrapper exists only after a keyboard or script reveal. A mouse reveal renders the bare `img`, as before.
- The dialog pass rule looks for dialog content in the whole document, as the dispatcher does, not only around the target.
- A note link that resolves to the open note also moves the focus to the panel.

## Not verified

Tasks 7.1, 8.3 and 8.4 need the running app (WebKitGTK): the ring in a dark and a light theme, footnote links, and the walk.
