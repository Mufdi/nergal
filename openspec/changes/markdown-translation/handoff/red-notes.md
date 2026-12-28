# Red phase notes: markdown-translation

## Signatures chosen where plan.md gives none

Frontend

- `src/lib/markdown/translation.ts`: `collectPassages(content): string[]` returns the different passages in document order, with marks. `acceptAnswer(passage, answer): boolean`.
- `MarkdownView` prop `translation?: ReadonlyMap<string, string>`, from passage (as sent) to the raw answer with marks.
- `invoke("translation_language")` returns the language in use as a string.
- `invoke("translate_passages", { requestId, sessionId, language, passages })` resolves to `(string | null)[]` in passage order, or rejects with `{ code, message }`.
- `invoke("cancel_translation", { requestId })`.
- `invoke("summary_set_translation_language", { language })`; `summary_get_settings` returns `translation_language`.
- The language field is a textbox whose accessible name matches `/translation language/i`, with a button whose text matches `/save/i` as the closest one.
- The translate and annotate buttons are found by the lucide icon (`languages`, `highlighter`), the notice by `role="status"`, its buttons by their exact text.
- While translated, the hidden annotatable view must be hidden by `hidden`, a `hidden` or `invisible` class, or inline `display: none` / `visibility: hidden`; the tests read only visible blocks.
- "Open Settings" sets `settingsOpenAtom` and `settingsSectionRequestAtom = "mcp"`.

Backend

- `mcp::summary::translate`: trait `TranslateEnv` (`config`, `session_project`, `default_agent_command`, `api_key`, `slots`, `call`), `TranslateError { code, message }`, `translate_with(env, request_id, session_id, language, passages) -> Result<Vec<Option<String>>, TranslateError>`, `cancel_translation(request_id)`, `language_in_use(&Config) -> String`.
- `TranslateEnv::call` gets the default agent command before the `agent_command` override, as `summarize_text` applies the override itself. The `text` argument is the JSON object alone. The key base of its numbers is free.
- `mcp::summary::summary_set_translation_language_core(&ConfigHandle, Option<String>) -> Result<(), String>`; the error is the settings message of the spec.

## Added tests in locked-out files

- `src-tauri/src/ctl/commands/ui_actions_tests.rs`: `an_agent_cannot_start_a_translation`
- `src-tauri/src/ctl/commands/integrations/review_round1_tests.rs`: `rebinding_toggle_translation_asks`

## Spec point to resolve

"A change during the run stops it" says 3 requests, request 1 done, request 2 running, request 3 not started. With 2 requests at a time, request 3 starts when request 1 ends. The test uses 4 requests: 1 done, 2 and 3 cancelled, 4 never starts.
