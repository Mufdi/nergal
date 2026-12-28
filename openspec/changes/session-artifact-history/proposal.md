Linear: FRI-801

## Why

The Artifacts panel shows only the publishes of the current conversation. `/clear` or a resume of another conversation hides the earlier ones. Nergal also has no way to reach the other artifacts of the account.

## Scope

- Nergal remembers each Claude conversation id of a Nergal session.
- Nergal remembers what each conversation published: title, version, time, link, local page path.
- The panel separates "This conversation" from "Earlier in this session".
- The panel has a control that opens the account gallery in the external browser.
- The storage is additive. Nergal removes it with the session.

## Non-goals

- No list of the account inside Nergal.
- Nergal types nothing into the prompt, `/artifacts` included.
- The gallery does not open in the browser panel.
- No recovery of conversations that Nergal never saw, or whose transcript is gone.
- No copy of the published page. A deleted local file removes the preview.
- No removal of an entry that the user deleted on claude.ai.
- Codex sessions record nothing and list nothing.

## Decisions

The orchestrator settled these from the research. They are not user answers.

- The panel shows the earlier artifacts of the session from a Nergal index. Reason: a transcript can be overwritten by id or deleted by Claude Code.
- The account gallery is `https://claude.ai/code/artifacts` in the external browser. Reason: an agent with browser access would get the user's account in the browser panel.
- Transcript content is untrusted. Only an `https` link on `claude.ai` opens. A local path follows the existing preview rules.
- Nergal never reads the credentials of Claude Code.
- A Codex session keeps its current message. It also shows the gallery control, which belongs to the account.

## Capabilities

Modified: `claude-artifacts-panel` (new requirements only; no existing requirement changes).

Ceremony: standard.

## Risk

risk_tier: critical — a schema migration adds two tables. Links and local paths from untrusted transcripts persist, and Nergal later opens or reads them. A hook path starts a new background write to the shared database.
