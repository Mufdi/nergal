---
type: review
feature: artifacts-panel
reviewer: adversarial
reviewed_at: 2026-12-26
verdict: FAIL
---

# Review — artifacts-panel (FRI-776)

## Diff scope

- 15 tracked files (+68 / -28) and 9 new source and test files (1944 lines), base 77d407a7.
- Cargo was not run (reserved). The Rust findings come from reading the code against the real transcript records of this machine (shapes only). The panel probes ran in a scratch copy, now deleted.

## Important

1. [Important] `src-tauri/src/agents/claude_code/artifacts.rs:158` — For the built-in tool, the page is always `toolUseResult.path`, so a secondary file replaces the entry page. The spec says "A secondary page SHALL NOT replace the entry page of an artifact"; only `publish_files` follows it (`:145-150`).
   - Input: an artifact made from a type, published with the built-in tool. Its result has `type`, `files_written[].path` (served names) and `path` (the one local file of that call).
   - Evidence: the 41 non-error built-in publishes found here belong to 3 artifacts, and 2 of them are typed. One has 24 publishes. Its `path` is a `.json` manifest first, then 15 different `.html` files, then the manifest three times, then 5 more `.html` files. None of the typed publishes serves an `index.html`.
   - Wrong result: the panel offers a preview titled as the whole artifact, but it shows only the last file sent (one card or slide). After a manifest publish, the preview disappears. A later single-file publish brings it back with another fragment.
   - The locked test "A second page does not replace the entry page" uses only the server route (`artifacts_tests.rs:621`), so it passes.
   - Fix direction: when the result lists `files_written`, take `path` as the page only if that file was served as `index.html`; otherwise keep the earlier page. A result without `files_written` keeps today's rule. Add a built-in case to the tests. plan-covered: no (plan step 1 says "Built-in tool: page = `path`", which contradicts the spec here)

2. [Important] `src/components/artifacts/ArtifactsPanel.tsx:212` — After a mouse click on a row's "Open", `Enter` opens that same link again instead of previewing the selected row. The button keeps DOM focus, `Enter` returns early for a `button` target, and the native click fires.
   - Reproduced (vitest, two entries `a` and `b`): click "Open" on `a`, press `ArrowDown` (cursor moves to `b`), press `Enter`. Result: the browser receives the link of `a` twice, no page is read, no preview opens.
   - The spec says the panel SHALL preview with `Enter`. The arrows and `O` follow the cursor in the same state, so only `Enter` acts on another entry.
   - Fix direction: give focus back to the panel root when "Open" is clicked, as `keepKeyboard` already does for the row and Back. plan-covered: no

## Nits

1. [Nit] `docs/architecture.md:76` — "on mount and when a turn or a session starts" is wrong: the list reloads when a turn or a subagent **ends** and when a session starts (`ArtifactsPanel.tsx:36`). Fix the sentence.
2. [Nit] `src/components/artifacts/ArtifactsPanel.tsx:197` — `O` does not follow the bare-letter contract of `docs/patterns.md` §8: no `e.defaultPrevented` or `leaderPendingAtom` guard, and the tooltip says "Open in browser" without `(O)`. No leak today: the dispatcher stops chord keys in the capture phase (`leader o` is Toggle Ports). Add the guard and the letter, and name the panel in the §8 precedents.
3. [Nit] `src-tauri/src/agents/claude_code/artifacts.rs:215` — When a publish merges by link, the entry takes the newest id. The panel selects by id, so the cursor jumps to the first row on that reload (reproduced with a changed id), and `Enter` before the reload fails with `artifact not found`. Keep the first id as the public id. The scenario pins only "the one of the server publish", so check the locked test first.
4. [Nit] `src-tauri/src/commands/artifacts.rs:123` — Each preview scans the whole chain again. The largest transcripts here are 584 MB and 892 MB; a plain Python line scan of them took 2.4 s and 3.9 s (Rust not measured). The list scan already has the page path; a small cache keyed by session and conversation would avoid the second scan.
5. [Nit] `src-tauri/src/agents/claude_code/artifacts.rs:195` — `https://claude.ai:443/a` passes the filter, because the `url` crate drops the default port. The spec says "no port". It is harmless, since the stored link has no port: either accept it in the spec or check the raw text.

## Spec conformance

| Requirement | Code | Result |
|---|---|---|
| Lists the publishes of the current conversation: both routes, subagents, chain, merge, order | `artifacts.rs:42-77`, `:108-180`, `:199-239`; `commands/artifacts.rs:55-74` | Met |
| Reload, stale replies, close on a new conversation | `ArtifactsPanel.tsx:112-135` | Met |
| Keep the selected entry | `ArtifactsPanel.tsx:147-164` | Met, except Nit 3 |
| Codex, empty, loading and error states | `ArtifactsPanel.tsx:232-237`, `commands/artifacts.rs:36-40` | Met |
| Only claude.ai links can be opened | `artifacts.rs:189-197`, `ArtifactsPanel.tsx:267` | Met, except Nit 5 |
| A local page is offered for preview | `commands/artifacts.rs:84-91`, `:117-137`; `artifacts.rs:145-151`, `:158-162` | **Not met** for secondary pages of the built-in tool (Important 1) |
| The preview runs no script and loads nothing remote | `previewDocument.ts:3-11`, `ArtifactsPanel.tsx:298-302` | Matches the spec text; rendering waits for walk 7.2 |
| Reachable and keyboard driven | `topBarPanels.ts:17`, `shortcuts.ts:759`, `ArtifactsPanel.tsx:137-143`, `:190-224`, `:304-308` | **Partly met** (Important 2) |

Checked without a finding:
- A partial last line and invalid UTF-8 are skipped, and the next reload reads the line again. The longest line in the three largest transcripts is 4 MB.
- A failed publish carries `is_error` and a string, and adds nothing.
- Session switch: the content is keyed by session id.
- `/clear` and resume: the stored id is written before `hook:event` is sent (`hooks/server.rs:1689`, `:1822`).
- `SubagentStop` has a hook row (`setup.rs:75`).
- A failed list followed by a good one keeps the cursor when the user moved it with the arrows (probe).

Open tasks: 7.2 and 7.3 (built-app walks) are not done, as `tasks.md` says.

## Harness entropy check

- Speculative abstractions: no. WHAT-comments: no. New dependencies: no.

## Verdict

FAIL — Both Important findings break a SHALL of the spec. The first one shows the wrong page for 2 of the 3 artifacts that the built-in tool published on this machine. The rest of the parsing, the conversation chain and the stale-reply handling match the spec.

One line on rare cases: a turn interrupted by the user may send no `Stop`, so its publish would show on the next reload (not tested).

---
type: review
feature: artifacts-panel
reviewer: security
reviewed_at: 2026-12-26
verdict: PASS_WITH_NOTES
---

# Security review: artifacts-panel (FRI-776)

Scope: the uncommitted work on base 77d407a7. Cargo was not run (reserved), so the Rust conclusions come from reading the code. The frame conclusions come from a probe on WebKitGTK 2.50.4 (4.0 typelib; the 4.1 library the app uses is the same version), with the window policy of `tauri.conf.json` and the policy and style strings of `previewDocument.ts`. The installed app was not used.

## Important

None.

## Nits

1. [Nit, low] `src/components/artifacts/ArtifactsPanel.tsx:301`: a previewed page can freeze the whole Nergal window.
   - Input: a 1.5 KB page with inline SVG, nine groups where each one references the previous one ten times with `<use>`. It needs no script and no remote content, so neither policy stops it.
   - Boundary: page content in a sandboxed frame, possibly copied by the agent from a website or a repository, against the availability of the app. The frames share the web process of the main window.
   - Result: the host page stopped answering for the rest of a 60 second run. A smaller version with 100,000 references blocked it for 4.2 s. In Nergal every panel and terminal view would stop until the process is killed. No data is read or sent.
   - Preconditions: the agent publishes that page and the user opens its preview. The preview does not reopen by itself.
   - How checked: probe with a 50 ms heartbeat in the host page. Control: a plain page kept the heartbeat at 0.1 s.
   - Smallest fix: record it as an accepted limit in `plan.md`. The 16 MiB cap does not help. A real fix is a preview in its own webview process, which is out of proportion here.

## Gate 4: insecure defaults

Verdict: PASS. The new code reads no environment variable and has no secret, credential, crypto, debug switch or permissive fallback. Its defaults fail closed: an unparsed or foreign link becomes no link, a relative or unreadable page becomes no preview, an unknown artifact is refused, a session of another agent gets an empty list. `capabilities/` and `tauri.conf.json` are unchanged.

## Checked without a finding

**Transcript to list**
- Text inside a tool result cannot forge a publish. Only the parsed record is read, and a result counts only if its `tool_use_id` matches an earlier publish call (`artifacts.rs:108-138`).
- An MCP server that the user approved under the name `claude-artifacts` can choose title, version and link. The title is rendered as text by React. The link must still pass the claude.ai filter and needs a user action. Any claude.ai path is accepted, not only artifact paths; I found no harmful result, so this is not a finding.

**File reads**
- The webview sends an id, never a path (`commands/artifacts.rs:202-206`). The path comes from the agent's own call or from the built-in tool's result.
- A symlink named `.html` is followed, so the preview can show any file the user can read. It crosses no boundary: the content goes only to the user's screen, in a frame that cannot send it, and no ctl command returns it.
- FIFOs, devices and directories are refused before the open. The read is bounded at 16 MiB + 1. Swapping the file for a FIFO between check and open needs the same user account.
- The cached listing is matched by conversation and project folders, and the file is checked again on each read.

**Frames (probe)**
- Controls: with no sandbox the listener got 19 requests. With one sandboxed frame it got the nested frame, a clicked link and a download link.
- With the two real frames it got none: refresh, base, icon, manifest, stylesheet, import, font, preload, preconnect, object, embed, nested frames, media, images, SVG references, scripts, event handlers and shadow root.
- Clicks in the real frames on links to self, `_blank`, `_top`, `_parent`, download, `nergal:`, `file:` and `data:`, and on a form button, sent no request and moved no frame.
- No message reached the parent and no page script ran.
- Tauri and its plugins inject their scripts only in the main frame. Even a script that the host injects in every frame got no click or timer callback inside the sandbox, so the opener plugin's link handler cannot be triggered from a page.
- Attribute escaping covers `&` and `"`, which is enough for a double-quoted `srcdoc`.
- `dns-prefetch`: no lookup of the name was seen, but the unsandboxed control showed none either, so this stays unsettled. It is already an accepted limit in the plan, and a page without scripts has nothing to add to the name.

**Link and shell `open`**
- The stored link is the serialized form of the parsed URL, so the filter and the browser see the same text. It always starts with `https://claude.ai/`, and the default scope of the shell plugin accepts only http(s), mailto and tel.

**Memory and time**
- The scan holds one line at a time and parses only relevant lines. Each turn or subagent end starts a full scan, and scans can overlap on very large transcripts. That is a cost of the user's own conversation, not a crossed boundary.

**`ui.action`**
- `open-artifacts` only toggles the panel, without focus. An agent cannot select, preview or open a link through it. Both Tauri commands are marked as not agent facing.
