# Red notes: spec-artifact-editing

## Files

- Harness: `src/test/specDisk.ts` (the openspec folder of each session behind the backend commands, no UI) and `src/test/specArtifactWorld.tsx` (real `RightPanel`, `SpecContentWrapper`, `SpecPanel`, tab store and shortcut dispatcher).
- TS tests: `src/components/spec/specArtifact{Reading,Editing,Annotations,Exit}.test.tsx`.
- Rust tests: `src-tauri/src/commands/openspec_artifact_tests.rs`, declared in `commands/openspec.rs` (the only edit of an existing file).

## Assumed seams

### Backend (Rust signatures)

Pure cores of the two commands, in `commands/openspec.rs`:

```rust
fn write_artifact_guarded(openspec_dir: &Path, change_name: &str, artifact_path: &str, content: &str, expected: Option<&str>) -> Result<SaveOutcome, String>
fn read_artifact_if_present(openspec_dir: &Path, change_name: &str, artifact_path: &str) -> Result<Option<String>, String>
```

`SaveOutcome` is `crate::commands::files::SaveOutcome`. The tests also use the ctl functions `writable_artifact_path` and `write_artifact_with`, which stay.

### Commands

- `read_openspec_artifact {sessionId, changeName, artifactPath}` answers the text or `null`, and rejects for a read error.
- `write_openspec_artifact {sessionId, changeName, artifactPath, content, expected}` answers `{status: "written" | "changed" (with disk) | "missing"}`.

### What the tests read from the screen

- Buttons by accessible name: `Edit` (with `aria-pressed`, `aria-disabled` or `disabled`, and the reason as `aria-description`, as `EditToggle` does), `Keep mine`, `Load disk version`, the artifact tabs, the spec names, `Send to Agent`.
- The annotation buttons have no name today. The harness finds them by their lucide icon (`highlighter`, `message-square`, `trash2`), so a new icon breaks the harness, not the behaviour.
- Reading view: `[data-markdown-view]`. Editor: `.cm-editor`. Visibility rules: `hidden`, the classes `invisible` and `hidden`, and the inline styles.
- The panel is `[data-focus-zone='panel']`.
- Texts: the ones of the spec, plus `File not found`, `This change may have been moved or archived.`, `This file changed on disk. Autosave is paused.`, `This file was deleted. Autosave is paused.`, `Not saved:`, `Unsaved text recovered`, `Cleared All annotations removed`, `All specs`.
- Recovery copy: session id `A`, path `openspec/changes/demo/plan.md`.

## Rust tests (not compiled: the two functions do not exist, so the module fails to build)

`rtk proxy cargo fmt --check` passes. No cargo build or test was run, so no Rust test has been seen to fail or pass.

- Task 1.1: `the_artifact_write_compares_the_file_first`, `a_matching_write_of_an_active_change_reaches_the_file` (positive control), `a_write_that_expects_no_file_creates_nothing_for_a_missing_change`, `the_artifact_write_refuses_what_is_not_an_active_change`, `the_artifact_write_refuses_links_that_leave_the_change` (unix), `the_window_write_creates_no_folder_where_the_agent_write_does`.
- Task 1.3: `a_missing_artifact_reads_as_none`, `an_archived_change_is_still_read_by_its_name`, `a_missing_change_reads_as_none_with_and_without_an_archive_folder`, `a_missing_openspec_folder_is_a_read_error`, `a_traversal_is_a_read_error`.

Tasks 1.4 to 1.7 are behaviour that exists, with tests that exist; none was added:

- `fs_guard.rs`: absolute paths outside and inside the base, parent traversal, symlink escape, nested path, new file, new nested directory, change name traversal.
- `commands/openspec.rs`: `traversal_is_rejected`.
- `commands/files_core_tests.rs`: the extra rule does not reach the webview.
- `ctl/confine_tests.rs`: relative symlink into a protected root, sibling of a protected name.

Left to the builder (task 1.2): the test of `write_artifact_file` in `commands/files_webview_tests.rs` moves to the new write.

## TS tests: 24, of them 17 fail and 7 pass today

### Reading

| Test | Today |
|---|---|
| Spec opens in read-only | passes: existing behaviour |
| The agent writes an artifact without unsaved text | fails: the artifact is read once, the checkbox never ticks |
| A missing artifact shows as not found until it returns | fails: no second read, `File not found` never shows |
| A first read that fails shows as not found (task 2.3) | passes: existing behaviour |

### Editing

All 7 fail for the missing `Edit` button. The first one fails one step earlier: the key opens no editor.

### Annotations

| Test | Today |
|---|---|
| Unsent annotations block the editor | fails: the key gives no reason |
| An annotation of an agent does not close the editor | fails: no `Edit` button |
| The editor blocks annotation mode | fails: no `Edit` button |
| The text stays still during annotation mode | fails only at the end: the text never refreshes after the mode. The stillness itself holds today |
| Toggle into annotation mode via button, via shortcut, Exit annotation mode | pass: existing behaviour |
| Global comment captures non-anchored feedback, Clear all wipes the current scope | pass: existing behaviour |

### Exit

All 4 fail for the missing `Edit` button.

## Later steps checked against the vault note view

A temporary copy of the tests ran against `ObsidianNoteView` and passed, then was removed. It covered: open, type, autosave and leave with the key; unsaved text against an outside write (`Keep mine`, `Load disk version`); refresh without unsaved text; the navigation keys in CodeMirror; the mixed line endings refusal; both orders of the archive during an edit; quit with a conflict.

Not checked past the first missing step, because vault notes have no counterpart: session switch, session delete and merged cleanup (notes have no owner session), artifact and spec tabs, `File not found` while editing, consolidated and archived read-only, the annotation steps that need the editor. A separate check showed that the harness can switch and delete sessions, open a spec by name and add and clear annotations.

## Ambiguities

- The spec names `Ctrl+Shift+X` (clear all) and `Ctrl+Shift+O` (global comment) in annotation mode. Neither binding exists (`ctrl+shift+o` opens the Obsidian panel). The tests press the buttons.
- "The in-progress pinpoint selection is cleared" on exit has no test.
- The `Annotate` button has no accessible name today, although the spec calls it `Annotate`.
- A read of a missing consolidated spec: `null` or error is not stated. No test.
- `SavedDocView` words some texts with "note" today (the subject of a notice, `This note no longer exists.`, `Could not open the note:`), so it has to take them from the caller. The tests assume the texts above, with "file".
- "A change is archived during an edit" depends on the 2 s poll counted from the attach of the document.
- Tasks 6.1 and 6.2 (translation wiring, docs) have no test.
