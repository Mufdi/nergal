# Review: file-tab-autosave

Verdict: PASS after two fix rounds. The findings with their ids and verdicts are in `review-findings.jsonl`.

## Adversarial (opus, slim input): FAIL, then fixed

- [Important, fixed] The cleanup of a merged session deleted the session without saving or copying its unsaved text. The window now saves before the cleanup, and the removal copies and prunes.
- [Important, fixed] A save that never returned left a tab that could not be closed. The close now waits at most 2 seconds and then asks.
- [Nit, fixed] A failed `Load disk version` read as a failed save; it has its own notice.
- [Nit, fixed] One stale comment and the outdated notes of the main specs.
- [Nit, accepted] The recovery toast also counts files of a toast that the user dismissed, because the toast library does not report a dismiss.

## Security (opus): FAIL, then fixed. Gate 4: PASS

- [Important, fixed] An agent could replace an open file with a link to a git hook or an agent configuration file, and `Keep mine` wrote there. The tab now remembers the file its path led to, and a change towards a protected file is refused.
- [Important, fixed] The temporary file of a save could be staged by `git add -A`. On Linux the text is written to a file without a name, which gets one only at the moment of the rename.
- [Nit, fixed] The fallback for a new file ran after any link error; it runs only where links are unsupported.
- [Nit, accepted] A deleted file comes back with the default permissions; a replaced file loses its access control list; copies listed by a damaged index are never announced.

## Verify (sonnet, 3 rounds)

- Round 2: the seven fixes hold. One regression, fixed: links that existed before the tab opened (`GEMINI.md` to `AGENTS.md`) were refused.
- Round 3: PASS. One nit, fixed: a link that became an ordinary file was refused.

## Orchestrator

- [Fixed] A copy that failed at exit and succeeded on the retry was marked as announced, so nobody would have heard of it.

## Frontend (sonnet, on the rendered app): FAIL, then fixed

- [Important, fixed] `Keep mine` and `Load disk version` left the keyboard nowhere; the editor takes the focus.
- [Important, fixed] The discard dialog did not name the file, and a stray Enter confirmed it. It names the file and needs a click or Ctrl+Enter.
- [Important, fixed in part] The recovery toasts showed the file and the button only on hover. The file is now in the title; the button still needs a hover, because the toast library never keeps a toast open.
- [Nit, fixed] The dot shows the close icon with the keyboard focus; long paths wrap; `Copy text` confirms with `Copied`.
- [Nit, accepted] `Show copy` keeps its label for several files, as the spec says.
