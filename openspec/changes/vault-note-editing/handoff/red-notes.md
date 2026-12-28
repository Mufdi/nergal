# Red notes: vault-note-editing

## Files

- Harness: `src/test/vaultNoteDisk.ts` (vault behind the backend commands, no UI) and `src/test/vaultNoteWorld.tsx` (real `RightPanel`, tab store, shortcut dispatcher and `ObsidianNoteView`). FRI-792 can reuse the disk and replace the view part.
- TS tests: `src/components/obsidian/vaultNote{Views,Saving,Disk,Exit,LivePreview,Panel}.test.tsx`.
- Rust tests: `src-tauri/src/commands/obsidian_note_tests.rs`, declared at the end of `commands/obsidian.rs` (the only edit of an existing file: the module declaration).

## Assumed seams

### Backend (Rust signatures)

Both live in `commands/obsidian.rs`, as pure cores of the commands, next to `read_note_guarded` (which stays).

```rust
fn save_note_guarded(vault_root: &Path, path: &str, content: &str, expected: Option<&str>) -> Result<SaveOutcome, String>
fn read_note_if_present(vault_root: &Path, path: &str) -> Result<Option<String>, String>
```

`SaveOutcome` is the existing `crate::commands::files::SaveOutcome`. A relative `path` is allowed to be refused or resolved against the root; only `..` is tested.

### Commands

- `read_vault_note {workspaceId, path}` answers the text or `null`, and rejects for an unreadable vault, a path outside it or bytes that are not UTF-8.
- `save_vault_note {workspaceId, path, content, expected}` answers `{status: "written" | "changed" (with disk) | "missing"}`. `expected` is the disk text the app holds.
- Unchanged: `resolve_vault_note`, `reinject_pinned_note {sessionId, path}`, `pin_vault_note`, `obsidian_build_uri`, `obsidian_open_uri`, `write_recovery_copy`, `search`.

### Events and store

- `vault:pinned-note-changed {session_id, path}`, emitted by the fake 200 ms after a write of a pinned note. The tests call `setupObsidianListeners(appStore)`.
- Offers keep the toast id `pinned-note:<session>:<path>` and the message `Pinned note updated`.
- No new event is assumed for the view switch: tests only press the key and the button.

### Buttons (accessible names)

- `Edit`, with `aria-pressed`; disabled through `disabled` or `aria-disabled`. The reason of a read-only note must be readable from `title`, `aria-description`, `aria-describedby` or a tooltip that opens on hover of the button or its parent.
- `Live preview` (the existing toggle), `Keep mine`, `Load disk version`, `Discard note`.
- Finder input: textbox `Find a vault note` (existing).

### Texts

- `This note no longer exists.`
- `This note changed on disk. Autosave is paused.` / `This note was deleted. Autosave is paused.`
- `Not saved: <error>` / `Could not open the note: <error>`
- `Issue notes are edited in the Linear panel.` / `This note mixes line endings. Edit it in Obsidian.`
- Message for a text without a view: toast `<name> changed on disk` with `duration: null`, gone once the note opens.
- Recovery copy: `path` is the absolute path of the note.

### DOM assumptions

- The reading view keeps `data-markdown-view`; the editor is a `.cm-editor` inside the panel.
- A hidden view is unmounted or under `invisible`, `hidden`, `display: none` or `visibility: hidden` (class or inline style).
- After the key or button, focus is on the reading area or its scroller, not on the panel zone and not on an element that contains the header.

## Why each test fails today

"No Edit" means the test stops at the first use of the `Edit` button, which does not exist. Those tests have run only up to that point: what follows it is unverified against any implementation.

| Test | Fails today because |
|---|---|
| A note opens in the reading view | No Edit |
| The key switches to the editor and back | the key does nothing for a note: no editor |
| Undo and cursor survive the reading view | No Edit |
| Undo never crosses two notes | No Edit |
| The editor stays open across a tab switch | No Edit |
| The scratchpad keeps the key while it has the focus | the scratchpad half passes; the control (key in the panel opens the editor) fails |
| An agent does not open the editor | the agent half passes; the control (user key opens the editor) fails |
| Wikilink navigates within the panel | the navigation half passes; No Edit for "reading view after being edited" |
| An edit is saved after a pause | No Edit |
| An edit of the body keeps the frontmatter bytes | No Edit |
| Showing a note never writes it | No Edit |
| Ctrl+S saves a note at once | No Edit |
| An issue note is read-only | No Edit |
| A note with mixed line endings is read-only | No Edit |
| A note that cannot be read is not editable | the error is only a toast, not `Could not open the note:` in the panel |
| An outside change shows without unsaved text | the note is read once: `old` stays |
| An outside change with unsaved text asks | No Edit |
| The file changes right before a save | No Edit |
| The user picks a version of a note | No Edit |
| A deleted note without unsaved text | No Edit |
| A deleted note with unsaved text | No Edit |
| A deleted note returns with its old text | No Edit |
| An unreachable vault is not a deletion | No Edit |
| A read-only file gets one write, not one each 2 s | No Edit |
| Leaving a note saves it | No Edit |
| Closing a note with a conflict keeps its text | No Edit |
| Quitting right after an edit of a note | No Edit |
| Quitting with a conflict in a note | No Edit |
| The note editor follows the live preview mode | No Edit |
| Frontmatter shows as source | No Edit; the style check was also seen to detect the bold frontmatter heading in the scratchpad editor |
| Links open from the editor | No Edit |
| The re-inject offer waits for the editor | No Edit |
| A held offer of a stopped session and of an unpinned note does not show | No Edit |
| Rust: all of `obsidian_note_tests.rs` | does not compile: the two functions do not exist (not run) |

Pass today (existing behaviour, tasks 8.1, 8.3, 8.4): `Edited pinned note offers re-injection`, `Re-inject writes the refreshed note to the live session`, `Open the panel and read a pinned note`, `Finder scope defaults to whole vault and toggles to the configured subdir`, `Pinning from the panel feeds the injection set`, `Panel entry point hidden without a vault`. No earlier test covered the last four; `src/stores/pinnedNoteToasts.test.ts` covers part of the first two.

## Ambiguities

1. "The `Edit` button SHALL give the reason": the spec does not say how. A disabled button gets no hover in a browser unless wrapped, so the walk should check it.
2. "Closing a note with a conflict": the spec does not say in which view the reopened note shows `mine`. The test accepts either.
3. "A deleted note without unsaved text ... `p`, `o`, `x` ... change no pin": R7c says the bare keys ignore the focused view element. The test asserts no pin and no open while gone, and uses `p` after the file returns (focus on the panel) as the control. Whether `p` works with the focus still on that element once the note is back is not tested.
4. "Open the panel and read a pinned note ... a path outside the vault SHALL be refused": the TS test only checks that the refusal reaches the user and no text shows; the refusal itself is the backend test.
5. "Pinning ... subsequent spawns SHALL include it" and "a single labeled block" are backend behaviour; the TS tests stop at the command call.
6. "An edit of the body keeps the frontmatter bytes": `\r\n` files rely on `diskContent`; a BOM is not covered by any scenario.
7. The offer scenario does not say how long after the last save the offer may take. The test allows 10 s and does not check the 1 s wait of R10.
8. Task 1.2 (command registration, coverage row) has no test here.
