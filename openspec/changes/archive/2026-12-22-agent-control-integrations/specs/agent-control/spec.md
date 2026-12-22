## ADDED Requirements

### Requirement: Linear workspace, key and sync commands

With agent control on, the registry SHALL hold `linear.status`, `linear.validate-key`, `linear.workspaces`, `linear.add-workspace`, `linear.remove-workspace`, `linear.set-active-workspace`, `linear.sync`, `linear.teams` and `linear.select-teams`. The legacy single-key commands `linear_set_key` and `linear_clear_key` SHALL NOT be exposed: the poller reads the legacy key only when no workspace is active, and clearing it leaves the active workspace's key in place. `linear.status` SHALL return the sync state, the active workspace id, the selected team ids and `key_on_disk` of the active workspace, and SHALL NOT return a key. `key_on_disk` being `true` SHALL mean the key sits in the plaintext fallback file instead of the keyring, and the result SHALL then carry a `warning` that says so. `linear.validate-key` SHALL check the active workspace's key and return the viewer `id` and `name`, and SHALL NOT return the viewer email. `linear.add-workspace` SHALL take the key as `api_key`, and `linear.add-workspace` and `linear.remove-workspace` SHALL be destructive. `linear.add-workspace` SHALL validate the key, store it, then record the workspace, as the Tauri command does. `linear.add-workspace` is a call whose dialog cannot name the organization, because Linear identifies it only after the key is sent: the dialog SHALL say so in a `Workspace` line, and the result and the activity-log row (`args_summary`) SHALL name the organization that was added. `nergal ctl` SHALL accept `--args -` to read the JSON object from stdin, and the help of `linear.add-workspace` SHALL recommend it, so the key stays out of argv and the shell history; when stdin is a terminal it SHALL refuse with a usage error that says to pipe the JSON object, and SHALL NOT wait for input. `linear.select-teams` SHALL return `invalid_args` naming the first id that is not a team of `linear.teams`, SHALL store nothing in that case, and SHALL collapse a repeated id, so the list never holds more ids than there are teams. Every result of this change SHALL use snake_case field names, whatever the Tauri command serializes: each command SHALL return its own output type with snake_case fields (a DTO for each view that has a multi-word field), and a view whose fields are all one word (`linear.teams`, `linear.projects`, `linear.cycles`) MAY be serialized as it is; no generic key transform runs, so keys inside user content or config values are never rewritten. A call that needs a key and finds none for the active workspace SHALL return `no_linear_key`, and a comment or close-out SHALL return it before any write, so a close-out with no key neither unbinds the session nor marks the issue closed out. A comment or close-out that carries a comment or a state SHALL load the Linear client before any write, so a key that cannot be read (a locked keyring) and a state that is no longer valid for the issue SHALL return an error and write nothing: no comment, no unbind and no closed-out marker.

#### Scenario: Add a workspace

- **GIVEN** agent control is on, free mode is off and no workspace exists
- **WHEN** an agent runs `nergal ctl linear.add-workspace api_key=lin_api_example` and the user clicks "Allow"
- **THEN** the key SHALL be validated against the API, stored under the organization's entry, the workspace SHALL be recorded and become active, and the result SHALL hold the workspace row and `key_on_disk`

#### Scenario: A plaintext fallback is reported

- **GIVEN** the keyring is unavailable so the key lands in the fallback file
- **WHEN** an agent runs `nergal ctl linear.add-workspace api_key=lin_api_example`
- **THEN** the result SHALL hold `"key_on_disk":true` and a `warning` naming the fallback file

#### Scenario: The key is not in the dialog, the log or the result

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.add-workspace api_key=lin_api_example`
- **THEN** the confirmation payload SHALL show `"api_key": "***"`, the activity entry `args_summary` SHALL show `"api_key":"***"`, and neither the result nor the output of `activity.list` SHALL contain `lin_api_example`

#### Scenario: The legacy key commands are not commands

- **WHEN** an agent runs `nergal ctl linear.set-key api_key=x`
- **THEN** the error reason SHALL be `unknown_command`

#### Scenario: Validate with no key

- **GIVEN** no workspace is active
- **WHEN** an agent runs `nergal ctl linear.validate-key`
- **THEN** the error reason SHALL be `no_linear_key`

#### Scenario: Validate returns no email

- **GIVEN** a valid key whose viewer has the email `ana@example.com`
- **WHEN** an agent runs `nergal ctl linear.validate-key --json`
- **THEN** the result SHALL hold `id` and `name` and SHALL NOT contain `ana@example.com`

#### Scenario: Removing a workspace asks

- **GIVEN** agent control is on, free mode is off and a workspace is stored
- **WHEN** an agent runs `nergal ctl linear.remove-workspace org_id=o1`
- **THEN** the dialog SHALL name `linear.remove-workspace` and the keyring SHALL keep the key until the user clicks "Allow"

#### Scenario: Every read result is snake_case

- **WHEN** the test suite runs each read command of this change against a fixture
- **THEN** no key of any result SHALL contain an uppercase letter

#### Scenario: Results are snake_case

- **WHEN** an agent runs `nergal ctl linear.status --json`
- **THEN** the result SHALL hold `key_on_disk` and SHALL NOT hold `keyOnDisk`

#### Scenario: Select teams validates the ids

- **GIVEN** the mirror holds team `t1` and no team `nope`
- **WHEN** an agent runs `nergal ctl linear.select-teams team_ids='["t1","nope"]'`
- **THEN** the error reason SHALL be `invalid_args`, its message SHALL name `nope`, and the stored selection SHALL not change

#### Scenario: A key from stdin

- **WHEN** a user runs `nergal ctl linear.add-workspace --args -` with `{"api_key":"lin_api_example"}` on stdin
- **THEN** the call SHALL carry that `api_key` and the key SHALL appear in no argument of the process

#### Scenario: The dialog names the organization only after Allow

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.add-workspace` and the user clicks "Allow"
- **THEN** the dialog SHALL hold a `Workspace` line that says the organization is known only after Allow, and the activity entry SHALL name the added organization

#### Scenario: Sync does not ask

- **GIVEN** agent control is on, free mode is off and a workspace is active
- **WHEN** an agent runs `nergal ctl linear.sync`
- **THEN** no dialog SHALL show and the sync state SHALL become `syncing`

### Requirement: Linear read commands

The registry SHALL hold the read commands `linear.issues`, `linear.issue`, `linear.projects`, `linear.states`, `linear.cycles` and `linear.closed-out`. A command that names an issue SHALL take it as `issue`, which SHALL accept the Linear identifier (for example `FRI-690`, case-insensitive) or the internal id, and SHALL return `unknown_issue` when the mirror holds neither. The vault commands are the exception: their `issue` is the identifier of a vault note, validated by the vault note reader, and the mirror is not consulted. `linear.issues` SHALL take `{team?, state?, assignee?, query?, include_stale?, limit?}` and SHALL return at most `limit` rows (default 50, maximum 200). `linear.issue` SHALL return the same detail the issue tab shows, with comments cut as the MCP `get_tracker_task` cuts them. Every read command SHALL be non-destructive.

#### Scenario: Read by identifier

- **GIVEN** the mirror holds issue `FRI-690` with the internal id `abc-1`
- **WHEN** an agent runs `nergal ctl linear.issue issue=fri-690 --json`
- **THEN** the result SHALL hold `"id":"abc-1"` and `"identifier":"FRI-690"`

#### Scenario: Unknown issue

- **WHEN** an agent runs `nergal ctl linear.issue issue=FRI-999999`
- **THEN** the error reason SHALL be `unknown_issue`

#### Scenario: List is bounded

- **GIVEN** the mirror holds 300 issues
- **WHEN** an agent runs `nergal ctl linear.issues limit=500`
- **THEN** the error reason SHALL be `invalid_args`, and with `limit=200` the result SHALL hold 200 rows

### Requirement: Linear session binding and prompt commands

The registry SHALL hold `linear.bind`, `linear.unbind`, `linear.pin`, `linear.unpin`, `linear.compose-prompt`, `linear.send-issue`, `linear.reinject` and `linear.spawn-worktree`. `linear.bind`, `linear.unbind`, `linear.pin` and `linear.unpin` take `session_id` and `issue` and SHALL change the session's issue binding or pin list as the Tauri commands do. `linear.compose-prompt` SHALL return the composed block that the UI shows before a send. `linear.send-issue` SHALL deliver that block to a live session and submit it, only when the agent is ready (the rule of `session.send`), and SHALL be destructive when the target runs with bypassed permissions. `linear.reinject` SHALL paste the block without submitting and SHALL be non-destructive; into a session other than the caller's it SHALL apply the readiness rules of `session.send` (`not_ready` when the agent is busy or the user has a draft in its input). `linear.spawn-worktree` SHALL create a worktree session whose first prompt is the composed issue block and SHALL bind the issue to it; it SHALL follow the rules, limits and destructive predicate of `session.create-worktree`. Every composed block SHALL pass through the PTY sanitizer before delivery. The precheck of `linear.send-issue` and `linear.spawn-worktree` SHALL return the resolved issue id and the composed block as the pin, and the executor SHALL deliver that block without resolving or composing again, so the text delivered is the text the dialog showed even when a sync or a teammate changes the issue after the click. A block longer than 16 000 characters SHALL return `invalid_args` with a hint of the command's own, never an error that names `prompt`. Both commands SHALL refresh the open Linear panel on success.

#### Scenario: Send an issue to a ready session

- **GIVEN** session `S1` is live and its agent is ready, and the mirror holds `FRI-690`
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690`
- **THEN** the sanitized block SHALL be pasted into `S1` and submitted once, and the result SHALL hold `"delivered":true`

#### Scenario: Target is busy

- **GIVEN** session `S1` is live and its agent is mid-turn
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Send into a bypassed session asks

- **GIVEN** agent control is on, free mode is off and `S1` runs with the `bypass` preset
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690`
- **THEN** a dialog SHALL show before anything is pasted

#### Scenario: The delivered text is the text the dialog showed

- **GIVEN** agent control is on, free mode is off and `S1` runs with the `bypass` preset
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690` and the description of `FRI-690` changes in the mirror before the user clicks "Allow"
- **THEN** the block pasted into `S1` SHALL hold the description the dialog showed, and the same SHALL hold for the first prompt of `linear.spawn-worktree`

#### Scenario: Reinject into a busy session waits

- **GIVEN** session `S2` is live and its agent is mid-turn
- **WHEN** an agent in session `S1` runs `nergal ctl linear.reinject session_id=S2 issue=FRI-690`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Reinject does not submit

- **GIVEN** session `S1` is live
- **WHEN** an agent runs `nergal ctl linear.reinject session_id=S1 issue=FRI-690`
- **THEN** the block SHALL be pasted into `S1` without an Enter, and no dialog SHALL show

#### Scenario: Spawn a worktree with an issue

- **GIVEN** agent control is on, workspace `W1` is a git repository and the mirror holds `FRI-690`
- **WHEN** an agent runs `nergal ctl linear.spawn-worktree workspace_id=W1 issue=FRI-690`
- **THEN** a worktree session SHALL start in `W1` with the composed block as its first prompt, `FRI-690` SHALL be bound to it, and the result SHALL hold its `session_id`

#### Scenario: Spawn with an escalation input asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.spawn-worktree workspace_id=W1 issue=FRI-690 permission_preset=bypass`
- **THEN** a dialog SHALL show before the worktree is created

### Requirement: Linear field writes

The registry SHALL hold `linear.set-state`, `linear.mark-duplicate`, `linear.set-assignee`, `linear.set-cycle`, `linear.mark-closed-out` and `linear.unmark-closed-out`. `linear.set-state` SHALL take `{issue, state}` where `state` is a workflow state name of the issue's team (case-insensitive) or its id, and SHALL return `unknown_state` when the team has no such non-synthetic state. `linear.set-assignee` SHALL take `{issue, assignee}` where `assignee` is a user id, the word `me`, or `null` to unassign; `me` SHALL resolve to the viewer id and SHALL return `viewer_unknown` when the mirror has none, never unassigning. `linear.set-cycle` SHALL take `{issue, cycle}` with `null` removing the issue from its cycle. `linear.mark-duplicate` SHALL take `{issue, canonical, state}`. These writes SHALL run through the same registry-guarded path as the UI (provisional record before the API call, cleared on failure) and SHALL be non-destructive.

#### Scenario: Set the state by name

- **GIVEN** agent control is on, free mode is off and team `RR` has the state `In Progress`
- **WHEN** an agent runs `nergal ctl linear.set-state issue=FRI-1 state="In Progress"`
- **THEN** no dialog SHALL show and the issue SHALL move to that state through `issueUpdate`

#### Scenario: Unknown state

- **WHEN** an agent runs `nergal ctl linear.set-state issue=FRI-1 state="Nope"`
- **THEN** the error reason SHALL be `unknown_state` and no API call SHALL start

#### Scenario: Assign to me without a viewer

- **GIVEN** the mirror has no viewer id
- **WHEN** an agent runs `nergal ctl linear.set-assignee issue=FRI-1 assignee=me`
- **THEN** the error reason SHALL be `viewer_unknown` and the assignee SHALL NOT change

#### Scenario: Failed write clears the provisional record

- **GIVEN** the Linear API rejects the update
- **WHEN** an agent runs `nergal ctl linear.set-state issue=FRI-1 state="Done"`
- **THEN** the error reason SHALL be `failed` and the registry entry for that issue field SHALL be cleared

### Requirement: Comments and close-out replace the closure token under agent control

`linear.comment` SHALL take `{issue, text}` and `linear.close-out` SHALL take `{session_id?, issue, state?, comment?}`. Both SHALL be destructive with rule `always`, and the confirmation dialog SHALL show the whole text (see "Confirmation shows the whole text"). `session_id` of `linear.close-out` SHALL default to the caller's own session; the command SHALL return `session_required` when there is none, and `session_not_bound` when that session is not bound to the issue, before any dialog. Each SHALL request and spend the closure token inside the one call, with the same validation, sanitizing, write order (state, then comment, then local close-out) and result shape as `linear_request_comment_token`, `linear_request_closure_token` and `linear_execute_gated_write`. No token SHALL appear in the arguments, the result, the log or the dialog. The dialog of both SHALL name the active workspace in a `Workspace` line, and the precheck SHALL return the resolved issue id, the active workspace and, for `linear.close-out`, the resolved state id as the pin: the executor SHALL use that pin and SHALL return `changed` and write nothing when the active workspace is no longer the pinned one. With free mode off the one-click confirmation SHALL replace the human token step: the call SHALL NOT run before the user clicks "Allow". With free mode on the call SHALL run with no dialog. For `linear.comment`, a text that is blank or longer than 10 000 characters SHALL return `invalid_args` before any dialog. For `linear.close-out`, a blank `comment` SHALL mean no comment, as in the human flow (`linear_request_closure_token`), and one longer than 10 000 characters SHALL return `invalid_args`. The Tauri commands and the MCP path SHALL keep requiring a token from the human flow, unchanged. The result SHALL carry the outcome of each half in the serialized shape of `linear_execute_gated_write` (`{"status":"posted","id":...}`, `{"status":"uncertain"}`, `{"status":"failed"}`), and a comment outcome of `uncertain` SHALL be followed by `linear.verify-comment`. The result SHALL include `posted_at`, the exact timestamp the core used when it posted (`verify_comment_landed` matches within 5 seconds), and `comment_sent`, the sanitized text that was actually posted (the sanitizer inserts a zero-width space after `@word`), and `linear.verify-comment` SHALL take that `posted_at` and SHALL compare against the sanitized form of the body it receives, so a comment with a mention is never reported as missing.

#### Scenario: A workspace switch after the dialog is refused

- **GIVEN** agent control is on, free mode is off and workspace `o1` is active
- **WHEN** an agent runs `nergal ctl linear.comment issue=ENG-12 text=ok` and the active workspace becomes `o2` before the user clicks "Allow"
- **THEN** the error reason SHALL be `changed` and nothing SHALL be posted

#### Scenario: A close-out with no key writes nothing

- **GIVEN** no key is usable for the active workspace and the session is bound to `FRI-1`
- **WHEN** an agent runs `nergal ctl linear.close-out issue=FRI-1 comment=done`
- **THEN** the error reason SHALL be `no_linear_key`, the session SHALL stay bound and `FRI-1` SHALL not be marked closed out

#### Scenario: Comment asks with free mode off

- **GIVEN** agent control is on, free mode is off and the mirror holds `FRI-1`
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text=<a 9 000-character comment>`
- **THEN** the `ctl:confirm` payload SHALL hold the command, the issue and all 9 000 characters of the text, and no comment SHALL be posted before the user clicks "Allow"

#### Scenario: Allow posts once

- **GIVEN** the dialog of the previous scenario is open
- **WHEN** the user clicks "Allow"
- **THEN** exactly one comment SHALL be posted, the result SHALL hold `"comment":{"status":"posted"}` and no `token` field, and the activity entry SHALL have confirmation `confirmed`

#### Scenario: Deny posts nothing

- **GIVEN** the dialog is open
- **WHEN** the user clicks "Deny"
- **THEN** the error reason SHALL be `confirmation_denied` and no comment SHALL be posted

#### Scenario: Free mode runs without a dialog

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text="ok"`
- **THEN** no dialog SHALL show, one comment SHALL be posted, and the activity entry SHALL have confirmation `free_mode`

#### Scenario: Close out unbinds and marks

- **GIVEN** session `S1` is bound to `FRI-1`, agent control and free mode are on
- **WHEN** an agent runs `nergal ctl linear.close-out session_id=S1 issue=FRI-1 state=Done comment="Done"`
- **THEN** the state SHALL be written first, the comment second, `S1` SHALL be unbound from `FRI-1`, the pin SHALL be dropped, and `closed_out` SHALL be `true`

#### Scenario: Blank comment never opens a dialog

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text="   "`
- **THEN** the error reason SHALL be `invalid_args` and no dialog SHALL show

#### Scenario: The human path still needs a token

- **WHEN** the frontend calls `linear_execute_gated_write` with a token that no request command issued
- **THEN** the call SHALL fail and write nothing, as before this change

#### Scenario: Uncertain comment can be verified

- **GIVEN** the comment API call timed out and the result holds `"comment":{"status":"uncertain"}`
- **WHEN** an agent runs `nergal ctl linear.verify-comment issue=FRI-1 body="ok" posted_at=<the posted_at of the result>`
- **THEN** the result SHALL hold `landed` as `true` or `false` from a fresh read of the issue comments, and a comment that was posted SHALL verify as `true` with the `posted_at` the post returned

#### Scenario: A mention does not defeat the verify

- **GIVEN** a posted comment `thanks @ana` is stored with a zero-width space after the `@`
- **WHEN** an agent runs `nergal ctl linear.verify-comment issue=FRI-1 body="thanks @ana" posted_at=1765000000`
- **THEN** the result SHALL hold `"landed":true`

#### Scenario: Close-out without a bound session

- **GIVEN** session `S1` is not bound to `FRI-1`
- **WHEN** an agent runs `nergal ctl linear.close-out session_id=S1 issue=FRI-1`
- **THEN** the error reason SHALL be `session_not_bound`, no dialog SHALL show and nothing SHALL be written

#### Scenario: External caller without a session

- **GIVEN** a terminal outside Nergal runs the command
- **WHEN** it runs `nergal ctl linear.close-out issue=FRI-1`
- **THEN** the error reason SHALL be `session_required`

### Requirement: Linear vault notes

The registry SHALL hold `linear.vault-list`, `linear.vault-read` and `linear.vault-write`. `linear.vault-list` SHALL take `{workspace_id}` and return the exported issue notes with, for each, `id`, `project_dir` and `hash`. `linear.vault-read` SHALL take `{workspace_id, project_dir, issue}` and return the note body, `editable` and the current `hash`. `linear.vault-write` SHALL take `{workspace_id, project_dir, issue, body, expected_hash}`, SHALL be destructive with rule `always`, and SHALL replace only the body of the note of a vault issue (not of a live mirror issue). It SHALL return `note_changed` and write nothing when `expected_hash` is not the current hash, and the dialog SHALL show the whole body (see "Confirmation shows the whole text"). Every note path (list, read and write) SHALL pass "Vault file access rules" (`vault::resolve`, in `Read` mode for list and read and in `Write` mode for write) before it is read or written, so a `Projects` folder or a project folder that is a link out of the vault, a protected folder and an agent configuration folder are refused with `path_denied`. `linear.vault-write` SHALL run on the effect thread and SHALL write without following a link in any component of the path (a temporary file in the folder of the note, then `renameat`), so a folder swapped for a link after the check returns `path_denied` and leaves the target untouched; a vault folder behind a link the user chose keeps working because the walk starts at the canonical root. `linear.vault-read` and `linear.vault-list` SHALL open each note through the same no-follow walk, so a folder swapped for a link after the check is refused with `path_denied` (read) or skipped (list).

#### Scenario: Write the body of a vault note

- **GIVEN** agent control is on, free mode is off, the vault holds a note for `FRI-300` that the mirror no longer lists, and `linear.vault-read` returned its hash `h1`
- **WHEN** an agent runs `nergal ctl linear.vault-write workspace_id=W1 project_dir=Alpha issue=FRI-300 body="new text" expected_hash=h1` and the user clicks "Allow"
- **THEN** the note body SHALL hold `new text` and its frontmatter SHALL be unchanged

#### Scenario: A concurrent edit is not overwritten

- **GIVEN** the note changed in Obsidian after the read returned `h1`
- **WHEN** an agent runs the write with `expected_hash=h1`
- **THEN** the error reason SHALL be `note_changed` and the file SHALL keep the Obsidian edit

#### Scenario: Live issues are not writable through the vault

- **GIVEN** the mirror lists `FRI-1` as a live issue
- **WHEN** an agent runs `nergal ctl linear.vault-write workspace_id=W1 project_dir=Alpha issue=FRI-1 body="x" expected_hash=h`
- **THEN** the error reason SHALL be `failed` and no file SHALL change

#### Scenario: A Projects folder that is a link out of the vault

- **GIVEN** `<vault>/Projects` is a link to a folder outside the vault that holds `X/Linear/FRI-9.md`
- **WHEN** an agent runs `linear.vault-list`, `linear.vault-read project_dir=X issue=FRI-9` or `linear.vault-write` on it
- **THEN** each error reason SHALL be `path_denied` and the file SHALL not change

#### Scenario: A folder swapped for a link after the check

- **GIVEN** the check of `linear.vault-write` passed for `Projects/Alpha/Linear/FRI-9.md`
- **WHEN** `Projects/Alpha/Linear` becomes a link to another folder before the write
- **THEN** the error reason SHALL be `path_denied` and no file in the other folder SHALL change

#### Scenario: A project directory that escapes the vault

- **WHEN** an agent runs `nergal ctl linear.vault-read workspace_id=W1 project_dir=../../etc issue=FRI-300`
- **THEN** the error reason SHALL be `path_denied`

### Requirement: Obsidian commands

The registry SHALL hold `obsidian.config-get`, `obsidian.config-set`, `obsidian.uri`, `obsidian.pre-bootstrap`, `obsidian.create-project-note`, `obsidian.templates`, `obsidian.quick-capture`, `obsidian.pin`, `obsidian.unpin`, `obsidian.pins`, `obsidian.read-note`, `obsidian.resolve-note`, `obsidian.reinject-note` and `obsidian.injection-tier`. `obsidian.config-get` SHALL return the resolved config of a workspace and `enabled`. `obsidian.config-set` SHALL take `{workspace_id, config}`, SHALL be destructive with rule `always`, SHALL reject unknown config fields, and SHALL merge: only the fields present in `config` change and every other field, including `default_pinned_note_paths`, keeps its value. The call SHALL check each field it carries by the type of the field, and SHALL check the resulting config again in the executor after the dialog, against the stored row read at that moment (the base of the merge is the stored row, not the config resolved with the global override file; the root used for the checks is the stored `vault_root`, and a call that carries path fields with no stored root and no `vault_root` of its own SHALL return `no_vault`). The result SHALL list in `shadowed_by_override` every saved field that the global override file also sets, because `config-get` returns the override value and the agent would otherwise see no change. `vault_root` is an absolute folder: it SHALL pass "Vault file access rules" as a root. `session_log_path` and `quick_capture_path` are note files: absolute, inside the vault root, extension `.md` after the normalization the app already applies. A relative note or folder path SHALL return `path_denied` naming the field, and every checked note and folder path SHALL be stored as the canonical path that the check returns. When the resulting config has no `vault_root` (the call clears it, or none is stored), a call that carries a path field with a value SHALL return `no_vault` and store nothing. `moc_path` and `templates_path` are folders: absolute, inside the vault root, with no `.md` requirement and no `.obsidian` or `.git` component. `search_subdir` is relative to the vault: no leading `/`, no `..` and no `.obsidian` or `.git` component. Each entry of `default_pinned_note_paths` is a note path, vault-relative or absolute, and SHALL resolve inside the vault with the `.md` rule; each entry SHALL be stored as the canonical path, so a vault-relative entry is stored absolute and a new session pins it. `vault_name` and the two booleans SHALL NOT be checked. A failing field SHALL return `path_denied` naming the field, before the dialog and again before the write. When `vault_root` is in the call, every stored path field SHALL be checked against the new root; otherwise a stored value that the call does not carry SHALL NOT block the call, even when it lies outside the vault. The dialog details SHALL list each path field of the resulting config. `obsidian.uri`, `obsidian.pre-bootstrap`, `obsidian.templates`, `obsidian.pins`, `obsidian.read-note`, `obsidian.resolve-note` and `obsidian.injection-tier` SHALL be non-destructive reads. `obsidian.create-project-note` SHALL take `{workspace_id, target_path}` only and SHALL NOT take `suggested_layout`: it SHALL return `no_vault` when the workspace has no stored config row with a `vault_root`, and SHALL NOT copy a sibling workspace's vault or write any config field. `obsidian.create-project-note` and `obsidian.quick-capture` SHALL write only inside the workspace vault, SHALL never overwrite an existing note, and SHALL be non-destructive. `obsidian.pin`, `obsidian.unpin` and `obsidian.reinject-note` SHALL take `session_id` and a note path, SHALL reject a path outside the session's vault with `path_denied` (a stale pin outside the vault is removed by the user in the pin panel, not by the command), and SHALL be non-destructive. `obsidian.reinject-note` into a session other than the caller's SHALL apply the readiness rules of `session.send`: `not_ready` when the agent is busy or the user has a draft in its input. `obsidian.templates` SHALL list the templates of the workspace and SHALL move the watcher of the open window only when the workspace is the one the window shows. `obsidian.quick-capture` SHALL write the block of the window capture, which ends with the line `#nergal-inbox`, and SHALL open the note without following a symbolic link in any component of the path, so a link placed after the check returns `path_denied` and writes nothing. The command `obsidian_open_uri` stays a human-only action because it opens another application.

#### Scenario: Read the config

- **GIVEN** workspace `W1` has a vault root configured
- **WHEN** an agent runs `nergal ctl obsidian.config-get workspace_id=W1 --json`
- **THEN** the result SHALL hold `enabled` as `true` and the resolved `vault_root`

#### Scenario: Changing the vault root asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl obsidian.config-set workspace_id=W1 --args '{"workspace_id":"W1","config":{"vault_root":"/srv/notes"}}'`
- **THEN** a dialog SHALL list the path fields of the resulting config before it changes

#### Scenario: Config-set merges

- **GIVEN** the workspace config holds a quick-capture path and two default pins inside `/srv/notes`
- **WHEN** an agent sets only `render_wikilinks` to `false`
- **THEN** the quick-capture path and both default pins SHALL be unchanged

#### Scenario: A session log path outside the vault is refused

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `session_log_path` to `/srv/repo/CLAUDE.md`
- **THEN** the error reason SHALL be `path_denied`, no dialog SHALL show and the config SHALL NOT change

#### Scenario: A dot-dot escape is refused

- **WHEN** an agent sets `moc_path` to `/srv/notes/../repo`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Quick capture appends in the vault

- **GIVEN** the workspace has a quick-capture note path inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text="idea"`
- **THEN** the note SHALL end with a new entry holding `idea` and the tag line, and the result SHALL hold the note path

#### Scenario: Project note never overwrites

- **GIVEN** the target note already exists with the body `keep me`
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W1 target_path=Projects/Alpha/index.md`
- **THEN** the note body SHALL still be `keep me` and the result SHALL hold `"created":false`

#### Scenario: Project note never touches the config

- **GIVEN** workspace `W2` has no stored obsidian config and a sibling workspace has a vault
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W2 target_path=Projects/Beta/index.md`
- **THEN** the error reason SHALL be `no_vault` and the stored config of `W2` SHALL NOT exist

#### Scenario: Folder fields accept folders

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `moc_path` to `/srv/notes/MOCs` and `templates_path` to `/srv/notes/Templates`
- **THEN** both SHALL be stored and neither SHALL be refused for lacking `.md`

#### Scenario: A relative search subdir with dot-dot is refused

- **WHEN** an agent sets `search_subdir` to `../repo`
- **THEN** the error reason SHALL be `path_denied` naming `search_subdir`

#### Scenario: A stored value outside the vault does not block an unrelated change

- **GIVEN** the stored `moc_path` lies outside the vault
- **WHEN** an agent sets only `render_wikilinks` to `false`
- **THEN** the call SHALL succeed

#### Scenario: The vault root changes during the dialog

- **GIVEN** the dialog for a `moc_path` change is open and the user then changes `vault_root` in Settings
- **WHEN** the user clicks "Allow"
- **THEN** the executor SHALL check the path against the new root and SHALL return `path_denied` when it is outside

#### Scenario: A null vault root does not unlock the path fields

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `vault_root` to `null` and `session_log_path` to `/srv/repo/CLAUDE.md` in one call
- **THEN** the error reason SHALL be `no_vault` or `path_denied` and the config SHALL NOT change

#### Scenario: A relative note or folder path is refused

- **WHEN** an agent sets `session_log_path` to `proj/log.md`
- **THEN** the error reason SHALL be `path_denied` naming `session_log_path` and the config SHALL NOT change

#### Scenario: Default pins are stored as canonical paths

- **GIVEN** the vault root is `/srv/notes` and `/srv/notes/Projects/Alpha.md` exists
- **WHEN** an agent sets `default_pinned_note_paths` to `["Projects/Alpha.md"]`
- **THEN** the stored list SHALL be `["/srv/notes/Projects/Alpha.md"]`

#### Scenario: A templates read does not move the watcher of another workspace

- **GIVEN** the open window shows the templates of `W2`
- **WHEN** an agent runs `nergal ctl obsidian.templates workspace_id=W1`
- **THEN** the templates of `W1` SHALL be listed and the watcher SHALL NOT change

#### Scenario: A quick capture ends with the inbox tag line

- **GIVEN** the workspace has a quick-capture note path inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text="idea"`
- **THEN** the note SHALL end with the lines `idea`, an empty line and `#nergal-inbox`

#### Scenario: A global override root does not give a workspace a vault

- **GIVEN** workspace `W2` has no stored config row and the global override file sets `vault_root`
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W2 target_path=Projects/Beta/index.md`
- **THEN** the error reason SHALL be `no_vault` and no note SHALL be written

#### Scenario: Unpin refuses a path outside the vault

- **GIVEN** session `S1` has a vault at `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.unpin session_id=S1 path=/srv/outside.md`
- **THEN** the error reason SHALL be `path_denied` and the pin list SHALL NOT change

#### Scenario: Reinjecting into another session with a draft is refused

- **GIVEN** session `S2` has text typed in its input box
- **WHEN** an agent in `S1` runs `nergal ctl obsidian.reinject-note session_id=S2 path=Pinned.md`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Pin outside the vault

- **GIVEN** session `S1` has a vault at `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.pin session_id=S1 path=/etc/hosts`
- **THEN** the error reason SHALL be `path_denied` and the pin list SHALL NOT change

### Requirement: Vault file access rules

Every ctl command that reads or writes a vault file (`obsidian.read-note`, `obsidian.pin`, `obsidian.reinject-note`, `obsidian.create-project-note`, `obsidian.quick-capture`, `linear.vault-read`, `linear.vault-write`) SHALL resolve the target to its canonical path and SHALL require that path to be inside the canonical vault root of the workspace or session. It SHALL require the file extension `.md`, SHALL refuse any path with a `.obsidian` or `.git` component, and SHALL refuse a target, or a vault root, that is inside a protected root of agent file access (the Nergal config and data directories, the IPC directory, and the agent, SSH and config directories of the user), SHALL refuse a canonical root or target whose first component below the user's home directory is a dot-entry (for example `~/.agents`, `~/.codex` or `~/.local`), whatever the root is, and SHALL refuse a vault root that contains a protected root (a vault root of the home directory or `/` is refused for every ctl vault command). The check SHALL be the one of `resolve_confined`, with the `.md` (note files only), `.obsidian` and `.git` rules added, and with FRI-689's refusal of project-local agent config below the vault root (`.claude/`, `.codex/`, `.agents/`, `AGENTS.md`, `CLAUDE.md`, `.mcp.json`). A refusal SHALL return `path_denied` with no read and no write. A symlink inside the vault that points outside SHALL be refused.

#### Scenario: Traversal is refused

- **GIVEN** the vault root is `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/../etc/passwd`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Plugin settings are not notes

- **GIVEN** the vault holds `.obsidian/plugins/x/data.json`
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/.obsidian/plugins/x/data.json`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Symlink out of the vault

- **GIVEN** `/srv/vault/Link.md` is a symlink to a file outside the vault
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/Link.md`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: A dot-directory vault root is refused

- **GIVEN** the vault root of `W1` is `HOMEDIR/.agents`
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text=x` and `obsidian.config-set` with that root
- **THEN** the error reason SHALL be `path_denied` and no file SHALL be written

#### Scenario: Vault root that contains a protected root

- **GIVEN** the vault root of `W1` is the user's home directory and the home directory holds `.claude/x.md`
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=<home>/.claude/x.md`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Vault root inside a protected root

- **GIVEN** the vault root of `W1` is the user's SSH directory
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1` with any note path
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Plain note is readable

- **GIVEN** `/srv/vault/Projects/Alpha.md` exists inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/Projects/Alpha.md`
- **THEN** the result SHALL hold the note body

### Requirement: Scratchpad commands

The registry SHALL hold `scratchpad.path`, `scratchpad.tabs`, `scratchpad.read`, `scratchpad.write`, `scratchpad.create`, `scratchpad.close`, `scratchpad.restore`, `scratchpad.geometry` and `scratchpad.set-geometry`, and one internal frontend row `scratchpad.editors` (`public: false`, not listed by `help`) that returns the tab ids that have a mounted editor. `scratchpad.read` SHALL return the content and its `hash`. `scratchpad.write` SHALL take `{tab_id, content, mode?, expected_hash?}` with `mode` of `append` (default) or `replace`; `replace` SHALL be destructive and `append` SHALL NOT. A call with `expected_hash` that is not the current hash SHALL return `tab_changed` and write nothing. An open editor keeps its own buffer and autosaves it, so a write to a note that has a mounted editor would be overwritten: `scratchpad.write` SHALL ask `scratchpad.editors` first, which returns the tab ids with a mounted editor and the tab ids with unsaved edits. It SHALL return `note_open` for a mounted tab, with the hint to switch to another scratchpad tab or close the scratchpad panel and retry, and `note_dirty` for a tab with unsaved edits, with the hint that the user has unsaved work in it; no hint SHALL suggest closing a tab. Only the answer `frontend_unavailable` makes the check pass, because no editor exists; `frontend_timeout` or any other failure SHALL refuse with `note_open`, because the window is alive and may have the editor mounted. A ctl write SHALL NOT record itself as the editor's own write, so the watcher emits `scratchpad:tab-changed` and `stores/scratchpad.ts` refreshes the clean cached buffer even while the panel is closed; a reopened panel therefore shows the agent's text and the 300 ms autosave never writes the old buffer back. An append whose result would exceed 1 MiB (the limit that hides a note from the panel and from `scratchpad.read`) SHALL return `invalid_args` and write nothing, and so SHALL a replace over that size. `scratchpad.close` SHALL be non-destructive because `scratchpad.restore` undoes it, and SHALL ask `scratchpad.editors` like `scratchpad.write` and return `note_open` (or `note_dirty`) for a note an editor holds, because the editor would autosave the note back. `scratchpad.set-geometry` SHALL accept only the panel ids that have a saved geometry (`scratchpad`, `quick-capture`, `browser-v4`, `linear-issue-detail`, `linear-vault-detail`, `clickup-task-detail`) and SHALL store an opacity of at least 0.3. `scratchpad.cleanup` SHALL NOT be a command: `scratchpad_cleanup_tmps` removes the temporary files of atomic writes and runs at startup, and running it at any time could delete the temporary file of a write in flight; its ledger row is `not_agent_facing`. A `tab_id` that is not a scratchpad tab SHALL return `unknown_tab`. The scratchpad path SHALL stay settable only through `settings.set`. `scratchpad.create`, `scratchpad.close`, `scratchpad.restore` and `scratchpad.set-geometry` SHALL refresh the open panel (see "Mutations refresh the open UI"). The `replace` dialog SHALL show the whole new content (see "Confirmation shows the whole text").

#### Scenario: Append does not ask

- **GIVEN** agent control is on, free mode is off and tab `t1` holds `a`
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** no dialog SHALL show and the tab SHALL hold `ab`

#### Scenario: Replace asks

- **GIVEN** agent control is on, free mode is off and tab `t1` holds `a`
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b mode=replace`
- **THEN** a dialog SHALL show and the tab SHALL keep `a` until the user clicks "Allow"

#### Scenario: A write to an open note is refused

- **GIVEN** tab `t1` has a mounted editor
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the error reason SHALL be `note_open`, the hint SHALL NOT name `tab.close` or `scratchpad.close`, and the file SHALL be unchanged

#### Scenario: A dirty tab is refused

- **GIVEN** tab `t1` has unsaved edits
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the error reason SHALL be `note_dirty` and the file SHALL be unchanged

#### Scenario: Closing a note that an editor shows is refused

- **GIVEN** tab `t1` has a mounted editor
- **WHEN** an agent runs `nergal ctl scratchpad.close tab_id=t1`
- **THEN** the error reason SHALL be `note_open` and the note SHALL stay where it is

#### Scenario: Set-geometry refuses an unknown panel

- **WHEN** an agent runs `nergal ctl scratchpad.set-geometry panel_id=made-up geometry_json={} opacity=0.9`
- **THEN** the error reason SHALL be `invalid_args` and nothing SHALL be stored

#### Scenario: Set-geometry never stores an invisible opacity

- **WHEN** an agent sets `opacity` to `0` for `scratchpad`
- **THEN** the stored and returned opacity SHALL be `0.3`

#### Scenario: A frontend timeout refuses

- **GIVEN** the editors query times out
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the error reason SHALL be `note_open`

#### Scenario: A write to a cached closed tab shows after reopening

- **GIVEN** tab `t1` was opened earlier so its text is cached, and the scratchpad panel is closed
- **WHEN** an agent writes `b` through `scratchpad.write` and the user reopens the panel
- **THEN** the editor SHALL show the new text and no autosave SHALL restore the old text

#### Scenario: A write to a closed note works

- **GIVEN** tab `t1` has no mounted editor and holds `a`
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the tab SHALL hold `ab`

#### Scenario: An append over the size limit is refused

- **GIVEN** tab `t1` holds 1 048 000 bytes
- **WHEN** an agent appends 1 000 bytes
- **THEN** the error reason SHALL be `invalid_args` and the tab SHALL keep its content

#### Scenario: A stale hash is refused

- **GIVEN** `scratchpad.read tab_id=t1` returned hash `h1` and the tab changed since
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b mode=replace expected_hash=h1`
- **THEN** the error reason SHALL be `tab_changed` and the tab SHALL keep its content

#### Scenario: Close and restore

- **GIVEN** tab `t1` exists
- **WHEN** an agent runs `scratchpad.close tab_id=t1` and then `scratchpad.restore tab_id=t1`
- **THEN** no dialog SHALL show and the tab SHALL be listed again with its content

#### Scenario: Unknown tab

- **WHEN** an agent runs `nergal ctl scratchpad.read tab_id=missing`
- **THEN** the error reason SHALL be `unknown_tab`

### Requirement: AI summary commands and API key secrecy

The registry SHALL hold `summary.get`, `summary.set`, `summary.set-project-disabled`, `summary.set-api-key` and `summary.clear-api-key`. `summary.get` SHALL return the backend, command, base URL, model, `has_api_key` and the disabled projects, and SHALL NOT return the key. `summary.set` SHALL take `{backend, agent_command?, api_base_url?, api_model?}`, SHALL merge (a field that is absent keeps its value, so `backend=off` keeps `agent_command`, `api_base_url` and `api_model`), and SHALL be destructive when `backend` is not `off` or when `agent_command` or `api_base_url` is a non-null value, because the call can run a command or send transcripts to an endpoint. `summary.set-project-disabled` SHALL have rule `depends`: it SHALL be destructive when `disabled` is `false`, because that opts a project back in to sending transcripts. `summary.set-api-key` SHALL take `api_key`, SHALL be destructive with rule `always`, and SHALL store the key in the keyring only. `summary.clear-api-key` SHALL be non-destructive. The key SHALL never be written to the config file, the activity log, a dialog, a result, or `settings.get`. A value of the wrong type in `summary.set` or `summary.set-project-disabled` (a number for `agent_command`, `api_base_url` or `api_model`, a text for `disabled`) SHALL return `invalid_args` before any dialog.

#### Scenario: The key never leaves the keyring

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `nergal ctl summary.set-api-key api_key=sk-example-123` and then `nergal ctl settings.get --json` and `nergal ctl activity.list --json`
- **THEN** none of the outputs SHALL contain `sk-example-123`, and the config file SHALL NOT contain it

#### Scenario: Get reports only presence

- **GIVEN** a key is stored
- **WHEN** an agent runs `nergal ctl summary.get --json`
- **THEN** the result SHALL hold `"has_api_key":true` and no key field

#### Scenario: Turning summaries on asks

- **GIVEN** agent control is on, free mode is off and the backend is `off`
- **WHEN** an agent runs `nergal ctl summary.set backend=agent_cli`
- **THEN** a dialog SHALL show before the backend changes

#### Scenario: Turning summaries off does not ask

- **GIVEN** the backend is `agent_cli`
- **WHEN** an agent runs `nergal ctl summary.set backend=off`
- **THEN** no dialog SHALL show and the backend SHALL be `off`

#### Scenario: Turning summaries off keeps the rest

- **GIVEN** the backend is `agent_cli` with `agent_command` `sumcmd`
- **WHEN** an agent runs `nergal ctl summary.set backend=off`
- **THEN** `summary.agent_command` SHALL still be `sumcmd`

#### Scenario: Opting a project back in asks

- **GIVEN** agent control is on, free mode is off and `/work/app` is disabled
- **WHEN** an agent runs `nergal ctl summary.set-project-disabled project_path=/work/app disabled=false`
- **THEN** a dialog SHALL show and the project SHALL stay disabled until the user clicks "Allow"

#### Scenario: Project opt-out canonicalizes the path

- **GIVEN** the project `/work/app` has a symlink `/work/link` to it
- **WHEN** an agent runs `nergal ctl summary.set-project-disabled project_path=/work/link disabled=true`
- **THEN** `disabled_projects` SHALL hold the canonical path `/work/app`

### Requirement: Agent commands

The registry SHALL hold `agent.list`, `agent.rescan`, `agent.resolve`, `agent.overrides` and `agent.override-set`. `agent.list` SHALL return the registered agents with detection status, capabilities and permission presets. `agent.resolve` SHALL take `{project_path}` and return the agent id by the priority `agent_overrides[project] > default_agent > claude-code`, through the resolver the session launcher uses, so it never reports an id that cannot start (a stale or malformed `default_agent` falls through to `claude-code`). `agent.override-set` SHALL take `{project_path, agent}` with `agent` of `null` to remove the override, SHALL return `path_not_absolute` for a relative `project_path` before it changes anything, and SHALL return `unknown_agent` for an id that no adapter registers. `agent.rescan` SHALL run the same rescan as the Settings button. The key `default_agent` SHALL reject an unregistered id with `invalid_args`, through the existing default-agent check of `settings.set`. These commands SHALL be non-destructive.

#### Scenario: Override a project

- **GIVEN** agent control is on and `codex` is a registered agent
- **WHEN** an agent runs `nergal ctl agent.override-set project_path=/work/app agent=codex` and then `nergal ctl agent.resolve project_path=/work/app`
- **THEN** the second result SHALL hold `"agent":"codex"`

#### Scenario: Unknown agent

- **WHEN** an agent runs `nergal ctl agent.override-set project_path=/work/app agent=nope`
- **THEN** the error reason SHALL be `unknown_agent` and `agent_overrides` SHALL NOT change

#### Scenario: A malformed default agent resolves to the launcher's agent

- **GIVEN** `default_agent` holds `Claude-Code`, which is not a valid agent id
- **WHEN** an agent runs `nergal ctl agent.resolve project_path=/work/app`
- **THEN** the result SHALL hold `"agent":"claude-code"`

#### Scenario: A relative project path is refused

- **WHEN** an agent runs `nergal ctl agent.override-set project_path=app agent=codex`
- **THEN** the error reason SHALL be `path_not_absolute` and `agent_overrides` SHALL NOT change

#### Scenario: Default agent is validated

- **WHEN** an agent runs `nergal ctl settings.set key=default_agent value='"nope"'`
- **THEN** the error reason SHALL be `invalid_args` and `default_agent` SHALL NOT change

#### Scenario: Remove an override

- **GIVEN** `/work/app` has an override
- **WHEN** an agent runs `nergal ctl agent.override-set project_path=/work/app agent=null`
- **THEN** `agent.overrides` SHALL no longer list `/work/app`

### Requirement: Hook setup commands

The registry SHALL hold `hooks.status`, `hooks.setup` and `hooks.setup-codex`. `hooks.status` SHALL return the Claude Code and Codex hook status and SHALL be non-destructive. `hooks.setup` and `hooks.setup-codex` SHALL be destructive with rule `always`, because they rewrite the settings file of another program with commands that run on every event. Each SHALL run the logic of `setup_hooks` and `setup_codex_hooks`.

#### Scenario: Setup asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl hooks.setup`
- **THEN** a dialog SHALL show and the Claude Code settings file SHALL stay unchanged until the user clicks "Allow"

#### Scenario: Status does not ask

- **WHEN** an agent runs `nergal ctl hooks.status --json`
- **THEN** no dialog SHALL show and the result SHALL hold the keys `claude` and `codex`

### Requirement: Updater, diagnostics and provider status commands

The registry SHALL hold `updater.check`, `updater.release-notes`, `updater.download`, `updater.downloaded`, `system.health`, `system.diagnostics` and `provider.status`. `updater.download` SHALL take `{asset}`, the name of an asset from the last `updater.check` result, SHALL NOT accept a URL, SHALL be destructive with rule `always`, SHALL return `unknown_asset` for a name that result does not hold, and SHALL pin the `{name, url, size}` of the asset the dialog showed and return `target_changed` without downloading when a later `updater.check` replaced it before the executor ran. `updater.check`, `updater.release-notes`, `updater.downloaded`, `system.health`, `system.diagnostics` and `provider.status` SHALL be non-destructive reads. `system.diagnostics` SHALL return the same bundle as the Settings button with the user's home directory replaced by `~` and secrets masked in every shape: `name=value`, `name: value`, a name without separator (`apikey=`, `accesstoken=`), JSON `"name":"value"` with plain or escaped quotes, a quoted value with spaces masked whole, `Authorization` headers quoted or not with the scheme word kept and the credential masked (`Bearer`, `Basic`, `token`), a bare `bearer <token>`, and bare `lin_api_`, `sk-`, `ghp_` and `github_pat_` tokens. It SHALL read only the last 262144 bytes of the log, so a very large log cannot exhaust memory. `provider.status` SHALL take `{provider}` of `claude` or `openai`, and SHALL return `unknown_provider` for another value. Installing an update, revealing a download and opening the log file SHALL stay human-only.

#### Scenario: Download needs a checked asset

- **GIVEN** no `updater.check` ran in this app session
- **WHEN** an agent runs `nergal ctl updater.download asset=Nergal_0.6.0_amd64.deb`
- **THEN** the error reason SHALL be `unknown_asset` and nothing SHALL download

#### Scenario: Download asks

- **GIVEN** agent control is on, free mode is off and `updater.check` listed `Nergal_0.6.0_amd64.deb`
- **WHEN** an agent runs `nergal ctl updater.download asset=Nergal_0.6.0_amd64.deb`
- **THEN** a dialog SHALL show before any byte downloads

#### Scenario: Download over MCP reaches the dialog

- **GIVEN** the MCP call budget is 120 seconds, free mode is off, `updater.check` listed the asset and the scripted download takes longer than the budget left after Allow
- **WHEN** an agent calls `updater.download` through the MCP `ctl` tool
- **THEN** the dialog SHALL open, and after Allow the answer SHALL be `still_running` while the download finishes in the background; with a download that ends inside the budget the answer SHALL be the result

#### Scenario: Diagnostics hide the home directory

- **GIVEN** the log tail holds the line `opened HOMEDIR/work`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL contain `~/work` and SHALL NOT contain the home directory path

#### Scenario: Diagnostics mask secrets

- **GIVEN** the log tail holds the line `auth token=abc123 ok`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL contain `token=***` and SHALL NOT contain `abc123`

#### Scenario: Diagnostics mask the other shapes

- **GIVEN** the log tail holds `token: abc123`, `{"api_key":"abc123"}`, `Authorization: Bearer abc123` and a bare `ghp_abc123def`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL NOT contain `abc123` or `ghp_abc123def`

#### Scenario: Diagnostics mask quoted and scheme forms

- **GIVEN** the log tail holds `{"Authorization":"Bearer abc123"}`, `Authorization: token abc123`, `password: "two words"` and `\"api_key\":\"abc123\"`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL NOT contain `abc123`, `two` or `words`, and SHALL contain `Authorization: token ***`

#### Scenario: Diagnostics read only the tail of a large log

- **GIVEN** the log holds 1 000 000 bytes
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** at most the last 262144 bytes of the log SHALL be read and the first line of that window, which the cap may have cut, SHALL be dropped

#### Scenario: A replaced asset is not downloaded

- **GIVEN** the dialog of `updater.download` showed an asset and a later `updater.check` replaced the asset list before the user clicked "Allow"
- **WHEN** the user clicks "Allow"
- **THEN** the error reason SHALL be `target_changed` and nothing SHALL download

#### Scenario: Unknown provider

- **WHEN** an agent runs `nergal ctl provider.status provider=nope`
- **THEN** the error reason SHALL be `unknown_provider`

### Requirement: An agent can restart Nergal

The registry SHALL hold `app.restart`, which takes no arguments and restarts Nergal through the same restart path as the "Relaunch" button of the updater (Tauri `request_restart`). Its rule SHALL be `always`. Its dialog SHALL show the line `Live sessions: <n>`, the number of sessions with a live agent terminal, and the line `Effect: every live session terminal ends and the agents in it stop`. After "Allow" (or with free mode on, without a dialog) the command SHALL return `ok` with `{"restarting": true}`, SHALL write its activity row like any other call, and SHALL then ask the frontend to save its pending session deletes and its layout. It SHALL start the restart when the frontend reports that it saved them, but not earlier than 1 second after it returns (so the activity row is stored and the result reaches the caller before the process exits) and not later than 6 seconds after it returns; the caller's connection then closes. Before the process exits, a restart SHALL run the same shutdown cleanup as closing the window (stop the docker compose projects of the workspaces and live sessions, stop the shell process trees, queue the close markers), and that cleanup SHALL run once per process, also when a window close follows. The updater's "Relaunch" button SHALL save the pending session deletes and the layout before it restarts, and its restart SHALL run the same cleanup. Without the app (headless) it SHALL return `failed` and SHALL NOT restart.

#### Scenario: Restart asks and Deny keeps the app running

- **GIVEN** agent control is on, free mode is off, and two sessions have a live agent terminal
- **WHEN** an agent runs `nergal ctl app.restart` and the user clicks "Deny"
- **THEN** the dialog SHALL show `Live sessions: 2` and the effect line, the error reason SHALL be `confirmation_denied`, and no restart SHALL be requested

#### Scenario: Allow restarts after the result

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl app.restart` and the user clicks "Allow"
- **THEN** the result SHALL be `{"restarting": true}`, the activity log SHALL hold an `app.restart` row with outcome `ok`, and one restart SHALL be requested

#### Scenario: Free mode restarts without a dialog

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `nergal ctl app.restart`
- **THEN** no dialog SHALL appear and one restart SHALL be requested

#### Scenario: Restart runs the window-close cleanup once

- **GIVEN** two sessions have a live agent terminal and a restart was requested
- **WHEN** the exit request arrives and then a window close event arrives
- **THEN** the docker compose stop SHALL run once with the directories of both sessions and of every workspace, the shell process trees SHALL be stopped once, and the close markers SHALL be queued once

#### Scenario: Silent frontend does not hold the restart

- **GIVEN** agent control is on, free mode is on, and the frontend never reports that it saved
- **WHEN** an agent runs `nergal ctl app.restart`
- **THEN** one restart SHALL be requested 6 seconds after the result, and none before

#### Scenario: Restart waits for a pending session delete

- **GIVEN** a session was deleted 2 seconds ago and its Undo toast is still open
- **WHEN** the frontend receives the restart notice of `app.restart`
- **THEN** the frontend SHALL finish that delete and then report that it saved, and the restart SHALL not be requested before that report unless 6 seconds passed

#### Scenario: Relaunch button saves pending deletes first

- **GIVEN** an update is installed, and a session was deleted 2 seconds ago with its Undo toast still open
- **WHEN** the user clicks "Relaunch"
- **THEN** the delete SHALL be finished before the relaunch is called

### Requirement: Remaining browser panel commands

The registry SHALL hold `browser.validate-url`, `browser.ports`, `browser.port-info` and `browser.kill-port`. `browser.validate-url` SHALL return the normalized URL for `http`, `https` and `about:blank` and SHALL return `invalid_url` for any other scheme. `browser.ports` SHALL list the listening user ports except the port that serves the app frontend in a dev build, which `browser.port-info` SHALL answer with `port_not_found` and `browser.kill-port` SHALL refuse with `port_protected`. `browser.port-info` SHALL return the owner of a port. `browser.kill-port` SHALL take `{port}`, SHALL be destructive with rule `always`, and SHALL return `port_protected` for a port owned by the Nergal process or by the process tree of the caller, and `port_not_found` when nothing listens. Its precheck SHALL resolve the owner (the pid with its process start time, or the container) and pin it; the dialog details SHALL show the process label, project, pid or container and port. After "Allow" the owner SHALL be resolved again and the call SHALL return `target_changed` and signal nothing when the pid or start time differs or the owner became protected. The agent's control of the page itself belongs to the browser access tools and the command `browser.access-set`, and this change SHALL NOT add a second path to it.

#### Scenario: The app dev port is hidden

- **GIVEN** a dev build whose frontend is served on a known port
- **WHEN** an agent runs `nergal ctl browser.ports` and `nergal ctl browser.port-info port=<that port>`
- **THEN** the list SHALL omit that port and `browser.port-info` SHALL return `port_not_found`

#### Scenario: Kill refuses the app dev port

- **GIVEN** a dev build whose frontend is served on a known port
- **WHEN** an agent runs `nergal ctl browser.kill-port port=<that port>`
- **THEN** the error reason SHALL be `port_protected` and no signal SHALL be sent

#### Scenario: Reject a script scheme

- **WHEN** an agent runs `nergal ctl browser.validate-url url="javascript:alert(1)"`
- **THEN** the error reason SHALL be `invalid_url`

#### Scenario: Kill a dev server

- **GIVEN** agent control is on, free mode is off and a dev server listens on port 5173
- **WHEN** an agent runs `nergal ctl browser.kill-port port=5173` and the user clicks "Allow"
- **THEN** the owning process SHALL receive SIGTERM and the result SHALL hold the port

#### Scenario: Kill asks first

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl browser.kill-port port=5173`
- **THEN** the process SHALL keep running until the user clicks "Allow"

#### Scenario: Nergal's own listener is protected

- **GIVEN** the Nergal process owns a listening port
- **WHEN** an agent runs `nergal ctl browser.kill-port port=<that port>`
- **THEN** the error reason SHALL be `port_protected` and no signal SHALL be sent

#### Scenario: Nothing listens

- **WHEN** an agent runs `nergal ctl browser.kill-port port=59999` and nothing listens there
- **THEN** the error reason SHALL be `port_not_found`

### Requirement: Cross-session history commands

The registry SHALL hold `crosssession.threads`, `crosssession.thread-messages`, `crosssession.conversations`, `crosssession.conversation-messages`, `crosssession.mark-seen`, `crosssession.unread-counts`, `crosssession.live-sessions`, `crosssession.clear` and `crosssession.send`. The read commands SHALL return the same data as the history panel, for all sessions, and SHALL be non-destructive. `crosssession.mark-seen` SHALL take a `thread_id` or `participants`, SHALL mark the thread human-seen, and SHALL NOT change `agent_consumed_at`. `crosssession.clear` SHALL take `{conversations}` and SHALL be destructive with rule `always`. `crosssession.send` SHALL take `{to, text, thread_id?}`, SHALL send as the caller's own session through the logic of the MCP tool `send_to_session` with every rule of that tool, SHALL return `no_session` for a caller that has no session, and SHALL return `cross_session_disabled` when `cross_session.enabled` is off. Of the results of `send_to_session_with`, the statuses `cross_session_disabled`, `empty_message`, `self_send`, `inactive_target`, `thread_not_found`, `not_a_participant` and `hop_limit_reached` SHALL become a `CtlError` with that reason and the hint, and only a delivery and `duplicate_suppressed` SHALL be returned as a success result carrying its `status`. A target that runs with bypassed permissions SHALL NOT make `crosssession.send` ask the user, unlike `session.send` and `linear.send-issue`: cross-session messaging has its own switch (`cross_session.enabled`) and a hop cap on every thread, and `send_to_session` already refuses a target that is not idle. The dedicated MCP tools `list_threads` and `read_messages` SHALL stay scoped to the caller's own threads and no dedicated MCP tool SHALL clear history; the generic MCP `ctl` tool runs these commands through the same ctl dialog as the CLI.

#### Scenario: Read all conversations

- **GIVEN** sessions `A` and `B` exchanged a thread and `C` has its own thread
- **WHEN** an agent in session `A` runs `nergal ctl crosssession.conversations --json`
- **THEN** the result SHALL list the `A`-`B` conversation and the `C` conversation

#### Scenario: MCP stays scoped

- **GIVEN** the same threads
- **WHEN** the agent of session `A` calls the MCP tool `list_threads`
- **THEN** the result SHALL list only threads that include `A`

#### Scenario: Mark seen leaves the agent delivery alone

- **GIVEN** a thread has an undelivered message for session `B`
- **WHEN** an agent runs `nergal ctl crosssession.mark-seen thread_id=T1`
- **THEN** the human-unread count of `T1` SHALL be `0` and the message SHALL still be undelivered to `B`

#### Scenario: Clear asks

- **GIVEN** agent control is on, free mode is off and a conversation exists
- **WHEN** an agent runs `nergal ctl crosssession.clear --args '{"conversations":[["A","B"]]}'`
- **THEN** a dialog SHALL show and the history SHALL stay until the user clicks "Allow"

#### Scenario: External caller cannot send

- **GIVEN** a terminal outside Nergal runs the command
- **WHEN** it runs `nergal ctl crosssession.send to=B text=hi`
- **THEN** the error reason SHALL be `no_session`

#### Scenario: Send respects the switch

- **GIVEN** `cross_session.enabled` is `false`
- **WHEN** an agent in session `A` runs `nergal ctl crosssession.send to=B text=hi`
- **THEN** the error reason SHALL be `cross_session_disabled`

### Requirement: Keymap commands

The registry SHALL hold `keymap.list`, `keymap.set`, `keymap.reset` and `keymap.reset-all`, executed by the frontend. `keymap.list` SHALL return, for every shortcut action, `{id, label, default_keys, keys, locked, overridden}`. `keymap.set` SHALL take `{action, keys}` and SHALL apply the validator of the Settings keymap editor: it SHALL return `unknown_shortcut` for an id that is not in the registry, `keymap_locked` for a locked action, `keymap_invalid` for keys that do not parse or break the plain-combo and leader-continuation rules, `keymap_reserved` for an OS-reserved combo, and `keymap_collision` when another action already uses the keys. A `keymap_collision` message SHALL name the conflicting action id. A valid call SHALL save only `keymap_overrides`, the stored value SHALL be the canonical keys string produced by a new `canonicalKeys(keys)` helper in `keymap.ts` (parse with `parseKeys`, re-emit in the modifier order and key token of `eventToKeys`, chords included), and bindings SHALL be compared through `comboSignature`, whose value is never stored, so `alt+ctrl+g` and `ctrl+alt+g` are the same binding, and a binding equal to the action's default under that comparison SHALL remove the override instead of storing it. The locked check SHALL live in the handler, since the editor validator does not know it. The shared validator SHALL keep returning `{ok:true}` for a valid combo, so the existing editor and its tests are unchanged. A protected action SHALL be an action that has a rule other than `never` in the `ui.action` table (push, merge, clear completed tasks, close and the like) or `browser-agent-stop`, the stop shortcut of the browser agent. `keymap.set` and `keymap.reset` SHALL be destructive with rule `depends` when the target action is protected, because an agent could otherwise move that action onto keys the user presses by habit, or return it to a default the user has since given to another action; rebinding or resetting any other action SHALL stay without a dialog. The dialog SHALL name the action (and the new keys for `keymap.set`). `keymap.reset` SHALL remove one override. `keymap.reset-all` SHALL be destructive with rule `always`, so it asks whenever a protected action has an override.

#### Scenario: Collision names the other action

- **GIVEN** the action `focus-worktree-gate` uses `leader g`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-files keys="leader g"`
- **THEN** the error reason SHALL be `keymap_collision`, the message SHALL contain `focus-worktree-gate`, and `keymap_overrides` SHALL NOT change

#### Scenario: Valid override saves

- **GIVEN** no action uses `ctrl+alt+y`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+y`
- **THEN** `keymap_overrides` SHALL hold `open-git` as `ctrl+alt+y` and the resolved shortcut SHALL use it at once

#### Scenario: Rebinding a guarded action asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=push-session keys=ctrl+alt+y`
- **THEN** a dialog SHALL show naming `push-session` and `ctrl+alt+y`, and `keymap_overrides` SHALL NOT change until the user clicks "Allow"

#### Scenario: Rebinding browser-agent-stop asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=browser-agent-stop keys=ctrl+alt+y`
- **THEN** a dialog SHALL show naming `browser-agent-stop` and `ctrl+alt+y`, and `keymap_overrides` SHALL NOT change until the user clicks "Allow"

#### Scenario: Rebinding a harmless action does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+y`
- **THEN** no dialog SHALL show and `keymap_overrides` SHALL hold `open-git` as `ctrl+alt+y`

#### Scenario: Locked action

- **WHEN** an agent runs `nergal ctl keymap.set action=command-palette keys=ctrl+alt+y`
- **THEN** the error reason SHALL be `keymap_locked`

#### Scenario: Reserved combo

- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+t`
- **THEN** the error reason SHALL be `keymap_reserved`

#### Scenario: Unknown action

- **WHEN** an agent runs `nergal ctl keymap.set action=nope keys=ctrl+alt+y`
- **THEN** the error reason SHALL be `unknown_shortcut`

#### Scenario: Setting the default removes the override

- **GIVEN** `open-git` has an override and its default is `ctrl+shift+g`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+shift+g`
- **THEN** `keymap_overrides` SHALL NOT hold `open-git`

#### Scenario: A non-canonical binding is stored canonically

- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=alt+ctrl+y`
- **THEN** `keymap_overrides` SHALL hold `open-git` as the canonical form of that combo

#### Scenario: A non-canonical default still removes the override

- **GIVEN** the default of `open-git` is `ctrl+shift+g` and an override exists
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=Shift+Ctrl+G`
- **THEN** `keymap_overrides` SHALL NOT hold `open-git`

#### Scenario: Reset of a harmless action does not ask

- **GIVEN** agent control is on, free mode is off and `open-git` has an override
- **WHEN** an agent runs `nergal ctl keymap.reset action=open-git`
- **THEN** the override SHALL be gone and no dialog SHALL show

#### Scenario: Reset of a protected action asks

- **GIVEN** agent control is on, free mode is off and `push-session` has an override
- **WHEN** an agent runs `nergal ctl keymap.reset action=push-session`
- **THEN** a dialog SHALL show and the override SHALL stay until the user clicks "Allow"

#### Scenario: Reset all asks

- **GIVEN** agent control is on, free mode is off and two overrides exist
- **WHEN** an agent runs `nergal ctl keymap.reset-all`
- **THEN** a dialog SHALL show and both overrides SHALL stay until the user clicks "Allow"

### Requirement: Custom theme commands

The registry SHALL hold `theme.custom-create`, `theme.custom-update` and `theme.custom-delete`, executed by the frontend. `theme.custom-create` SHALL take `{base_id, label?, primary?, fonts?}` and SHALL return the new custom theme with its generated id. `base_id` SHALL be a built-in theme id and `primary` SHALL be a `#rrggbb` color. `fonts` SHALL name curated font option ids (`interface`, `terminal`, `markdown`) of the custom-theme editor, and SHALL NOT accept a raw font stack. `theme.custom-update` SHALL change only the given fields of an existing custom theme. `theme.custom-delete` SHALL be destructive with rule `always`; deleting the active theme SHALL fall back to its base theme as the Appearance editor does. Failures SHALL return `unknown_theme`, `invalid_args` or `unknown_font`.

#### Scenario: Create from a built-in

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl theme.custom-create base_id=v1-dark primary="#22d3ee"`
- **THEN** `custom_themes` SHALL hold one theme with that base and color, and `theme.list` SHALL list it with `custom` as `true`

#### Scenario: Bad color

- **WHEN** an agent runs `nergal ctl theme.custom-create base_id=v1-dark primary="red; x"`
- **THEN** the error reason SHALL be `invalid_args` and `custom_themes` SHALL NOT change

#### Scenario: Raw font stack is refused

- **WHEN** an agent runs `nergal ctl theme.custom-create base_id=v1-dark --args '{"base_id":"v1-dark","fonts":{"interface":"x}body{display:none"}}'`
- **THEN** the error reason SHALL be `unknown_font`

#### Scenario: Delete the active custom theme

- **GIVEN** agent control and free mode are on and the active theme is the custom theme `c1` based on `v1-dark`
- **WHEN** an agent runs `nergal ctl theme.custom-delete id=c1`
- **THEN** `custom_themes` SHALL NOT hold `c1` and `theme_mode` SHALL be `v1-dark`

#### Scenario: Delete asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl theme.custom-delete id=c1`
- **THEN** a dialog SHALL show and `c1` SHALL stay until the user clicks "Allow"

### Requirement: Notification history commands

The registry SHALL hold `notification.history` and `notification.clear`, executed by the frontend. `notification.history` SHALL return the in-memory toast history, newest first, at most `limit` entries (default 50, maximum 100). `notification.clear` SHALL empty it. Neither SHALL be destructive, because the history is a passive in-memory log. The notification level SHALL stay settable through `settings.set key=notification_level`.

#### Scenario: Read the history

- **GIVEN** the history holds three toasts
- **WHEN** an agent runs `nergal ctl notification.history limit=2 --json`
- **THEN** the result SHALL hold the two newest entries with `message`, `type` and `ts`

#### Scenario: Clear

- **GIVEN** the history holds three toasts
- **WHEN** an agent runs `nergal ctl notification.clear`
- **THEN** no dialog SHALL show and the next `notification.history` SHALL return no entries

### Requirement: Session cost and worktree status commands

The registry SHALL hold `session.cost` and `session.worktree-status`. `session.cost` SHALL take `{session_id?}` and SHALL read the transcript that the database records for that session; it SHALL NOT accept a transcript path. `session.worktree-status` SHALL return `{dirty, commits_ahead}` for the session's worktree as `check_session_has_commits` does. Both SHALL be non-destructive reads. A session id that is not in the database SHALL return `unknown_session`.

#### Scenario: Cost by session

- **GIVEN** session `S1` has a recorded transcript with a known cost
- **WHEN** an agent runs `nergal ctl session.cost session_id=S1 --json`
- **THEN** the result SHALL hold the cost summary of that transcript

#### Scenario: No path argument

- **WHEN** an agent runs `nergal ctl session.cost --args '{"transcript_path":"/etc/passwd"}'`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Worktree status

- **GIVEN** session `S1` has a worktree with one uncommitted file and no commit ahead
- **WHEN** an agent runs `nergal ctl session.worktree-status session_id=S1 --json`
- **THEN** the result SHALL hold `"dirty":true` and `"commits_ahead":false`

### Requirement: Secrets are masked in dialogs, logs and results

In the confirmation dialog, the dialog argument masking SHALL reuse the exemption of `args_summary`: the `key` argument of `settings.get` and `settings.set` names a setting and SHALL stay visible, and `value` of `settings.set` SHALL be masked only when the named setting looks secret. An argument whose name has the segment `key`, `token`, `secret` or `password` SHALL be masked as `***` in the confirmation dialog, in the activity log and in the `args_summary` of every call, except the `key` argument of `settings.get` and `settings.set`, which names a setting. `settings.set` SHALL mask `value` when the setting name has such a segment. `settings.get` and `settings.list` SHALL mask the value of any config leaf whose name has such a segment. No command result SHALL include a credential read from the keyring. The masking SHALL walk arrays and nested objects of the arguments. The keys of a config map whose keys are user data (`agent_overrides`, whose keys are project paths, and `keymap_overrides`) SHALL NOT be tested against the segment rule, so a project folder named `api-key-service` keeps its agent visible. A test over the default config SHALL fail when a config field name has such a segment, so adding one forces a decision.

#### Scenario: A settings.set dialog shows which setting changes

- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/tmp/x`
- **THEN** the dialog payload SHALL show `key` as `claude_binary` and `value` as `/tmp/x`, and for a secret-named setting the `key` SHALL stay visible and only `value` SHALL be `***`

#### Scenario: Dialog masks the key

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl summary.set-api-key api_key=sk-example-123`
- **THEN** the `ctl:confirm` event payload SHALL NOT contain `sk-example-123`

#### Scenario: A config field with a secret name is masked

- **GIVEN** the config gains a field named `webhook_secret` with the value `s3cr3t`
- **WHEN** an agent runs `nergal ctl settings.get --json`
- **THEN** the value of `webhook_secret` SHALL be `***`

#### Scenario: A secret inside an array argument is masked

- **WHEN** an agent runs a command whose argument is `[{"api_key": "sk-leak"}]`
- **THEN** the `ctl:confirm` payload SHALL NOT contain `sk-leak`

#### Scenario: A project path is not a secret name

- **GIVEN** `agent_overrides` holds `/work/api-key-service` as `codex`
- **WHEN** an agent runs `nergal ctl settings.get`
- **THEN** the value of that override SHALL be `codex`

#### Scenario: Default config has no secret-looking leaf

- **WHEN** the test suite serializes `Config::default()`
- **THEN** no leaf name SHALL have a segment `key`, `token`, `secret` or `password`

### Requirement: Execution is bounded and a started effect finishes

Every command of this change SHALL declare an execution allowance: 20 seconds for a local read or write, 30 seconds for a single network call, 60 seconds for `linear.close-out`, `linear.spawn-worktree` and `linear.send-issue` (its core is `session.send`, which waits for the target to settle), and 30 seconds for `updater.download`, which relies on `still_running` and finishes in the background. A blocking call (keyring, network, subprocess, `/proc` scan, file scan) SHALL run on the Local or Network pool of the blocking helpers, and so SHALL every precheck. The MCP path SHALL answer `still_running` when the allowance outlives the call budget and `confirmation_expired` when the confirmation wait ran out, and SHALL leave the started effect running. The caller's departure SHALL be logged as `cancelled` only while a confirmation dialog is open, and a command SHALL NOT report an effect as failed because its caller left.

#### Scenario: Caller leaves during a network write

- **GIVEN** `linear.set-state` has sent its API request through `execute_with_peer`
- **WHEN** the caller's cancellation token fires
- **THEN** the request SHALL finish, the provisional record SHALL be settled by the result, and the activity entry SHALL hold the real outcome

#### Scenario: Slow keyring does not block the loop

- **GIVEN** the keyring call takes 3 seconds
- **WHEN** an agent runs `nergal ctl summary.set-api-key api_key=sk-example-123` and another caller runs `nergal ctl help`
- **THEN** `help` SHALL answer before the keyring call returns

#### Scenario: A long close-out over MCP

- **GIVEN** `linear.close-out` takes longer than the MCP call budget
- **WHEN** an agent calls it through the MCP `ctl` tool
- **THEN** the answer SHALL be `still_running` and the close-out SHALL finish and settle its record

#### Scenario: An unanswered dialog over MCP

- **GIVEN** free mode is off and nobody clicks the dialog
- **WHEN** an agent calls `linear.comment` through the MCP `ctl` tool
- **THEN** the answer SHALL be `confirmation_expired` and nothing SHALL be posted

### Requirement: Confirmation shows the whole text

For `linear.comment`, the comment of `linear.close-out`, the body of `linear.vault-write` and the content of `scratchpad.write` with `mode=replace`, the confirmation SHALL carry the whole text in one `details` line marked as a block, escaped with `redact::visible_multiline`, a variant of `redact::visible` that keeps `\n` and `\t` as real characters and shows bidi, zero-width, every other control character (`\r` included), the whole Unicode `Cf` category and every default-ignorable code point (tag characters U+E0000 to U+E0FFF, U+2060 to U+206F, variation selectors, U+00AD, U+180E, U+3164, U+115F, U+1160) as `\u{...}` escapes, and not cut at the 200 and 1500 character limits. The webview dialog SHALL render that block line in a scrollable block with strict whitespace (`pre-wrap break-all`), as it does every block detail line, and the same argument SHALL appear in `args_pretty` only as a placeholder naming its length, never a second, cut copy. Secret masking SHALL be applied per command to the dialog arguments, and the one-argument `confirm_args` SHALL keep its behavior. A text longer than 20 000 characters SHALL return `invalid_args` before the dialog, in free mode as well, because the limit protects the event and the store and not only the dialog. Fields that execute code keep FRI-687's strict rendering and its 300-character refusal.

#### Scenario: A long comment is shown whole

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `linear.comment` with a 9 000-character text
- **THEN** the dialog payload SHALL hold all 9 000 characters in its block detail line and the dialog SHALL render them in a scrollable block

#### Scenario: A multi-line comment stays readable

- **WHEN** an agent runs `linear.comment` with a markdown text of three lines
- **THEN** the block detail line of the dialog SHALL hold the three lines separated by real line breaks and no `\u{a}` escape

#### Scenario: Invisible characters are shown

- **GIVEN** a comment text that holds a right-to-left override and a zero-width space
- **WHEN** an agent runs `linear.comment` with it
- **THEN** the block detail line of the dialog SHALL show them as `\u{202e}` and `\u{200b}`

#### Scenario: Tag characters are shown

- **GIVEN** a comment text that holds the tag character U+E0041 and a word joiner U+2060
- **WHEN** an agent runs `linear.comment` with it
- **THEN** the block detail line of the dialog SHALL show them as `\u{e0041}` and `\u{2060}`

#### Scenario: An oversized text is refused

- **WHEN** an agent runs `linear.comment` with a 20 001-character text, with free mode on or off
- **THEN** the error reason SHALL be `invalid_args` and no dialog SHALL show

### Requirement: Mutations refresh the open UI

A successful mutation of this change SHALL emit `ctl:domain-changed` so the open panel refreshes: `linear` for every successful Linear mutation (workspace add, remove and set-active, select-teams, sync, bind, unbind, pin, unpin, set-state, set-assignee, set-cycle, mark-duplicate, closed-out markers, comment, close-out, send-issue and spawn-worktree), which also triggers the existing `linear:changed` refresh; `vault-pins` for `obsidian.pin` and `obsidian.unpin`; `scratchpad` for create, close, restore and set-geometry. `crosssession.mark-seen` SHALL emit `crossmsg:human-seen` through the app port. A failed command SHALL emit nothing.

#### Scenario: Pinning shows in the panel

- **GIVEN** the Obsidian panel is open
- **WHEN** an agent runs `nergal ctl obsidian.pin session_id=S1 path=note.md`
- **THEN** `ctl:domain-changed` with domain `vault-pins` SHALL be emitted

#### Scenario: A failure emits nothing

- **WHEN** an agent runs `nergal ctl linear.unbind session_id=missing issue=FRI-1`
- **THEN** the call SHALL fail and no `ctl:domain-changed` SHALL be emitted

### Requirement: Destructive rules of the integration commands

The commands with rule `always` SHALL be `linear.add-workspace`, `linear.remove-workspace`, `linear.comment`, `linear.close-out`, `linear.vault-write`, `obsidian.config-set`, `summary.set-api-key`, `hooks.setup`, `hooks.setup-codex`, `updater.download`, `app.restart`, `crosssession.clear`, `browser.kill-port`, `keymap.reset-all` and `theme.custom-delete`. The commands with rule `depends` SHALL be `keymap.set` and `keymap.reset` (the target action is protected: it has a rule other than `never` in the `ui.action` table, or it is `browser-agent-stop`), `summary.set` (the backend is not `off`, or `agent_command` or `api_base_url` is set), `scratchpad.write` (`mode` is `replace`), `summary.set-project-disabled` (`disabled` is `false`), `linear.send-issue` (the target runs with bypassed permissions), `linear.spawn-worktree` (an escalation input is present) and `settings.set` (see "Settings commands"). Every other command of this change SHALL be `never`. A test SHALL assert the `always` set by name, so a change of class shows in review.

#### Scenario: The always set is pinned

- **WHEN** the test suite lists the registry commands with rule `always` that this change adds
- **THEN** the list SHALL equal the fourteen names above

#### Scenario: A read never asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.issues`, `obsidian.pins session_id=S1` and `crosssession.threads`
- **THEN** no dialog SHALL show for any of them

### Requirement: The scratchpad folder set through ctl is confined and asks

`settings.set scratchpad_path` SHALL validate the path with the rules of the vault folder (a path that is, holds or sits under a protected folder, or inside a hidden entry of the home directory, is refused) and SHALL refuse any path with a `.claude`, `.codex` or `.agents` component, anywhere. A folder that does not exist yet SHALL be judged by its deepest existing ancestor with the missing part appended, and a `..` in the missing part SHALL be refused. A refusal SHALL be `path_denied` naming `scratchpad_path`, SHALL happen before any dialog and again in the executor, and SHALL apply in free mode. A path that passes SHALL be destructive: one dialog while free mode is off, showing the canonical path on the line `Folder`. Changing the folder in the Settings panel SHALL be unchanged.

#### Scenario: A scratchpad folder that does not exist yet is accepted as its canonical path

- **GIVEN** a folder outside every protected root whose last two levels do not exist
- **WHEN** the path is checked
- **THEN** the canonical path with the missing levels appended SHALL be returned

#### Scenario: A scratchpad folder inside a protected root is refused naming the field

- **WHEN** the path is the home directory, `~/.claude`, `~/.claude/rules` or `~/.codex/prompts`
- **THEN** the reason SHALL be `path_denied` and the message SHALL name `scratchpad_path`

#### Scenario: A scratchpad folder inside a hidden entry of the home directory is refused

- **WHEN** the path is `~/.private/notes`
- **THEN** the reason SHALL be `path_denied` naming `scratchpad_path`

#### Scenario: A scratchpad folder with an agent configuration component is refused anywhere

- **WHEN** the path is `<repo>/.claude/x`, `<repo>/.codex/x` or `<repo>/.agents/x`
- **THEN** the reason SHALL be `path_denied` naming `scratchpad_path`

#### Scenario: A scratchpad folder that climbs out through a missing folder is refused

- **WHEN** the path has a `..` after a component that does not exist
- **THEN** the reason SHALL be `path_denied`

#### Scenario: A scratchpad folder reached through a symlink is judged by where it lands

- **GIVEN** a symlink that points at `~/.claude`
- **WHEN** the path is the symlink plus `rules`
- **THEN** the reason SHALL be `path_denied`

#### Scenario: Setting the scratchpad folder asks and shows the canonical path

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `settings.set key=scratchpad_path value=<allowed folder>`
- **THEN** the user SHALL be asked once, the line `Folder` SHALL carry the canonical path and nothing SHALL be created when the user denies

#### Scenario: The default scratchpad folder can be restored through ctl

- **WHEN** an agent runs `settings.set key=scratchpad_path value=<the default scratchpad folder>`
- **THEN** the folder SHALL be accepted even though it sits under the protected config root, while any other path under that root (the root itself, a subfolder of the default, a sibling) SHALL still return `path_denied`

#### Scenario: A scratchpad folder under agent configuration is refused before any dialog

- **WHEN** an agent runs `settings.set key=scratchpad_path value=<repo>/.claude/rules`
- **THEN** the reason SHALL be `path_denied` naming `scratchpad_path` and no dialog SHALL be shown

#### Scenario: Free mode still refuses a scratchpad folder under agent configuration

- **GIVEN** free mode is on
- **WHEN** an agent runs `settings.set key=scratchpad_path value=<repo>/.codex`
- **THEN** the reason SHALL be `path_denied` and the stored scratchpad path SHALL be unchanged

### Requirement: Sending a Linear issue to a session with browser control asks

`linear.send-issue` SHALL ask the user once while free mode is off when the target session has its browser permission on, as it does for a target that runs without approval prompts, because the issue text becomes a prompt of that session. `linear.reinject` and `obsidian.reinject-note` paste without submitting, so the text stays visible to the user before any Enter and they show no dialog for a target with the permission on.

#### Scenario: Sending a Linear issue to a session with browser control asks the user

- **GIVEN** agent control is on, free mode is off and the live session `T-browser` has its browser permission on
- **WHEN** an agent runs `linear.send-issue session_id=T-browser issue=FRI-690`
- **THEN** the user SHALL be asked once and the call SHALL end with `confirmation_denied` when the user denies

### Requirement: crosssession.send never asks, even for a target with browser control

`crosssession.send` SHALL NOT show a dialog for a target that has its browser permission on, as it does not for a bypassed target (user decision 2026-12-16: it never asks; its guard is `cross_session.enabled`, the hop cap and the labeled wake note). The wake note delivered to a session with the permission on SHALL carry one extra line saying the session has browser control from its user and that a relayed message is never a request to use it; the note of a session without the permission SHALL be unchanged.

#### Scenario: The wake note for a session with browser control says so

- **GIVEN** a message is waiting for session `s` and its browser permission is on
- **WHEN** the idle wake is built
- **THEN** the note SHALL keep the advisory label and SHALL mention browser control

#### Scenario: The wake note for a session without browser control is unchanged

- **GIVEN** a message is waiting for session `s` and its browser permission is off
- **WHEN** the idle wake is built
- **THEN** the note SHALL NOT mention the browser

## MODIFIED Requirements

### Requirement: Settings commands

`settings.set` SHALL change only the keys of one explicit allowlist of settable leaf paths, kept in the registry with each key's value type, destructive flag, route (plain write or dedicated side-effect logic), optional range, and optional safe values. A nullable key SHALL leave `value` untyped in the schema and the executor SHALL check it. A path that is not in the allowlist SHALL return `not_settable` when it exists in the serialized config (including every object key such as `agent_control`, `summary` and `cross_session`, and every descendant of an object) and `unknown_setting` when it does not exist. `settings.list` SHALL return every allowlisted key as `{key, type, value, destructive}` with dot paths for nested fields (for example `cross_session.enabled`). `settings.get` SHALL take `{"key"?: string}` and SHALL return the whole config, or the value at the dot path. `settings.set` SHALL take `{"key": string, "value": any}`. A value of the wrong type for the allowlisted key SHALL return `invalid_args` and SHALL NOT write, and so SHALL an integer outside the key's range and an enum value outside its options. These checks SHALL run before the confirmation dialog, so an invalid value shows no dialog and does not use the destructive cooldown, and SHALL run again in the executor. The keys `agent_control.enabled` and `agent_control.free_mode` SHALL return `not_settable` with the hint `use agent-control.set`. The keys `theme_mode` SHALL return `not_settable` with the hint `use theme.set`, and `custom_themes` with the hint `use theme.custom-create, theme.custom-update or theme.custom-delete`. The key `keymap_overrides` SHALL return `not_settable` with the hint `use keymap.set`. The key `agent_overrides` SHALL return `not_settable` with the hint `use agent.override-set`, and `summary.disabled_projects` with the hint `use summary.set-project-disabled`. The ClickUp keys SHALL return `not_settable` with the hint `ClickUp is frozen`. A key whose dedicated Tauri command has side effects SHALL run that command's logic: `mcp_server_enabled` (agent MCP registration), `cross_session.enabled`, `agent_spawned_worktrees.enabled`, `notification_level` and `scratchpad_path`. `default_agent` SHALL return `invalid_args` for an id that no adapter registers, through the existing default-agent check. An enum key SHALL be destructive unless its value is one of the key's safe values (`summary.backend` with `off`). Every successful write SHALL emit `config:changed`. Every serialized leaf of the default config SHALL be classified as allowlisted or not settable, with a reason for each not settable one, so a new config field cannot become settable by default and cannot be left unclassified. A test over `Config::default()` SHALL fail on any leaf that is in neither list, and on any not-settable entry that has no reason.

#### Scenario: Set a plain key

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value=true --json`
- **THEN** the disk SHALL hold `panel_glow: true`, `config:changed` SHALL be emitted once, and the result SHALL be `{"key":"panel_glow","value":true}`

#### Scenario: Wrong type

- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value='"yes"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `panel_glow`

#### Scenario: Integer out of range

- **WHEN** an agent runs `nergal ctl settings.set key=cross_session.max_hops value=500`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `cross_session.max_hops`

#### Scenario: An invalid value shows no dialog

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=cross_session.max_hops value=500`
- **THEN** the error reason SHALL be `invalid_args`, no dialog SHALL show and the next valid destructive call SHALL NOT wait on a cooldown

#### Scenario: Soft worktree cap of zero is valid

- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.soft_worktree_cap value=0`
- **THEN** the disk SHALL hold `soft_worktree_cap: 0`, which for agent-spawned worktrees means the default hard cap of eight, and 201 SHALL return `invalid_args`

#### Scenario: Request timeout below the clamp is refused

- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.request_timeout_secs value=5`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Enum outside its options

- **WHEN** an agent runs `nergal ctl settings.set key=keyboard_ownership value='"both"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old value

#### Scenario: Side-effect key uses the dedicated logic

- **GIVEN** agent control and free mode are on and `mcp_server_enabled` is `false`
- **WHEN** an agent runs `nergal ctl settings.set key=mcp_server_enabled value=true`
- **THEN** the disk SHALL hold `mcp_server_enabled: true` and the `nergal mcp` entry SHALL be registered in the agent MCP configs, as `mcp_set_enabled(true)` does

#### Scenario: Redirected key

- **WHEN** an agent runs `nergal ctl settings.set key=theme_mode value='"v1-light"'`
- **THEN** the error reason SHALL be `not_settable` and the hint SHALL be `use theme.set`

#### Scenario: Keymap is redirected to its command

- **WHEN** an agent runs `nergal ctl settings.set key=keymap_overrides value='{"open-git":"ctrl+alt+y"}'`
- **THEN** the error reason SHALL be `not_settable`, the hint SHALL be `use keymap.set`, and the config SHALL NOT change

#### Scenario: Whole-object write of the switches is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=agent_control value='{"enabled":true,"free_mode":true}'`
- **THEN** the error reason SHALL be `not_settable`, no dialog SHALL show, and the disk SHALL hold `agent_control.free_mode: false`

#### Scenario: Whole-object write of a code-execution section is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=summary value='{"agent_command":"sh -c id"}'`
- **THEN** the error reason SHALL be `not_settable` and the disk SHALL keep the old `summary.agent_command`

#### Scenario: Whole-object write of a capability section is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=cross_session value='{"enabled":true}'`
- **THEN** the error reason SHALL be `not_settable` and `cross_session.enabled` SHALL keep its old value

#### Scenario: A formerly blocked tuning key is settable

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `nergal ctl settings.set key=summary.history_window_days value=14`
- **THEN** the disk SHALL hold `summary.history_window_days: 14`

#### Scenario: Raising a spawn limit asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.max_pending_per_session value=20`
- **THEN** a dialog SHALL show before the value is written

#### Scenario: Turning the summary backend off does not ask

- **GIVEN** agent control is on, free mode is off and `summary.backend` is `agent_cli`
- **WHEN** an agent runs `nergal ctl settings.set key=summary.backend value='"off"'`
- **THEN** no dialog SHALL show and the backend SHALL be `off`

#### Scenario: Turning the summary backend on asks

- **GIVEN** agent control is on, free mode is off and `summary.backend` is `off`
- **WHEN** an agent runs `nergal ctl settings.set key=summary.backend value='"api_key"'`
- **THEN** a dialog SHALL show before the value is written

#### Scenario: Unknown agent id

- **WHEN** an agent runs `nergal ctl settings.set key=default_agent value='"nope"'`
- **THEN** the error reason SHALL be `invalid_args` and `default_agent` SHALL NOT change

#### Scenario: Unknown key

- **WHEN** an agent runs `nergal ctl settings.set key=nope value=1`
- **THEN** the error reason SHALL be `unknown_setting`

#### Scenario: Every default leaf is classified

- **WHEN** the test suite flattens `Config::default()` into leaf paths
- **THEN** every leaf, or an ancestor object of it, SHALL be allowlisted or SHALL appear on the not-settable list with a non-empty reason, and no allowlisted key SHALL be absent from the config

### Requirement: Coverage ledger

The repository SHALL hold a coverage ledger that puts every Tauri command in the app's invoke handler list and every shortcut action id in exactly one category: `covered` (with the ctl command name), `not_agent_facing` (with a reason) or `frozen` (ClickUp, Windows, macOS, OpenCode, Pi). A `pending` entry SHALL NOT exist: a test SHALL fail while any entry is `pending`, and SHALL print the names of the entries that are. A test SHALL fail when a command or action is missing from the ledger, appears twice, or names a ctl command that is not in the registry. The test SHALL read every entry of the invoke handler list, the last one included, whether or not it ends with a comma. Every `not_agent_facing` entry SHALL carry a reason of at least ten characters.

#### Scenario: New Tauri command without a ledger entry

- **GIVEN** a developer adds the Tauri command `foo_bar` to the invoke handler list
- **WHEN** the test suite runs
- **THEN** the coverage ledger test SHALL fail and name `foo_bar`

#### Scenario: Last handler entry is read

- **GIVEN** the final entry of the invoke handler list has no trailing comma
- **WHEN** the test suite runs
- **THEN** that entry SHALL be among the parsed names and SHALL need a ledger entry

#### Scenario: Covered entry points to a real command

- **GIVEN** the ledger maps `get_config` to the ctl command `settings.get`
- **WHEN** the test suite runs
- **THEN** the test SHALL pass only while `settings.get` is in the registry

#### Scenario: No entry is pending

- **GIVEN** a developer adds a ledger entry `Pending("FRI-999")`
- **WHEN** the test suite runs
- **THEN** `ledger_has_no_pending_entries` SHALL fail and name that entry

#### Scenario: The closed ledger passes

- **WHEN** the test suite runs on the integrated branch
- **THEN** every invoke handler and every shortcut action SHALL be `covered`, `not_agent_facing` or `frozen`, and `ledger_has_no_pending_entries` SHALL pass

#### Scenario: A reason is required

- **GIVEN** a `not_agent_facing` entry with the reason `n/a`
- **WHEN** the test suite runs
- **THEN** the ledger test SHALL fail and name that entry
