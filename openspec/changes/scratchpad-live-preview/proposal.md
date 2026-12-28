Linear: FRI-790, FRI-793

## Why

An outside change to an open note never reaches the editor, and the next autosave overwrites it without a word (FRI-790). The same editor shows markdown only as source, and the user wants to see `## TEXT` as a heading while typing (FRI-793). Both change the same editor, and the vault notes and the openspec artifacts will reuse both results.

## Scope

- An open note without unsaved text shows the text on disk.
- A note with unsaved text and a changed file keeps both versions until the user picks one.
- Every write of a note compares the file with the text it expects, at write time.
- Unsaved text survives a tab switch, a closed panel, a theme change, a closed tab, a changed folder and a quit.
- A note that cannot be read is not editable, and a note never grows past the 1 MB that hides it from the list.
- `Cite in scratchpad` adds its line to the current text of the note.
- Live preview in the editor: headings, bold, italic, strikethrough, inline code, fenced code, lists, task boxes, quotes, links, wikilinks and rules.
- `leader Shift+M` and a button in the panel switch between live preview and plain source.
- `Ctrl+click` opens markdown links and bare web addresses, as it already opens wikilinks.

Planning found four more ways to lose text in the same code. A tab switch within 300 ms of typing drops the text. A switch between two notes with unsaved text can write one note into the other. A note that fails to load opens empty, and typing replaces it. A citation into a note that was not opened yet replaces the note.

## Non-goals

- Vault notes (FRI-791) and openspec artifacts (FRI-792). This change only leaves reusable pieces for them.
- A merge view of the two versions.
- Task boxes that toggle with a click.
- Rendered tables, images, HTML and footnotes. They stay as source.
- Live preview in the markdown file tabs. They keep Source and Preview.

## Decisions

Decisions of the user:

- Live preview, not a static view: typing `## TEXT` shows a heading at once.
- The markup symbols show only on the lines of the cursor or the selection. The file stays plain markdown, and no character changes.
- `leader Shift+M`, the key of the file preview, and a visible control switch the mode.
- Nothing is overwritten when the file changed and there is unsaved text. The app says so and the user picks the version. Without unsaved text, the editor shows the new text.
- The live preview and the conflict handling are reusable, because vault notes and openspec artifacts come next.

Defaults taken in planning, all reversible:

- Live preview is on by default. One mode applies to all notes and survives a restart.
- The conflict notice has the look and the words of the one in the file editor.
- The mode button sits in the header of the panel.
- Closing a tab whose text cannot be saved keeps the tab and offers `Close without saving` in its notice. A dialog would show under the panel and could catch a stray `Enter`.
- Inside the scratchpad the key acts on the scratchpad. Elsewhere it keeps acting on the file tab.
- An underline of `-` or `=` turns the text above into a heading only after the cursor leaves the underline. Otherwise the start of a list would flash as a heading.
- A press of the mouse shows the symbols of its line on release, so the text does not move under the pointer.

## Capabilities

Modified: `scratchpad` (two modified requirements, the rest added).

Ceremony: standard.

## Risk

risk_tier: critical — the change rewrites the path that saves the user's notes, so a mistake is data loss. It also adds a lock around note writes and opens web addresses that come from note text.
