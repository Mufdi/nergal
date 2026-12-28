Linear: FRI-794

## Why

`O` opens a session on the branch of a pull request only inside the PR viewer. The PR list has no key, no hint and no sign of which pull requests lack a session. The user pressed `O` in the list and nothing happened.

## Scope

- `O` in the PR list opens a session for the pull request under the cursor.
- Each row without a session shows the label `No session`.
- The row says `Opening…` while its session is being opened.
- The footer shows the `O` hint only when `O` can act on the row under the cursor.

## Non-goals

- The PR viewer keeps its behaviour and its button.
- The way a branch session is created does not change, and neither does its confirmation of files that can run commands.
- The full view of pull requests gets no list key.

## Decisions

- The list and the viewer share one ownership rule and one open action. Two copies would drift, and the confirmation is a safety step.
- The label waits only for a session with no known branch. A session with a known branch counts with it while its new read runs. Waiting for every read was discarded: the labels would blink each time the list opens.
- The list becomes a component of its own with one instance per workspace. It mounts each time it appears: after the viewer closes, and after a switch to another workspace. Every session of the workspace is read once per mount, and once when it joins the workspace while the list shows. That finds a cached branch whose folder was deleted, and it keeps the number of reads finite.
- A read that fails keeps the branch that was known before, in the list and in the viewer. A failure that passes must not offer a second session on an owned branch.
- After a successful open, the panel shows the pull request in its session, and the keyboard goes where it goes after an open from the viewer. The list does not return on its own.
- No list key acts while a dialog is open, arrows included. Today the arrows move the hidden cursor behind the confirmation.
- The label shows on every row without a session, also on merged and closed pull requests, because `O` acts on them too.

## Capabilities

Modified: `pr-branch-session` (one added requirement).

Ceremony: quick-fix.

## Risk

risk_tier: critical — `O` in the list is a new way to start a session on a branch written by someone else, and the change moves the code that asks before launch files run. The backend check does not change. The moved flow keeps four properties: file names are escaped, `Enter` does not confirm, the confirm button waits 700 ms, and a branch that moves while the dialog is open is asked about again.
