## 1. Allow list and fragments

- [x] 1.1 Test (Red): "A transcript match is a short fragment", "Fragments come newest first and capped", "The limits of the arguments"
- [x] 1.2 Test (Red): "Typed user text and assistant text are searched", "A command that the agent ran is found", "A search does not find its own command"
- [x] 1.3 Test (Red): "A tool result inside a user record gives no result", "A file tool input gives no result", "Thinking gives no result"
- [x] 1.4 Test (Red): "An attachment gives no result", "System and hook content gives no result", "Sections with an id are removed and the typed words stay"
- [x] 1.5 Test (Red): "Marked user records give no result", "Marked assistant records give no result", "Injected text in a user record gives no result"
- [x] 1.6 Test (Red): "An unknown block type gives no result", "An unknown record type gives no result", "A copied message counts once", "The caller's own conversation is searched"
- [x] 1.7 Test (Red): "A marker set to false excludes nothing", "A message counts once", "A match in a very long word gives no result"
- [x] 1.8 Test (Red): "A tagged block leaves the typed block in"
- [x] 1.9 Add `search/transcripts.rs`, call it from `search.global` and add the limited waiver (plan steps 4 to 6)

## 2. Credential filters

- [x] 2.1 Test (Red): "Assignments, headers and addresses are masked", "Names and flags of commands are masked", "Keys by their own shape are masked"
- [x] 2.2 Test (Red): "A credential at the edge of a fragment never shows in part", "Forms of a user and password flag are masked"
- [x] 2.3 Test (Red): "Escaped spaces and quotes do not end a value", "A private key after a name and a line break is masked whole", "An unquoted private key assignment is masked whole"
- [x] 2.4 Test (Red): "A secret name before a Bearer value masks both words", "A secret marker does not hide the next one", "Two rules that overlap give one mask"
- [x] 2.5 Add `shape_value_spans`, then add the transcript mask (plan steps 1 and 2)
- [x] 2.6 Test (Red): "The detector withholds what the mask missed", "A match that touches a reported credential gives no result", "A failing detector withholds the fragment"
- [x] 2.7 Test (Red): "Part of a word near a credential gives no result", "A later clean occurrence gives the fragment"
- [x] 2.8 Add the detector and the rules for occurrences (plan steps 3 and 4)

## 3. Scope, window, time and pointer

- [x] 3.1 Test (Red): "Only the caller's project is searched by default", "A caller outside Nergal must name all_projects", "days_back widens the transcript search"
- [x] 3.2 Add the project scope and the window (plan steps 4 to 6)
- [x] 3.3 Test (Red): "Other protected folders stay closed", "A link out of the transcripts folder is not followed"
- [x] 3.4 Test (Red): "A search that runs out of time returns the newest part", "Earlier work shortens the transcript search"
- [x] 3.5 Add the order and the time limit (plan steps 4 and 5)
- [x] 3.6 Test (Red): "Nothing found points to the transcript search", then add the note and the tool text (plan step 7)
- [x] 3.7 Test (Red): "Search the workspace files", "Search is capped", "Vault subdirectory outside the vault" (current behaviour; the locked `search_tests.rs` covers them)
- [x] 3.8 Test (Red): "Transcript by Nergal id", "Transcript of a Codex session", "Transcript tail", "Transcript id with a separator" (current behaviour of `session.transcript`, in the same locked file)

## 4. Verification

- [x] 4.1 `cargo clippy -- -D warnings`, the full Rust suite with `GIT_CONFIG_GLOBAL=/dev/null` and `rtk proxy cargo fmt --check`, through the batch wrapper
- [x] 4.2 `npx tsc --noEmit`
- [x] 4.3 `openspec validate transcript-search-fragments`
- [x] 4.4 Measure real transcripts with an ignored test that reads the folder from an environment variable. Print counts and seconds only: matches, withheld, masked, conversations. Never print text, paths or values. Run it with `days_back` 365.
- [x] 4.5 Compare the filters with `gitleaks` on invented samples in a temporary folder. Record which formats each one finds. Nergal does not call `gitleaks`.
- [x] 4.6 Walk in an isolated profile with invented transcripts: run `nergal ctl search.global` on the transcript scope. Confirm fragments, masking, the project scope and `days_back`. Confirm that the window search panel shows the same hits as before. Never use the real profile.

## 5. Review fixes

- [x] 5.1 Test (Red): "Markdown and code forms of a named value are masked", "A Markdown label in prose loses one word", "Three asterisks already in a text cause no error"
- [x] 5.2 Read Markdown and code marks around a name and its value
- [x] 5.3 Test (Red): "Keys of more providers are masked", "A flag that ends in u after a digit is masked", "Invisible characters do not split a name from its value"
- [x] 5.4 Add the provider prefixes to the mask and the detector, digits in a combined flag, and remove invisible characters
- [x] 5.5 Test (Red): "A folder inside an archived workspace stays out", "A visible workspace inside an archived one is searched", "An archived workspace below the project stays out"
- [x] 5.6 Drop the messages of archived workspaces by their `cwd`
- [x] 5.7 Test (Red): "A line longer than 8 MB is skipped", "The time limit ends between two matches of one message", "The time limit ends between two messages of one record", "White space in the query is collapsed"
- [x] 5.8 Bound the lines, check the time inside a message, find neighbour credentials by bisection, collapse the query and keep accented text on the fast path
- [x] 5.9 Test (Red): "The skill names the transcript search", then name the transcript search in the installed skill
- [x] 5.10 Test (Red): "Text joined to a backtick is part of the value", "A scheme in backticks does not end the header", "A lost folder written with two dots stays out"
- [x] 5.11 Keep the text joined to a backtick, read past a scheme in backticks, and resolve a lost folder through its nearest parent
