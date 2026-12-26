---
type: review
feature: archive-workspaces
reviewer: adversarial
reviewed_at: 2026-12-26T00:00:00Z
verdict: FAIL
---

# Review — archive-workspaces

## Diff scope

- Base `1241dfe3`, tracked plus untracked files. Tracked: 16 files, +222 / -54. Untracked: 1497 lines, tests and handoff included.
- Not run: cargo (reserved for builders). Rust findings come from reading the code, plus the real migrations and queries replayed in an in-memory SQLite. Window findings: vitest probes in a scratch copy, since removed. `handoff/evidence.md` was not read.

## Pass 1 — Bugs

- [Important] `src-tauri/src/lib.rs:1517` — The startup reconcile also runs on archived sessions and wipes their worktree link. Input: `w1` is archived with session `fix` (`worktree_path`, `nergal/fix`); the app starts once while that folder is not reachable (project on an unplugged disk, or the folder was moved). Result: `clear_missing` sets `worktree_path` and `worktree_branch` to NULL. When the disk is back and the user restores, `fix` opens in the repo root and its worktree and branch belong to no session, against "It SHALL keep its sessions, worktrees, branches". The start also raises "Worktree no longer exists" (`src/stores/hooks.ts:626`) with the name of a hidden session. Replayed in SQLite: the row ends as `('s1', None, None)`. The same code already does this to visible workspaces, but a paused project is the likely one to be offline and its user cannot see it happen. The plan keeps the reader because it "must see every session"; that reason holds for the duplicate checks, not for this write → skip sessions of archived workspaces in `reconcile_shared_worktrees`, and leave `sessions_with_worktrees` unfiltered. plan-covered: yes
- [Nit] `src/stores/workspaceArchive.ts:100` — Restore puts the workspace last, but the database keeps its old `sort_order`. Input: `a, b, c`; archive and restore `a`. The window shows `b, c, a`; `workspace.list` and the next launch show `a, b, c` (both reproduced) → insert at the stored position, or return the position from `restore_workspace`.
- [Nit] `src/stores/workspaceArchive.ts:30` — A failed `get_archived_workspaces` only logs to the console. The sidebar then shows no "Archived" section and, with nothing else listed, "No workspaces" (reproduced), so an archived project looks deleted → raise an error toast.
- [Nit] `src/stores/workspaceArchive.ts:78` — "Running" counts only the agent terminal (`live_ptys`). Input: the user types `exit` in the main terminal while a dev server runs in a quake shell of that session. `on_agent_pty_eof` clears the liveness and does not touch the aux shells, so archive shows no dialog and `kill_session_pty` ends the server → count sessions with a live aux shell as running.
- [Nit] `src/components/crosssession/CrossSessionPanel.tsx:82` — Threads with an archived session stay (declared non-goal), but the name falls back to `id.slice(0, 8)`. Ids are `<6 chars of workspace id>-<timestamp>-<n>`, so every session of that workspace gets practically the same label → resolve names from the archived list too.

## Pass 2 — Security

- Hostile agents belong to the other reviewer. One item on that border:
- [Nit] `src-tauri/src/commands/workspaces_sessions.rs:152` — Only the exact repo folder is refused. Input: `nergal://open-file` with a file in `<w1>/.worktrees/nergal/a`. Before the archive, `ownsPath` matched `w1`; now `resolve_repo_root` returns the worktree, and after the confirm dialog it becomes a new visible workspace with a session inside the archived session's worktree. `workspace.create` accepts that path too → refuse a path equal to or inside a worktree of an archived session, with the same message.

## Pass 3 — Compliance

- [Important] `src-tauri/src/commands/files.rs:985` — Search returns transcripts of an archived session whose worktree link was cleared. `archived_transcript_dirs` builds the denied folders only from the current `worktree_path`. Input: session `s1` worked in a worktree, the folder was removed by hand, the app restarted (the reconcile sets the path to NULL, before or after the archive), and `w1` is archived. Result: `~/.claude/projects/<encoded worktree>` is not denied, and both the window search and `search.global` return its lines. Found by reading, with the NULL row replayed in SQLite; no Rust test run. Spec: "SHALL NOT return Claude transcripts of its folder or of its sessions' worktrees" → also deny the recorded `session_transcripts.transcript_path` of each archived session. It holds one path per session, so fixing the reconcile finding is still needed for later cases. plan-covered: no

Requirements with their code (Rust paths under `src-tauri/src/`):

- [.] Archiving hides a workspace and keeps its data — `db/workspaces.rs:16`, `db/workspace_archive.rs:4`, `commands/workspace_archive.rs:34`, migration 039 at `db/mod.rs:311`. Broken by the reconcile finding.
- [x] Archive warns before it closes running sessions — `src/components/layout/Sidebar.tsx:787`, `src/stores/workspaceArchive.ts:43`, `:54`, `:71`. Database write first, then the close; the session list is read again after the dialog.
- [x] The Archived section lists and restores — `src/components/layout/ArchivedWorkspaces.tsx:6`, `src/stores/workspaceArchive.ts:93`, `commands/workspace_archive.rs:19`.
- [x] Other agents cannot see or reach an archived workspace — `ctl/archived.rs:9` called at `ctl/mod.rs:509`, `mcp/messaging.rs:459`, `mcp/worktree_sessions.rs:633`, `:731`, `:1368`, `:1550`; the directory reads `get_workspaces` (`mcp/directory.rs:132`).
- [.] Search skips archived workspaces — `commands/files.rs:907`, `:974`, `:985`. Broken by the transcript finding.
- [x] An archived workspace changes only through restore — `commands/workspaces_sessions.rs:161`, `commands/workspace_delete.rs:66`. The reconcile finding is the one other writer I found.

Checked without a finding: pending tab closes and their Undo toasts, panes and saved layout after a restart, unsaved files (copied before the prune), bell and unread maps, pinned notes and Linear pins (reloaded from the database), quake tab definitions, compose stop at exit, the Obsidian donor, thread pruning, and delete refusal before any row is touched.

Tasks 7.1 to 7.5 (gates and walks) are still open in `tasks.md`.

## Harness entropy check

- Speculative abstractions: no. WHAT-comments: none in the new code. New dependencies: none.

## Verdict

FAIL — The hide-by-default read and the single agent-control gate hold up, and I found no path where archive or delete removes data directly. Two gaps break stated promises: a startup while the project folder is offline strips worktree links from archived sessions, and transcripts of a session whose link was cleared stay searchable.

Contrived, no fix round: a `git worktree add` still running when the workspace is archived adds a tab with an empty pane and can start its env shells; a session deleted, then its workspace archived and restored inside the 7-second grace, stays listed after its row is gone; two folders whose paths differ only in punctuation share one Claude transcript folder, so archiving one hides the other's transcripts from search.

---

---
type: review
feature: archive-workspaces
reviewer: security
reviewed_at: 2026-12-26T10:15:00-03:00
verdict: FAIL
---

# Review — archive-workspaces (FRI-771)

Method: static reading of the diff against 1241dfe3 plus untracked files, and of the ctl and MCP call paths it depends on. The archive SQL and the path-denial rule were probed in an in-memory sqlite and Python. No cargo, no running app: the results below follow from the code, they were not observed in a live build.

## Diff scope

- Files changed: 17 tracked source files + 19 new source and test files · LOC: +242 / -38 tracked, about 1650 new

## Pass 1 — Bugs

None beyond the security findings.

## Pass 2 — Security

### Important

1. [Important] `src-tauri/src/ctl/archived.rs:9` — The gate reads only `session_id` and `workspace_id`, but the `crosssession.*` commands name sessions through `participants`, `conversations` and `thread_id`, so they skip it. Boundary: any ctl caller against an archived session. Input: agent control on, `s1` of archived `w1` has a thread with `s2`; the caller runs `crosssession.conversations`, then `crosssession.conversation-messages {"participants":["s1","s2"]}`. Result: the first lists `s1` with its last message and summary, the second returns every message body (`ctl/commands/integrations/crosssession.rs:46-95`); an unknown id returns an empty list. `crosssession.mark-seen` (`:97`, rule NEVER, no dialog) changes the same rows, and `crosssession.clear` (`:217`) deletes them; it asks in a dialog that shows only ids, and with free mode on it does not ask. The spec says "as for an unknown id for any other argument" and "Neither SHALL list it". The plan's list of arguments that name a session (`plan.md:67`) has only `search.global` and `crosssession.send`. The non-goal "threads keep their history" covers keeping the rows, not showing them to every agent; if the intent was to leave them readable, the spec needs that exception in words → in the ctl layer (not the shared cores the window uses), drop threads with an archived participant from the lists and counts, answer `thread_not_found` or an empty result for them, and skip them in mark-seen and clear — plan-covered: no
2. [Important] `src-tauri/src/commands/files.rs:997` — For a session with no worktree link, only the one recorded transcript file is denied, not the folder it is in. `session_transcripts` holds one row per session and each Stop overwrites the path (`db/transcripts.rs:34`). Boundary: a searching agent against an archived workspace. Input: `s1` lost its link in an earlier startup check; its old worktree's transcript folder holds `a.jsonl` (before a `/clear`), `b.jsonl` (recorded) and `b/subagents/agent-1.jsonl`; `w1` is archived; an agent runs `search.global {"text":"invoice"}`. Result: `ScopePlan::is_denied` uses component-wise `starts_with`, so `b.jsonl` is hidden and lines of the other two are returned (rule probed: True, False, False). The spec says search SHALL NOT return transcripts of its sessions' worktrees → deny the parent folder of the recorded transcript when it is a direct child of the transcripts root and is not the folder of a visible workspace or of a visible session's worktree; otherwise keep the file-level denial and add the sibling folder named after the file stem — plan-covered: yes (step 10 chose the single file)

### Nits

3. [Nit] `src-tauri/src/commands/obsidian.rs:135` — Input: only archived `w1` has a vault; an agent runs `obsidian.pre-bootstrap {"workspace_id":"w2"}`. Result: it gets `w1`'s `vault_root` with `inherited: true`. The switch to `get_all_workspaces` opens this. It gives the path only: ctl `obsidian.create-project-note` uses the workspace's own stored config, so no note content follows. The plan chose the donor behaviour for the window → keep it for the Tauri command and pass visible workspaces only from ctl
4. [Nit] `src-tauri/src/commands/workspaces_sessions.rs:331` — Input: an agent's `session.create` is inside `git worktree add` (lock released) when the user archives `w1`. Result: the row, its branch and its worktree land in the archived workspace, and the window gets a tab with no workspace. No agent starts, because `TerminalPane.tsx:54-86` finds no folder for it. `mcp/worktree_sessions.rs:1434` has the same gap: its check at `:1368` runs before the slow step. Narrow race, nothing is lost → check `workspace_archived` under the second lock, next to the insert, and use the existing rollback
5. [Nit] `src-tauri/src/ctl/commands/git_files/notes.rs:185` — Spec notes are keyed `<change>/<artifact>` with no workspace. Input: `spec-annotation.counts {"prefix":"a"}`, then `spec-annotation.list` or `.add` on a returned key. Result: an agent reads the user's notes on an archived workspace's specs and adds to them without a dialog. Older than this change, and the gate cannot fix it because the row names no workspace → record it as a known limit in the spec, or open an issue for a workspace column
6. [Nit] `src-tauri/src/ctl/registry.rs:460` — Input: `activity.list` after the archive. Result: older entries still show the caller label and arguments of archived sessions, such as ids and names. The ids no longer resolve through the gate → state in the spec that the activity log keeps its history
7. [Nit] `src-tauri/src/commands/workspaces_sessions.rs:176` — Only linked worktrees are refused. Input: `workspace.create` with the folder of an archived session whose link was reset, but whose folder exists again. Result: a visible workspace on the archived repository, whose `branch.list` shows the archived sessions' branches. The spec covers linked worktrees only → also refuse a folder whose git common directory is an archived repository, or record the limit

Checked and clear

- Archive, restore and delete: no ctl command or MCP tool reaches `archive_workspace`, `restore_workspace` or `get_archived_workspaces`; all three are ledgered `NotAgentFacing`. `workspace.delete` and `session.delete` stop at the gate, and `gather` refuses by itself. `workspace.create` on the archived folder fails, also through a symlink.
- Gate order: it runs after argument validation and authorization and before the precheck, so no dialog names an archived workspace. A database error refuses the call. After a dialog, `session.create` reads the filtered list again and worktree creation checks again.
- MCP tools: `list_sessions`, `get_session` and `search_sessions` use the filtered read, also for a session that is still live. `send_to_session`, `create_worktree_session`, `request_session_resume` and both approval paths check. `get_pr_status` and `get_git_status` accept only the caller's own id.
- Messages: the gate gives the unknown-id text. The folder refusal does reveal that an archive exists; the spec asks for that exact text.
- Search: stored and canonical forms are both denied, and matching is by path component, so `-api` does not hide `-api-2`. An archived `active_workspace_id` gives no vault and no OpenSpec folder.
- Writes: the migration adds one nullable column, NULL means visible. Restore updates and reads in one transaction and rolls back on error. The startup check skips archived sessions. `delete_rows` reads all workspaces, so a session unknown to the delete still stops it. A failed copy of unsaved edits does not stop the terminals from closing.

Gate 4 (insecure defaults): PASS. The diff adds no secret, credential, environment fallback, permission or debug switch. The new default (NULL is visible) is the state the spec asks for on upgrade, and the default read is the closed one. The new checks return an error when the database read fails; none falls back to "not archived".

## Pass 3 — Compliance

- Findings 1 and 2 are also divergences from "Other agents cannot see or reach an archived workspace" and "Search skips archived workspaces".
- [x] Agent control refuses archived ids — holds for `session_id` and `workspace_id`; finding 1 for other arguments
- [x] The agent directory omits archived sessions; message, resume and worktree requests refused; earlier requests cannot be approved — by code reading
- [.] Search hides an archived transcript whose worktree link is gone — holds for the recorded file only (finding 2)
- [x] An archived workspace gives no vault to a search — `files.rs:907`
- [x] An archived workspace changes only through restore (add, add inside a linked worktree, delete) — by code reading

## Harness entropy check

- Speculative abstractions? no · WHAT-comments? no · New deps without user confirm? no

## Verdict

FAIL — Two confirmed gaps let an agent read archived content that the spec hides: message history through the `crosssession.*` arguments the gate does not know, and older transcripts of a session whose worktree link was reset. Finding 1 also lets an agent change that history, and delete it without a dialog when free mode is on. Neither gives access to a terminal, a worktree or a branch, and neither lets an agent archive, restore or delete a workspace. The rest of the boundary holds.

---

---
type: review
feature: archive-workspaces
reviewer: verify
reviewed_at: 2026-12-26
verdict: FAIL
---

# Verify — archive-workspaces (FRI-771) review fixes

Paths are relative to the worktree. No cargo: Rust results come from reading the code. The two vitest files (`workspaceArchive*.test.tsx`) pass, 13/13.

## Adversarial findings

| # | Finding | Status | Where |
|---|---|---|---|
| 1 | Startup reconcile reset archived links | closed | `src-tauri/src/db/sessions.rs:208` (its only reader is `src-tauri/src/lib.rs:1518`) |
| 2 | Restore order differs after restart | closed | `src-tauri/src/db/workspace_archive.rs:19` |
| 3 | Failed load of the archived list was silent | closed | `src/stores/workspaceArchive.ts:30` |
| 4 | Live shells did not count as running | closed | `src/stores/workspaceArchive.ts:79-81` (exited shells leave the list through `kill_aux_shell`) |
| 5 | Message panel showed id slices | closed | `src/components/crosssession/CrossSessionPanel.tsx:84-91` |
| 6 | A folder inside an archived worktree could be added | closed | `src-tauri/src/commands/workspaces_sessions.rs:175-186` |
| 7 | Transcripts of a reset link stayed searchable | closed | `src-tauri/src/commands/files.rs:985-1048` |

## Security findings

| # | Finding | Status | Where |
|---|---|---|---|
| 1 | `crosssession.*` skipped the gate | partly closed | `src-tauri/src/ctl/commands/integrations/crosssession.rs:129`, `:164`, `:292`; see Important 1 |
| 2 | Earlier transcripts of a reset link | closed | `src-tauri/src/commands/files.rs:1032-1046` |
| 3 | ctl got the vault of an archived workspace | closed | `src-tauri/src/ctl/commands/integrations/obsidian.rs:225` |
| 4 | Session created during the archive | closed | `src-tauri/src/db/sessions.rs:6-11` |
| 5 | Spec notes not tied to a workspace (accepted) | stated, reading only | `openspec/changes/archive-workspaces/specs/workspace-archive/spec.md:139`; see Nit 2 |
| 6 | Activity log keeps history (accepted) | stated | same line |
| 7 | Folder of a reset link could be added | closed | `src-tauri/src/commands/workspaces_sessions.rs:181` |

## Important

1. `src-tauri/src/ctl/commands/integrations/crosssession.rs:129` (also `:164`, `:292`): the archived check looks up each element of `participants` as a session id, but the shared cores match conversations by `conversation_key`, which is the sorted ids joined with `|` (`src-tauri/src/mcp/messaging.rs:859-860`). A caller that passes the joined key as one element passes the check and still matches. Input: archived `old` has a thread with `A`; `crosssession.conversation-messages {"participants":["A|old"]}` returns every message; `crosssession.mark-seen` with the same value marks it; `crosssession.clear {"conversations":[["A|old"]]}` deletes it, with no dialog in free mode. The args schema sets no format or minimum count (`ctl/commands/integrations/rows.rs:384-390`). Deduced from the code, not run. Fix direction: decide on the participants of the matched threads, not on the argument (drop matched threads for which `any_archived(&thread.participants)` is true, in all three), and add this input to `ctl/commands/integrations/archived_tests.rs`.

## Nits

1. `src-tauri/src/mcp/messaging.rs:681-700`: the MCP tool `list_threads` still lists the caller's threads with an archived participant, with its id and the thread summary. The fix hid them in agent control only, and the spec sentence about threads names agent control only, while the same requirement says agent tools do not list an archived session. Either filter here too or state the limit. Not introduced by the fixes.
2. `openspec/changes/archive-workspaces/specs/workspace-archive/spec.md:139`: the accepted limit on spec notes says they stay readable. `spec-annotation.add` can also write on them (finding security 5); the spec does not say so.
3. `src-tauri/src/commands/files.rs:1010-1030` (introduced by the fix): every search now reads all session transcripts and canonicalizes each recorded path and folder of every visible session while the DB lock is held, also when no workspace is archived. Return early when `get_archived_workspaces` is empty.

## Regressions looked for, none found

`create_session` callers all roll their worktree back on the new refusal (`workspaces_sessions.rs:335`, `commands/branches.rs:232`, `linear/mod.rs:711`, `clickup/mod.rs:970`, `mcp/worktree_sessions.rs:1447`). `create_workspace_core` returns an existing visible workspace before the new worktrees-root check. The unread count keeps the old filter (`human_seen_at IS NULL`). `restore_workspace` stays in one transaction.
