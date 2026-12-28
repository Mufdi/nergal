# Plan: markdown-translation

## Decisions

```mermaid
stateDiagram-v2
  [*] --> Original
  Original --> Shown: press, all passages in memory
  Original --> Running: press, passages missing
  Running --> Shown: every passage accepted
  Running --> Ready: accepted, document being annotated
  Ready --> Shown: press, no request
  Ready --> Changed: content changed
  Running --> Original: cancel
  Running --> Failed: refused, error or bad passages
  Running --> Changed: content changed, job cancelled
  Shown --> Original: press
  Shown --> Changed: content changed
  Failed --> Running: press, only missing passages
  Changed --> Running: press
```

- **Replace text nodes in the parsed tree of the original, never rebuild markdown.** A remark plugin runs last in the renderer and swaps the inline children of a passage. Code, URLs, boxes and frontmatter are nodes of the original, so no answer can alter them. An answer becomes a `text` node and is not parsed. Alternative: rebuild a markdown string and compare structures. It needs escaping rules, and an answer could add a remote image.
- **A passage is a paragraph, heading or table cell, with marks for inline nodes.** Pair marks `⟦n⟧…⟦/n⟧`: `link`, `linkReference`, `emphasis`, `strong` and `delete`. Every other inline node is a leaf mark `⟦n⟧`, known or not. Leaf marks also cover wikilink text, any literal `⟦` or `⟧`, links to `obsidian:`, and links whose text equals their URL, with or without a leading `http://` or `mailto:`. Marks are numbered in document order. Alternative: send each text node alone. It breaks sentences around code and forbids a new word order.
- **The frontend splits and checks; the backend gates and calls.** The parser that renders is the one that must split. The backend holds the consent check, because the webview is not a trust boundary. Each request repeats the check.
- **A finished run does not replace a view in annotation mode.** It stays ready in memory. Alternative: switch at once, which drops a typed comment or leaves an invisible toolbar that takes keys.
- **One invoke per request (chunk).** Accepted passages survive a failure or a cancel. Alternative: one invoke for the document. It loses paid work.
- **Only a tool-free backend.** One predicate, `is_tool_free(command)`: the file name is `claude`. It reads the resolved command, after the `agent_command` override. Codex is refused: its read-only sandbox still reads files, and its answer goes through a temporary file. Alternative: accept Codex as session summaries do. It breaks "without tools" and "memory only".
- **Share the semaphore of summaries.** It is the one cap on model calls. Alternative: a second semaphore, which doubles the cap. The wait for a slot has its own limit.
- **Memory key is `language` plus the full content**, not a digest. It gives the behaviour of a content hash with no collision, and 20 entries are small.
- **State lives in atoms keyed by document id** (view kind, session id, path; the path of a spec includes its change name, as `specScopeKey` does), so it survives a tab switch. Alternative: component state, which drops a paid run on unmount.
- **A notice strip under the header, not toasts.** Toasts go to the notification history (`src/stores/toast.ts:20`), and an error can repeat document text.
- **`leader j`.** `leader y` is used as a free key by three existing tests (`src/lib/keymap.test.ts:214`).
- **The action is excluded for agents, with rule `Never`, and its id is named as a protected shortcut** next to `browser-agent-stop`. So the call is refused with no dialog, and a rebind asks. Rule `Always` opens a dialog before the refusal. Alternative: ask the user each time. A dialog for a view toggle has no use yet.

## Verified codebase facts (do not re-assume)

Rendering:

- `MarkdownView` runs `[remarkGfm, obsidianPlugin]` and holds the image and link gates in its components: `src/components/plan/MarkdownView.tsx:114-205`. `AnnotatableMarkdownView` runs the same two plugins and has no image gate: `src/components/plan/AnnotatableMarkdownView.tsx:48-53`.
- Checked with a script on the installed packages: a text node replaced by a later plugin renders `![e](…)`, `<b>`, `[[W]]` and a URL as escaped text. A task box is `listItem.checked`. A bare URL and an email are `link` nodes. Frontmatter parses as a thematic break plus a heading.
- A `www.` link gets the URL `http://` plus its text, and an email `mailto:` plus its text (same script).
- Measured with the Claude CLI and the flags of summaries: 5,756 characters took 23 s and 11,659 took 45 s. Every mark came back.
- The wikilink plugin rewrites text nodes when a vault is set, else `[[x]]` stays as text: `src/lib/markdown/remarkObsidianLinks.ts:62-91`. Its pattern is exported: `src/lib/markdown/remarkObsidianLinks.ts:5-6`.
- Preview fences the frontmatter before it renders and refuses by size and cost: `src/lib/markdownPreview.ts:48-62`, `src/components/editor/MarkdownPreview.tsx:70-75`. The other views do not fence it.
- `unified` and `remark-parse` are installed only through react-markdown, and pnpm does not expose them: `pnpm-lock.yaml:1673`, `pnpm-lock.yaml:1803`.

Views:

- Plan: header `src/components/plan/PlanPanel.tsx:301-410`, content `src/components/plan/PlanPanel.tsx:442-448`. An early return precedes other hooks: `src/components/plan/PlanPanel.tsx:83`. Annotation mode leaves by itself when `canToggleAnnotationMode` is false: `src/components/plan/PlanPanel.tsx:71-74`; the event handler obeys the same value: `src/components/plan/PlanPanel.tsx:107-114`; the button does not: `src/components/plan/PlanPanel.tsx:304-321`.
- Approve and Revise read the plan state and the stored annotations, never the rendered text: `src/components/plan/PlanPanel.tsx:143-176`.
- The "Plan updated" toast compares the previous content inside the mounted annotatable view: `src/components/plan/AnnotatableMarkdownView.tsx:617-627`.
- The annotation toolbar is local state of the annotatable view (`src/components/plan/AnnotatableMarkdownView.tsx:154`). Leaving annotation mode does not close it: `src/components/plan/AnnotatableMarkdownView.tsx:458-462`. While open it can take keys from the whole window: `src/components/plan/PlanAnnotationToolbar.tsx:67-113`.
- Spec: header `src/components/spec/SpecPanel.tsx:467-579`; the toolbar on the right exists only for an active change: `src/components/spec/SpecPanel.tsx:482`. Two entry points turn annotation on: `src/components/spec/SpecPanel.tsx:247-257`, `src/components/spec/SpecPanel.tsx:327-337`. Content: `src/components/spec/SpecPanel.tsx:691-699`. `content` belongs to the previous artifact for the first commit after a switch, before `loading` is true, and after a failed read: `src/components/spec/SpecPanel.tsx:386-413`.
- Vault note: `src/components/obsidian/ObsidianNoteView.tsx:112-163`. Its session is the active one: `src/components/obsidian/ObsidianNoteView.tsx:40`. A wikilink swaps the path in the mounted tab, with the same stale commit: `src/components/obsidian/ObsidianNoteView.tsx:76-86`.
- File: the strip and the preview are in `src/components/editor/CodeEditor.tsx:260-265` and `src/components/editor/CodeEditor.tsx:280`. `sessionId` is the session of the file, `owner` the active one: `src/components/editor/FileTabEditor.tsx:5-20`.
- Settings open on a section through `settingsSectionRequestAtom`: `src/App.tsx:224-225`. The summary fields are in the section `mcp`: `src/components/settings/McpSection.tsx:244`, `src/components/settings/SettingsPanel.tsx:2190`.

Backend:

- `run_backend` applies the `agent_command` override over the default agent: `src-tauri/src/mcp/summary/mod.rs:109-159`. `summarize_text` is its public entry: `src-tauri/src/mcp/summary/mod.rs:98-107`.
- The project opt-out is `effective_summary_backend(project_path)`: `src-tauri/src/config.rs:798-807`. The project of a session is the `repo_path` of its workspace: `src-tauri/src/mcp/summary/thread.rs:233-239`.
- For `claude` the process gets `--tools ""`, `--strict-mcp-config` and `--no-session-persistence`, and an empty temporary folder: `src-tauri/src/mcp/summary/agent_cli.rs:61-117`. Tests pin it: `src-tauri/src/mcp/summary/isolation_tests.rs:40-48`. The flags depend on the file name `claude`: `src-tauri/src/mcp/summary/agent_cli.rs:76-81`.
- `tool_free_backend` reads the default agent only and misses the override: `src-tauri/src/mcp/summary/thread.rs:84-99`, `src-tauri/src/mcp/summary/thread.rs:254-263`. It is not reused here.
- The prompt is one argv item: `src-tauri/src/mcp/summary/agent_cli.rs:115`. Linux limits one item to 131,072 bytes.
- Dropping the future kills the child and removes the folder: `src-tauri/src/mcp/summary/agent_cli.rs:134-144`. The CLI has its own 120 s limit: `src-tauri/src/mcp/summary/agent_cli.rs:22`. The HTTP call has none: `src-tauri/src/mcp/summary/api_key.rs:45-54`.
- Error texts carry stderr or the HTTP body: `src-tauri/src/mcp/summary/agent_cli.rs:166-172`, `src-tauri/src/mcp/summary/api_key.rs:57-61`. `run_backend` logs neither.
- The semaphore has 2 permits: `src-tauri/src/mcp/summary/runner.rs:28`, `src-tauri/src/mcp/summary/runner.rs:51-54`. Thread summary tests take permits in parallel: `src-tauri/src/mcp/summary/thread.rs:159`.
- `summary` is backend-owned, so a general save keeps it: `src-tauri/src/commands/config_misc.rs:21-30`. Every save of the summary section, switches included, sends all its fields: `src/components/settings/SummarySection.tsx:45-68`. The agent command builds `SummaryPatch` with every field named: `src-tauri/src/ctl/commands/integrations/summary.rs:72-79`.
- Every Tauri command and shortcut id needs one coverage row (`src-tauri/src/ctl/coverage.rs:12`, `src-tauri/src/ctl/coverage.rs:865`), and every id one action row (`src-tauri/src/ctl/commands/ui_actions.rs:49`). Config leaves are listed in `src-tauri/src/ctl/commands/settable.rs:97`.
- A rebind by an agent asks the user when `keymap_action_is_protected` holds. It names `browser-agent-stop`, whose rule is `Never`: `src-tauri/src/ctl/commands/integrations/rows.rs:135-145`. A rule other than `Never` opens the dialog before `run` can refuse an excluded id: `src-tauri/src/ctl/commands/ui_actions.rs:664-673`, `src-tauri/src/ctl/commands/ui_actions.rs:717-727`.
- `annotationModeAtom` is one flag for the app, and the plan view leaves it on when it unmounts: `src/stores/annotations.ts:28`, `src/components/plan/PlanPanel.tsx:65-74`.
- Missing API settings are plain error strings today: `src-tauri/src/mcp/summary/mod.rs:140-154`.
- An excluded action without a replacement is described as "moves keyboard focus" in two places: `src-tauri/src/ctl/commands/ui_actions.rs:687`, `src-tauri/src/ctl/commands/ui_actions.rs:720`.

## Execution order

1. `package.json`, lock file: add `unified` ^11, `remark-parse` ^11 and the dev types `@types/mdast` ^4, at the versions already in the lock. Risk: a second copy. Mitigation: the lock diff adds no package.
2. `src/lib/markdown/translation.ts` (new, pure): parse with the renderer's plugins, collect passages, accept or reject an answer, plan requests, and the remark plugin that applies a map of passage to answer. Equal passages are sent once. Soft line breaks become spaces. A passage with no letter outside its marks is skipped. Nodes that start before the end of the frontmatter are skipped; share the pattern of `fenceFrontmatter`. The plugin changes a passage only when the map has it.
3. `src-tauri/src/mcp/summary/translate.rs` (new) with an env trait like `ThreadSummaryEnv` (`src-tauri/src/mcp/summary/thread.rs:33-46`): `translate_passages(request_id, session_id, language, passages)`, `cancel_translation(request_id)` and `translation_language()`, all async, with database and config reads in `spawn_blocking`.
   - Load the config, run all checks, wait for the slot, then load the config again and repeat all checks. That second copy goes to the call. Order: size, language, session, backend, project, tool-free, API settings, slot, call. Check the API URL and model here, before `run_backend` can turn them into text. A missing key is also `not_configured`: load it through the env before the slot. Extract the command resolution of `run_backend` into one function and use it for both.
   - The passages go as a JSON object from number to text, and the answer must be the same object. Accept one surrounding code fence. A missing key returns null for that passage; no object at all is `bad_answer`. Refuse input over 100,000 bytes as JSON.
   - Register the request id before the first await and remove it with a drop guard. The outer select checks cancel first, then the 120 s timer, then the call, so the inner CLI limit never decides the message.
   - The env trait also gives the semaphore. Production returns `gen_semaphore()`; each test owns one, so paused clocks do not race other tests.
   - Errors are `{code, message}`: `bad_language`, `no_session`, `off`, `project_off`, `needs_tool_free`, `not_configured`, `bad_answer`, `busy`, `timeout`, `cancelled`, `failed`. Only `failed` carries provider text, cut to 200 characters. Log the code only.
   - Risk: text leaves without consent. Mitigation: the env trait lets tests count calls for each refusal.
4. `config.rs`, `mod.rs`, ctl: `summary.translation_language` (optional text), its `SummaryPatch` field, a command of its own `summary_set_translation_language`, the settings payload, a plain nullable settable key, coverage rows, the action row and the protected shortcut. Name it in the two `when` texts as well: `src-tauri/src/ctl/commands/integrations/rows.rs:777`, `src-tauri/src/ctl/commands/integrations/rows.rs:787`. `summary_set_settings` does not touch the language, so the switches never depend on it. Validate the language on save and again at use, because agents can set the key. Reword the two generic texts of excluded actions to "for the user only". Risk: locked tests pin counts and payloads. Mitigation: run the ctl tests first and take any lock change to the orchestrator.
5. `src/stores/markdownTranslation.ts` (new): atoms for memory (20 entries, oldest use out), wanted view, job and error, plus the toggle action. Set the job before the first await, so a double press cannot start two. Run at most 2 requests; a refusal or failure starts no new one and lets the other finish. Drop answers of a cancelled job. When a job ends, store the wanted view as `new`, with its content and language.
6. `src/components/plan/TranslationControls.tsx` (new) and a hook `useTranslation({docId, loaded, sessionId})`. `loaded` is `{docId, text}` of the last successful read, or null in Source or when Preview refuses. The hook compares, cancels or marks as changed only when `loaded.docId` equals `docId`; any other state means "no content" and hides the controls.
   - The hook also takes `annotating`: the plan's or spec's own mode for this document, false elsewhere. The mounted hook turns a `new` view into `ready` when `annotating` holds or an element `[data-annotation-toolbar]` exists, else into `shown`. `ready` stays until a press or a content change. It keeps its own language, so a press shows it from memory. It listens to `nergal:toggle-translation`, cancels a job whose content is no longer the shown one, and returns the map to render. The button has the lucide `Languages` icon, a project tooltip "Translate with your AI summaries model" plus the shortcut, and `aria-pressed`. The notice uses `role="status"`, `PulseDots` while running, and buttons "Cancel", "Open Settings" and "Dismiss".
   - Focus: the button stays mounted in every state of one loaded document. When the controls hide while they hold the focus, the focus goes to an element that stays mounted while the next document loads: the content wrapper of the spec panel (`src/components/spec/SpecPanel.tsx:666`), the scroll area of the others, with `tabIndex={-1}`, through `focusIfPanelZone` (`src/lib/panelFocus.ts:9-11`). When a notice button that has the focus goes away, the focus moves to the translate button. The same happens when a press closes an annotation toolbar that holds the focus. In other cases the shortcut moves no focus.
7. `MarkdownView` gets an optional `translation` map and appends the plugin. Wire the four views.
   - Plan: call the hook before the early return. Keep the annotatable view mounted and hidden while `MarkdownView` shows the translation, so marks and the "Plan updated" toast keep working. A new prop tells it that it is hidden, and it then closes its toolbar and drops the pending mark. Add "not translated" to `canToggleAnnotationMode` and disable the button by it.
   - Spec: the button sits outside the active-change toolbar. Showing a translation turns annotation mode off without clearing the scope, as `src/components/spec/SpecPanel.tsx:236-239` does. Both entry points refuse and the button is disabled while translated. Keep the read text together with its artifact path, set only by a successful read.
   - Vault note: keep the read text together with its path in the same way.
   - File: pass the fenced text to the hook and the file's `sessionId`. Keep the memo of `MarkdownPreview`.
8. `src/stores/shortcuts.ts`: `toggle-translation`, `leader j`, group `surfaces`, dispatches the event. Update `docs/shortcuts.md` and `docs/patterns.md` §1.3.
9. `SummarySection.tsx`: the language field with its own Save and its own command, shown for every backend state, and one sentence about translation in the description.

Edge verdicts, no extra code:

- A cancel that reaches the backend before its request does nothing. That one request ends by itself and its answer is dropped.
- Two views of one document in one session share state. The same file in two sessions does not, but memory is shared.
- The process list of the machine shows the prompt while the CLI runs, as with summaries today.
- An answer that follows an instruction inside the document can still be a wrong text. It stays text, has no tools and is labelled as AI.
- Windows limits a command line to 32 KB, so long requests can fail there. That platform is frozen.
