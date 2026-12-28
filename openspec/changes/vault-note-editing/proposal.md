Linear: FRI-791

## Why

A vault note opens in the right panel, but the user must go to Obsidian to change one line (FRI-791). The scratchpad already has autosave, conflict notices and live preview. The vault notes need the same, with the same care for the text of the user.

## Scope

- An `Edit` button and `leader Shift+M` switch a vault note between the reading view and an editor.
- The editor saves by itself and never overwrites a change made by Obsidian, a sync tool or an agent.
- The editor has the live preview of the scratchpad, with one mode for all editors.
- A note that is open and has no unsaved text follows its file, in both views.
- Unsaved text survives a tab switch, a closed tab and a quit.
- The offer to re-inject a pinned note waits while its editor is open.
- The parts of the scratchpad editor that both need become shared. The scratchpad behaves as before.

## Non-goals

- Create, rename, move or delete notes.
- A formatting toolbar, a split view or a merge view.
- Editing issue notes here. They keep their editor and rules in the Linear panel.
- A write command for agents.
- Openspec artifacts (FRI-792). The next change builds on this one.

## Decisions

Decisions of the user:

- Nothing of the user is deleted or overwritten. A changed file plus unsaved text asks: `Keep mine` or `Load disk version`.
- Without unsaved text, the new text shows. A deleted file never comes back silently.
- The controller, the notices, the preview and the exit flush are reused. There is no third copy.
- The note opens in the reading view, as today.
- Only `.md` files inside the configured vault. The frontmatter keeps its bytes unless the user edits it.

Defaults taken in planning, all reversible:

- There are two views, reading and editing. `leader Shift+M` switches between them, as it switches Source and Preview in a file tab.
- Live preview or source is not a third view. It is the one mode of all editors, with its button in the header while the editor shows.
- `Edit` has no other key.
- An outside change shows within 2 seconds. There is no new file watcher.
- The tab never blocks its close. Text that cannot be saved waits in memory with a notice, and reopening the note shows the choice.
- A note that mixes line endings is read-only here. The editor cannot keep such bytes.
- The re-inject offer shows once, when the editor of the pinned note closes.
- A translation and the editor never show together, and the editor wins.

## Capabilities

- New: `vault-note-editing`.
- Modified: `obsidian-context-injection` (the reading panel is no longer read-only, and the re-inject offer waits for the editor).

Ceremony: standard.

## Risk

risk_tier: critical — the change adds a new write path into the vault of the user, so a mistake is data loss.
