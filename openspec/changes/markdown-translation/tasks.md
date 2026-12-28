## 1. Passages and structure

- [x] 1.1 Add `unified`, `remark-parse` and `@types/mdast` at the locked versions
- [x] 1.2 Test (Red), new `src/lib/markdown/translation.test.tsx`, rendered through `MarkdownView`: "Protected parts are identical after the translation", "Markdown in an answer stays plain text", "Marks can move with the word order", "Text that is only bold or only a link is translated"
- [x] 1.3 Write the splitter, the plugin and the `translation` prop of `MarkdownView`
- [x] 1.4 Test (Red), same file: "Bad answers are rejected"
- [x] 1.5 Write the answer check

## 2. Backend gate

- [x] 2.1 Test (Red), new `src-tauri/src/mcp/summary/translate_tests.rs`, with an env that counts calls: "A disabled project sends nothing", "An agent that keeps tools is refused". Name one case per code: `off`, `not_configured` (no URL, no model, no key), `bad_language`, `no_session`
- [x] 2.2 Write the request entry with its checks and the shared command resolution
- [x] 2.3 Test (Red), same file: "Claude Code runs with no tools" (spawn plan and prompt text), "Failures leave no document text in the log" (captured tracing output and the length of the message)
- [x] 2.4 Write the prompt, the answer parser and the error codes. Parser cases: plain object, fenced object, missing key, no object
- [x] 2.5 Test (Red), same file: "A call without an answer ends" (paused clock and a semaphore owned by the test; the slot is free after; a wait for a slot ends as `busy`)
- [x] 2.6 Add the limits, the slot and `cancel_translation`. A unix test with a fake `claude` script proves that cancel ends the process

## 3. Language setting

- [x] 3.1 Test (Red), Rust config and ctl tests: "Empty and invalid languages"; and `src/components/settings/summaryTranslation.test.tsx`: "The saved language is used", "An invalid language never blocks turning summaries off"
- [x] 3.2 Add the config field, its patch, payload, settable key and validation, and the field in the summary section

## 4. Toggle and memory

- [x] 4.1 Test (Red), new `src/stores/markdownTranslation.test.tsx`, with the Tauri boundary mocked: "The button shows the translation and returns to the original", "A translation in memory costs nothing", "A document without prose sends nothing"
- [x] 4.2 Write the store, the hook and the controls, and wire the plan view
- [x] 4.3 Test (Red), same file: "A lost mark keeps the original", "An answer that is not the requested format is an error", "Summaries off sends nothing", "Each failure has its own notice"
- [x] 4.4 Add the error notices, the retry of missing passages and "Open Settings"
- [x] 4.5 Test (Red), same file: "A new plan version drops the translation", "A change during the run stops it"
- [x] 4.6 Add the changed state
- [x] 4.7 Test (Red), same file: "A long document goes in parts", "A document that is too long is refused", "Cancel stops the call" (cancel call, dropped answer and focus; 2.6 proves the process part)
- [x] 4.8 Add the request plan, the progress and the cancel

## 5. All views and the shortcut

- [x] 5.1 Test (Red), new `src/components/translationViews.test.tsx`: "Each view offers the translation", "Source and refused previews have no button"
- [x] 5.2 Wire the spec, vault note and Preview views, and register `leader j`
- [x] 5.3 Test (Red), same file: "Looking at another document changes nothing", "A failed read is not a change"
- [x] 5.4 Tie the read text to its document in the spec and vault note views
- [x] 5.5 Test (Red), `src-tauri/src/ctl/commands/ui_actions_tests.rs`: "An agent cannot start a translation" (free mode off and on, no prompt shown); and in `src-tauri/src/ctl/commands/integrations/review_round1_tests.rs`: "Rebinding toggle-translation asks". The other scenarios of the two modified requirements have tests that must stay green: "Collision names the other action", "Valid override saves", "Rebinding a guarded action asks", "Rebinding browser-agent-stop asks", "Rebinding a harmless action does not ask", "Locked action", "Reserved combo", "Unknown action", "Setting the default removes the override", "A non-canonical binding is stored canonically", "A non-canonical default still removes the override", "Reset of a harmless action does not ask", "Reset of a protected action asks", "Reset all asks", "The always set is pinned", "A read never asks"
- [x] 5.6 Add the action row, the coverage rows, the protected shortcut and the reworded texts
- [x] 5.7 Update `docs/shortcuts.md` and `docs/patterns.md` §1.3

## 6. Annotations

- [x] 6.1 Test (Red), new `src/components/plan/translationAnnotations.test.tsx`: "Translating leaves annotation mode", "A run that ends during an annotation waits" (plan and spec), "The plan can be answered from the translation"
- [x] 6.2 Test (Red), same file: "A waiting translation is dropped when the plan changes", "Annotating one document does not hold back another"
- [x] 6.3 Test (Red), new `src/components/spec/SpecPanel.translation.test.tsx`: "A translated spec cannot be annotated"
- [x] 6.4 Block annotation mode while the translation shows, in both panels, add the ready notice and close the hidden toolbar

## 7. Review fixes, round 1

- [x] 7.1 Test (Red), new `src-tauri/src/mcp/summary/translate_review_tests.rs`: "Consent withdrawn while a request waits", both cases with 0 calls. Extra case: another API address after the wait is the one that gets the call
- [x] 7.2 `src-tauri/src/mcp/summary/translate.rs`: one function for all checks, called before the wait and again after it. The app env reads the config, the project and the key each time
- [x] 7.3 Test (Red), new `src/lib/markdown/translationReview.test.tsx`: "A link without text does not block the document", "An answer with only marks is rejected", "Two rules are not frontmatter"
- [x] 7.4 `src/lib/markdown/translation.ts`: a leaf mark for an empty pair, a letter outside the marks, and no frontmatter when the line after the opening `---` is empty
- [x] 7.5 Test (Red), new `src/components/plan/translationDrawer.test.tsx`: "The annotation list leads back to the original"
- [x] 7.6 `src/components/plan/PlanPanel.tsx`: the annotation list returns to the original before it scrolls

## 8. Walk fixes

- [x] 8.1 `src/components/plan/PlanPanel.tsx`: the header wraps, so `Revise` shows at the smallest panel width, and the disabled annotate button says why. Classes and copy only, checked on a screenshot in 9.5

## 9. Verification

- [x] 9.1 `npx tsc --noEmit` and `npx vitest run`
- [x] 9.2 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [ ] 9.3 Manual, isolated profile, summaries on with Claude Code: translate a real plan of about 10 KB. Tables, code and links look like the original and the Spanish is neutral
- [x] 9.4 Manual: cancel a run. The `claude` process is gone from the process list
- [ ] 9.5 Manual: the button and the notice fit in a narrow right panel in all four views
