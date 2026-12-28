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

## Review round 1 fixes (tasks 8.2, 8.3, 9.2, 9.3)

`pnpm vitest run src/lib/markdownLinkKeys.test.tsx src/lib/markdownLinkKeys.review.test.tsx`

```
 Test Files  2 passed (2)
      Tests  26 passed (26)
```

`pnpm test` (the first run failed 3 tests of `markdownLinks.test.ts`, "leaves an in-page link to the webview"; this is the run after the fix):

```
 Test Files  438 passed (438)
      Tests  3511 passed (3511)
```

`npx tsc --noEmit`: exit 0.

Deviation: a `#` link whose target is nowhere in the document keeps native handling, as the existing test above requires. Whether WebKitGTK keeps the focus there is not verified.
