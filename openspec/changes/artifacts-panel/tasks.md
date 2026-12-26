Read `plan.md` first.

## 1. Parse publishes

- [ ] 1.1 Test (Red): "Publishes of both routes appear newest first", "A newer publish replaces the older one", "A subagent publish is listed" (Rust, `artifacts_tests.rs`, synthetic records)
- [ ] 1.2 Implement `collect` in `agents/claude_code/artifacts.rs` (plan step 1)

## 2. Filter records, links and conversations

- [ ] 2.1 Test (Red): "Reads and failed publishes add nothing", "Foreign links are dropped", "One artifact published by both routes appears once"
- [ ] 2.2 Add the record filter, the link filter and the merge by link
- [ ] 2.3 Test (Red): "A continued conversation keeps the earlier publishes", "A conversation without a transcript file", "A preview of an unlisted artifact is refused"
- [ ] 2.4 Implement the two commands and register them (plan step 2)

## 3. Page rules and safe preview

- [ ] 3.1 Test (Red): "Preview availability follows the local file", "An edit without a local file drops the preview", "A second page does not replace the entry page"
- [ ] 3.2 Add the page rules
- [ ] 3.3 Test (Red): "Active content is neutralised" (document builder plus the frame's `sandbox` attribute)
- [ ] 3.4 Implement `previewDocument.ts` and the preview frame

## 4. Panel states

- [ ] 4.1 Test (Red): "A conversation without publishes", "A Codex session", "A failed read shows a message"
- [ ] 4.2 Implement the list, the preview and the states in `ArtifactsPanel.tsx`
- [ ] 4.3 Test (Red): "The list reloads when a turn ends", "A new conversation replaces the list"
- [ ] 4.4 Implement the reload, the preview close and the request numbering
- [ ] 4.5 Test (Red): "A session start of the same conversation keeps the preview", "A reload keeps the selected entry", "A preview reply after Escape is ignored"
- [ ] 4.6 Implement the conversation comparison, the selection by id and the invalidation on close

## 5. Open and keyboard

- [ ] 5.1 Test (Red): "Open sends the link to the external browser", "Keyboard moves, previews and opens", "Leaving the preview with the mouse keeps the keys"
- [ ] 5.2 Implement "Open", the cursor navigation, the focus return and the hints footer

## 6. Entry points

- [ ] 6.1 Test (Red): "Top bar and palette reach the panel", "An agent opens the panel without taking focus"
- [ ] 6.2 Register the panel and the `open-artifacts` action (plan step 5)
- [ ] 6.3 Update `docs/patterns.md` and `docs/architecture.md`

## 7. Verification

- [ ] 7.1 Full check of `AGENTS.md`: `clippy -- -D warnings`, `cargo test` (with `GIT_CONFIG_GLOBAL=/dev/null`), `cargo fmt --check`, `npx tsc --noEmit`; also `npx vitest run`
- [ ] 7.2 Built app (the CSP applies only there): the styles of a preview show; the page fills the preview area without border or margin; a page without its own background is readable with a dark theme; its script does not run; clicks on a link, a shadow-root link and a `#` link change nothing; after a click in the page and a mouse leave, `Escape` returns to the list
- [ ] 7.3 Built app: publish one artifact in a session; it appears after the turn ends; "Open" reaches the external browser
