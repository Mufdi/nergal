## 1. Passages and structure

- [ ] 1.1 Add `unified`, `remark-parse` and `@types/mdast` at the locked versions
- [ ] 1.2 Test (Red), new `src/lib/markdown/translation.test.tsx`, rendered through `MarkdownView`: "Protected parts are identical after the translation", "Markdown in an answer stays plain text", "Marks can move with the word order", "Text that is only bold or only a link is translated"
- [ ] 1.3 Write the splitter, the plugin and the `translation` prop of `MarkdownView`
- [ ] 1.4 Test (Red), same file: "Bad answers are rejected"
- [ ] 1.5 Write the answer check

## 2. Backend gate

- [ ] 2.1 Test (Red), new `src-tauri/src/mcp/summary/translate_tests.rs`, with an env that counts calls: "A disabled project sends nothing", "An agent that keeps tools is refused". Name one case per code: `off`, `not_configured` (no URL, no model, no key), `bad_language`, `no_session`
- [ ] 2.2 Write the request entry with its checks and the shared command resolution
- [ ] 2.3 Test (Red), same file: "Claude Code runs with no tools" (spawn plan and prompt text), "Failures leave no document text in the log" (captured tracing output and the length of the message)
- [ ] 2.4 Write the prompt, the answer parser and the error codes. Parser cases: plain object, fenced object, missing key, no object
- [ ] 2.5 Test (Red), same file: "A call without an answer ends" (paused clock and a semaphore owned by the test; the slot is free after; a wait for a slot ends as `busy`)
- [ ] 2.6 Add the limits, the slot and `cancel_translation`. A unix test with a fake `claude` script proves that cancel ends the process

## 3. Language setting

- [ ] 3.1 Test (Red), Rust config and ctl tests: "Empty and invalid languages"; and `src/components/settings/summaryTranslation.test.tsx`: "The saved language is used", "An invalid language never blocks turning summaries off"
- [ ] 3.2 Add the config field, its patch, payload, settable key and validation, and the field in the summary section

## 4. Toggle and memory

- [ ] 4.1 Test (Red), new `src/stores/markdownTranslation.test.tsx`, with the Tauri boundary mocked: "The button shows the translation and returns to the original", "A translation in memory costs nothing", "A document without prose sends nothing"
- [ ] 4.2 Write the store, the hook and the controls, and wire the plan view
- [ ] 4.3 Test (Red), same file: "A lost mark keeps the original", "An answer that is not the requested format is an error", "Summaries off sends nothing", "Each failure has its own notice"
- [ ] 4.4 Add the error notices, the retry of missing passages and "Open Settings"
- [ ] 4.5 Test (Red), same file: "A new plan version drops the translation", "A change during the run stops it"
- [ ] 4.6 Add the changed state
- [ ] 4.7 Test (Red), same file: "A long document goes in parts", "A document that is too long is refused", "Cancel stops the call" (cancel call, dropped answer and focus; 2.6 proves the process part)
- [ ] 4.8 Add the request plan, the progress and the cancel

## 5. All views and the shortcut

- [ ] 5.1 Test (Red), new `src/components/translationViews.test.tsx`: "Each view offers the translation", "Source and refused previews have no button"
- [ ] 5.2 Wire the spec, vault note and Preview views, and register `leader j`
- [ ] 5.3 Test (Red), same file: "Looking at another document changes nothing", "A failed read is not a change"
- [ ] 5.4 Tie the read text to its document in the spec and vault note views
- [ ] 5.5 Test (Red), `src-tauri/src/ctl/commands/ui_actions_tests.rs`: "An agent cannot start a translation" (free mode off and on, no prompt shown); and in `src-tauri/src/ctl/commands/integrations/review_round1_tests.rs`: "Rebinding toggle-translation asks". The other scenarios of the two modified requirements have tests that must stay green: "Collision names the other action", "Valid override saves", "Rebinding a guarded action asks", "Rebinding browser-agent-stop asks", "Rebinding a harmless action does not ask", "Locked action", "Reserved combo", "Unknown action", "Setting the default removes the override", "A non-canonical binding is stored canonically", "A non-canonical default still removes the override", "Reset of a harmless action does not ask", "Reset of a protected action asks", "Reset all asks", "The always set is pinned", "A read never asks"
- [ ] 5.6 Add the action row, the coverage rows, the protected shortcut and the reworded texts
- [ ] 5.7 Update `docs/shortcuts.md` and `docs/patterns.md` §1.3

## 6. Annotations

- [ ] 6.1 Test (Red), new `src/components/plan/translationAnnotations.test.tsx`: "Translating leaves annotation mode", "A run that ends during an annotation waits" (plan and spec), "The plan can be answered from the translation"
- [ ] 6.2 Test (Red), same file: "A waiting translation is dropped when the plan changes", "Annotating one document does not hold back another"
- [ ] 6.3 Test (Red), new `src/components/spec/SpecPanel.translation.test.tsx`: "A translated spec cannot be annotated"
- [ ] 6.4 Block annotation mode while the translation shows, in both panels, add the ready notice and close the hidden toolbar

## 7. Verification

- [ ] 7.1 `npx tsc --noEmit` and `npx vitest run`
- [ ] 7.2 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [ ] 7.3 Manual, isolated profile, summaries on with Claude Code: translate a real plan of about 10 KB. Tables, code and links look like the original and the Spanish is neutral
- [ ] 7.4 Manual: cancel a run. The `claude` process is gone from the process list
- [ ] 7.5 Manual: the button and the notice fit in a narrow right panel in all four views
