Linear: FRI-786

## Why

A markdown file tab shows only the source. The user wants to read the rendered document without leaving Nergal (FRI-786, was FRI-493).

## Scope

- A Source / Preview toggle in the tab of a markdown file (`.md` or `.markdown`, any letter case).
- Preview renders the current text of the tab, unsaved edits included, with the existing markdown view.
- A keyboard chord, `leader shift+m`, and its palette entry.
- Every open with a line number shows Source. When the cursor moves does not change: on a tab already on screen, a repeated open of the same line leaves it in place.
- **BREAKING**: the app opens only `obsidian://open` links with `vault` and `file`. It refuses every other action, parameter and `nergal://` address, with a notice.

## Non-goals

- No preview for `.mdx` or other file types.
- No search inside Preview. `Ctrl+F` does nothing there.
- No new file access: relative images and relative links do not work.
- No side-by-side view, no scroll sync, no mode saved to disk.

## Decisions

These are defaults of the lead. The user will review them; they are reversible.

- The toggle lives in the file tab. A tab opens in Source. The tab keeps its mode while it lives, not on disk.
- Preview renders the current text, with the existing markdown view and reading width, and gates remote images.
- The editor stays mounted while Preview shows. Undo, cursor, scroll and autosave behave as if no toggle existed.

## Capabilities

- New: `markdown-file-preview`.
- Modified: `platform-desktop-integration` (what the app opens for a link).
- Unchanged: `file-browser` (the editor tab), `session-fs-access` (no new read or write).

## Risk

risk_tier: critical — Preview puts links from any markdown file of any opened repository one click from a system action. Today an `obsidian://` link reaches Obsidian unfiltered, so it could create or overwrite a note. This change makes the app only ever ask Obsidian to open a note. If the note does not exist, Obsidian may create an empty one, as with any wikilink today. Web links and remote images still need a click. No new permission or file access. The editor stays mounted, so the change must not lose unsaved text.
