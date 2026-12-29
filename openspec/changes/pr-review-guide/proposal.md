Linear: FRI-803

## Why

The PR viewer shows one file at a time, in the order of the diff. A reader of a large pull request must work out alone which changes belong together. Linear solves this with guides: ordered sections, each with an explanation and its diffs.

## Scope

- The PR viewer gets two views of one pull request: Diff and Guide.
- The Guide is an ordered list of sections. Each one has a title, a short explanation and its chunks.
- The guide writes itself with the model of the AI summaries when the Guide view opens. A setting turns that off, and a button stays.
- While no guide shows, the view shows the changes of the pull request, so the reader never waits.
- The Guide view starts with the description of the pull request.
- A button translates the description, the titles and the explanations.
- The view has buttons for the previous and next section, a mark for reviewed sections and `Copy diff` per section.
- Generated and lock files have their own last section.
- A last section, "Other changes", holds every chunk that no section covers.
- The Guide is read-only. `G`, or a control on a chunk, opens the same chunk in the Diff view, where the user annotates it.
- When the pull request has a new head commit, the guide says so and offers to write it again.
- The PR diff reader stops hiding changed lines that look like file headers, in both views.

Ceremony: standard. One backend command, one pure module and one view.

## Non-goals

- No annotations, drafts or "Apply with Agent" in the Guide view.
- No other change to the Diff view. A refresh of the diff can still move annotations to other code, as today. That bug gets its own issue.
- No jump to a chunk of a file whose name git quotes, such as an accented name. The Diff view lists it under another file today, so only the view changes. The fix there is separate work.
- No guide sorted again over a newer diff.
- No comments per section, no sharing, no posting to GitHub.
- No streaming.
- No guide that starts when the pull request opens. Only the Guide view starts one.
- No automatic update of a guide for an earlier version. The user presses `Update guide`.
- No reviewed marks on disk. They live with the guide, in memory. The marks per file are FRI-802.
- No description in the Diff view.
- No guide for the file diff, commits or conflicts.
- No new diff renderer. No fix for the freeze on very large diffs (FRI-826).
- No guide that an agent can start.

## Decisions

Revision 2, settled by the user on 2026-12-29 after a test of the first version. It wins over the lists below.

- The guide writes itself when the user opens the Guide view, which means the user's own switch to it. The setting is on by default.
- Opening the Guide view is the consent to send the title, the description and the diff. AI summaries must be on, and the project must not be disabled.
- The panel never makes the user wait. It shows the diff meanwhile, and the guide when it is done.
- The description sits on top. The user can translate it together with the explanations.
- The guide has previous and next section, reviewed marks, and generated and lock files apart.
- Its actions match those of the new diff panel, and share their code.

Settled by the orchestrator for the user:

- The guide uses the current diff panel and PR viewer. A spike rejected another renderer.
- It uses the backend and settings of the AI summaries. When they are off or not usable, Nergal says so and points to Settings.
- The diff, the title and the description are untrusted. The model runs isolated and without tools.
- The model returns only titles, explanations and chunk numbers. Nergal drops unknown numbers and keeps a repeated chunk in its first section.
- The Guide shows a frozen copy of the diff that Nergal read for it. It never writes to the diff of the Diff view, because one owner per diff needs no rule for waiting versions.
- An earlier guide stays readable until a new one is accepted, which then replaces it at once.
- Annotations belong to the Diff view only.
- This change extracts the shared isolated prompt out of the translation code of FRI-797, as its first step. The locked tests of FRI-797 stay as they are.
- Large diffs are cut per file, and the guide names what the model did not read.
- App copy is in English.

Defaults taken by the planner (reversible):

- Guides stay in memory only, 8 at most. A guide is cheap to write again and a table would need a migration and cleanup.
- One section is open at a time, at most 100 chunks per page. The others show their title, explanation and counts.
- Agent CLI mode works only with Claude Code, the only agent CLI that Nergal can start without tools. FRI-797 uses the same rule.
- The model reads at most 12,000 bytes per file and 80,000 bytes in total. Small files go first, so most files are read in full.
- A guide has at most 12 sections, titles of 80 characters and explanations of 600.
- The explanations are in English, like the app copy. The translate button reuses FRI-797.
- An agent that turns the automatic guide on needs the user's yes, as with the other settings that send data.

## Capabilities

- New: `pr-review-guide`.
- Modified: `git-panel-v2`, requirement "The PR viewer lists its keys".
- Modified: `markdown-file-preview`, requirement "Preview limits and failures", found by the security review.
- Added to `session-summary`: "Text for a model never attaches a local file", found by the security review (FRI-832).
- Checked and unchanged: `pr-branch-session`, `ship-flow`, `zen-mode`, `keyboard-shortcuts`.

## Risk

risk_tier: critical — the change sends private code to a model provider, now without a press of a button. A wrong consent check leaks it. It gives untrusted text to a spawned model process. Its answer guides a review beside the Merge button.
