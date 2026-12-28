Linear: FRI-797

## Why

The user reads plans, specs and notes that are written in English. Reading them in Spanish is faster. Today this needs a copy into another tool.

## Scope

- One button in the header of four views shows the document translated, and shows the original again.
- The views are the plan, the spec panel, the vault note and the Preview of a markdown file.
- `leader j` does the same as the button.
- The settings of AI summaries get one new field: the translation language.

Ceremony: standard. One feature across a pure text module, one backend entry point and four headers.

## Non-goals

- No change to the original file, and no saved or exported translation.
- No translation in Linear, ClickUp, transcripts, the Source view or the scratchpad.
- No annotation of the translation.
- No streaming view, no history, no automatic translation.
- No change to how AI summaries choose or call their model.

## Decisions

Settled by the user or by the orchestrator for the user:

- One toggle in the header: original or translation. A shortcut only if a free leader key fits.
- Translation uses the backend and the consent of AI summaries. When that is off or not usable, Nergal says so and points to Settings.
- The document is untrusted input. The model runs isolated and without tools.
- The result lives in memory only, keyed by document content and language.
- A changed document returns to the original with a hint. Only a user action spends again.
- The default language is neutral Spanish.
- Annotation mode is off while the translation shows. Existing annotations stay on the original.
- Approve and Revise keep working on the original plan.
- Code, link targets, frontmatter and task boxes stay identical by design, not by trust in the model.
- Errors never show a damaged document.
- The translation passes the same image and link rules as the original.

Defaults taken by the planner (reversible):

- Agent CLI mode works only when the command is Claude Code. It is the only agent CLI that Nergal can start with no tools. Conversation summaries already use this rule. With another agent, the user sets `claude` as the summary command or uses an API key.
- The language is a free text field, empty means Spanish.
- The shortcut is `leader j`. `leader shift+t` was rejected: without Shift it clears the completed tasks.
- An agent cannot run the action, because it spends the user's quota.
- The Preview offers the button. The Source view does not.
- Obsidian wikilinks, bare URLs, image descriptions and raw HTML stay in the original language.
- The global comment of a plan review stays available, because it has no position in the text.
- A translation keeps running when the user looks at another tab. The user can cancel it on return.
- A failed or cancelled run keeps the passages it already has. The next press sends only the missing ones.
- A document over 96,000 characters of prose is refused before anything is sent.
- The notice says "AI translation", so nobody takes it for the text that the agent uses.

## Capabilities

- New: `markdown-translation`.
- Modified: `agent-control`. The translate shortcut joins the protected shortcuts, so an agent that rebinds it asks the user.
- Checked and unchanged: `session-summary`, `markdown-file-preview`, `plan-annotations`, `spec-annotations`. Translation reads the summary settings and adds one field of its own.

## Risk

risk_tier: critical — the change sends private documents to a model provider, so a wrong consent check leaks text. It also gives untrusted text to a spawned model process and shows its answer beside the Approve button.
