Linear: FRI-598

## Why

Since 2026-11-20 Linear holds only live work. A daily sweep exports backlog, triage and closed issues to vault notes `Projects/<project>/Linear/FRI-n.md` and deletes them from Linear. The Nergal Linear panel reads only the Linear mirror, so the backlog and the closed history are invisible from the app.

## What Changes

- A vault switch in the Linear panel, toggled with the bare key `V` in the panel zone and remembered across restarts. When on, the panel also lists the issue notes of the vault, grouped by their status and marked as vault issues.
- `Enter` on a vault row opens a vault detail with the note's title, properties and body, rendered read-only.
- The body of a vault note in backlog or triage that was not promoted can be edited from the detail: the verb `M` turns the body into a markdown editor, `Ctrl+S` saves, `Esc` cancels. The frontmatter is never changed. Every other vault note is read-only.
- The panel offers no state change and no promote for vault notes; promote stays in the `linear-vault` CLI.
- Three backend commands: list the vault issue notes of the active workspace's vault, read one note fresh, and replace the body of one editable note.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `linear-task-panel`: the panel gains a second, opt-in source (vault notes), a vault detail and body editing for backlog and triage notes. "Read-only Linear right panel" changes because the list no longer comes only from the mirror.

## Impact

- Rust: a new module for vault issue notes (discovery, frontmatter parsing, guarded body write) and two Tauri commands registered in `lib.rs`; a config field `linear_show_vault`.
- Frontend: `src/stores/linear.ts` (vault issues atom, switch atom), `src/components/linear/LinearPanel.tsx` (merge, row marker, `V` key), a new vault detail component with a CodeMirror markdown editor.
- Writes go only to `<vault_root>/Projects/*/Linear/FRI-*.md` files, atomically.
- No schema migration, no new dependency.
