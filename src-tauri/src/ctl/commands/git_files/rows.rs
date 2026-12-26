use serde_json::{Value, json};

use crate::ctl::commands::schemas::{
    annotation_fields, index_prop, number, session_scoped, text, workspace_id,
};
use crate::ctl::registry::{
    CommandSpec, DestructiveRule, Precheck, backend_spec, internal_spec, with_precheck,
    with_timeout,
};
use crate::ctl::registry_args::{no_args, object};

const NEVER: DestructiveRule = DestructiveRule::Never;
const ALWAYS: DestructiveRule = DestructiveRule::Always;

const fn read(
    name: &'static str,
    summary: &'static str,
    schema: fn() -> Value,
    precheck: Option<Precheck>,
) -> CommandSpec {
    let spec = backend_spec(name, summary, schema, NEVER, true);
    match precheck {
        Some(check) => with_precheck(spec, check),
        None => spec,
    }
}

const fn effect(
    name: &'static str,
    summary: &'static str,
    schema: fn() -> Value,
    destructive: DestructiveRule,
    precheck: Option<Precheck>,
    secs: u64,
) -> CommandSpec {
    let spec = with_timeout(
        backend_spec(name, summary, schema, destructive, false),
        secs,
    );
    match precheck {
        Some(check) => with_precheck(spec, check),
        None => spec,
    }
}

const RS: Option<Precheck> = Some(Precheck::ResolveSession);
const RP: Option<Precheck> = Some(Precheck::ResolvePath);
const GH: Option<Precheck> = Some(Precheck::GhAvailable);
const PR_MERGE: Option<Precheck> = Some(Precheck::PrMerge);
const PLAN_NOTE_DELETE: Option<Precheck> = Some(Precheck::PlanNoteDelete);
const SPEC_NOTE_DELETE: Option<Precheck> = Some(Precheck::SpecNoteDelete);
const PUBLISH: Option<Precheck> = Some(Precheck::Publish);
const PUBLISH_MERGE: Option<Precheck> = Some(Precheck::PublishMerge);
const PUBLISH_COMPLETE_MERGE: Option<Precheck> = Some(Precheck::PublishCompleteMerge);
const PUBLISH_GH: Option<Precheck> = Some(Precheck::PublishGh);
const PUBLISH_SHIP: Option<Precheck> = Some(Precheck::PublishShip);
const STASH_ENTRY: Option<Precheck> = Some(Precheck::StashEntry);
const NOTES_CLEAR: Option<Precheck> = Some(Precheck::NotesClear);
const SPEC_NOTES_CLEAR: Option<Precheck> = Some(Precheck::SpecNotesClear);
const TASK_SCOPE: Option<Precheck> = Some(Precheck::TaskScope);

fn scope_prop() -> Value {
    json!({
        "type": "object",
        "properties": {
            "session_id": {"type": "string"},
            "workspace_id": {"type": "string"},
        },
        "required": [],
        "additionalProperties": false,
        "description": "Exactly one of session_id or workspace_id",
    })
}

fn pr_number() -> Value {
    json!({"type": "integer", "minimum": 1, "description": "Pull request number"})
}

fn path_prop(description: &str) -> Value {
    text(description)
}

pub static GIT_FILES_REGISTRY: &[CommandSpec] = &[
    read(
        "git.status",
        "Staged, unstaged and untracked files of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "git.info",
        "Branch, dirty state, ahead count and changed lines of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "git.changed-files",
        "Files changed in a session worktree",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "git.diff",
        "Diff of one changed file (cut at 1 MiB)",
        || {
            session_scoped(
                json!({"file_path": path_prop("Path relative to the worktree")}),
                &["file_path"],
            )
        },
        RP,
    ),
    effect(
        "git.stage",
        "Stage one file (`path`) or everything (`all: true`)",
        || {
            session_scoped(
                json!({"path": path_prop("File to stage"), "all": {"type": "boolean"}}),
                &[],
            )
        },
        NEVER,
        RS,
        20,
    ),
    effect(
        "git.unstage",
        "Unstage one file (`path`) or everything (`all: true`)",
        || {
            session_scoped(
                json!({"path": path_prop("File to unstage"), "all": {"type": "boolean"}}),
                &[],
            )
        },
        NEVER,
        RS,
        20,
    ),
    effect(
        "git.commit",
        "Commit the staged files and return the hash",
        || session_scoped(json!({"message": text("Commit message")}), &["message"]),
        NEVER,
        RS,
        20,
    ),
    effect(
        "git.rename-branch",
        "Rename the branch of a session worktree",
        || session_scoped(json!({"new_name": text("New branch name")}), &["new_name"]),
        NEVER,
        RS,
        20,
    ),
    read(
        "git.commits",
        "Recent commits of a session",
        || {
            session_scoped(
                json!({"count": number("How many commits", 1, 200)}),
                &["count"],
            )
        },
        RS,
    ),
    read(
        "git.commit-files",
        "Files of one commit",
        || {
            object(
                json!({"scope": scope_prop(), "hash": text("Commit hash")}),
                &["scope", "hash"],
            )
        },
        None,
    ),
    read(
        "git.commit-diff",
        "Diff of one file in one commit (cut at 1 MiB)",
        || {
            object(
                json!({"scope": scope_prop(), "hash": text("Commit hash"), "file_path": text("File path")}),
                &["scope", "hash", "file_path"],
            )
        },
        None,
    ),
    read(
        "git.branches",
        "Branch names of a workspace repository",
        || object(json!({"workspace_id": workspace_id()}), &["workspace_id"]),
        None,
    ),
    effect(
        "git.pull-target",
        "Merge the target branch into the session branch",
        || session_scoped(json!({"target": text("Target branch")}), &["target"]),
        NEVER,
        RS,
        45,
    ),
    effect(
        "git.push",
        "Push the session branch",
        || session_scoped(json!({}), &[]),
        ALWAYS,
        PUBLISH,
        45,
    ),
    read(
        "git.pending-merge",
        "Whether a merge is waiting to be completed",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "git.complete-merge",
        "Complete the pending merge",
        || session_scoped(json!({}), &[]),
        ALWAYS,
        PUBLISH_COMPLETE_MERGE,
        30,
    ),
    effect(
        "git.merge",
        "Merge the session branch into a target branch",
        || {
            session_scoped(
                json!({"target_branch": text("Target branch")}),
                &["target_branch"],
            )
        },
        ALWAYS,
        PUBLISH_MERGE,
        30,
    ),
    read(
        "git.stash.list",
        "Stashes of a session worktree",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "git.stash.create",
        "Stash the working changes",
        || session_scoped(json!({"message": text("Stash message")}), &["message"]),
        NEVER,
        RS,
        20,
    ),
    effect(
        "git.stash.apply",
        "Apply a stash and keep it",
        || session_scoped(json!({"index": index_prop()}), &["index"]),
        NEVER,
        RS,
        20,
    ),
    effect(
        "git.stash.pop",
        "Apply a stash and drop it",
        || session_scoped(json!({"index": index_prop()}), &["index"]),
        NEVER,
        RS,
        20,
    ),
    effect(
        "git.stash.drop",
        "Drop a stash",
        || session_scoped(json!({"index": index_prop()}), &["index"]),
        ALWAYS,
        STASH_ENTRY,
        20,
    ),
    read(
        "git.stash.show",
        "Files of a stash",
        || session_scoped(json!({"index": index_prop()}), &["index"]),
        RS,
    ),
    effect(
        "git.stash.branch",
        "Create a branch from a stash",
        || {
            session_scoped(
                json!({"index": index_prop(), "branch_name": text("New branch name")}),
                &["index", "branch_name"],
            )
        },
        NEVER,
        RS,
        20,
    ),
    read(
        "branch.list",
        "Local branches of a workspace with their owners",
        || object(json!({"workspace_id": workspace_id()}), &["workspace_id"]),
        None,
    ),
    read(
        "branch.commits",
        "Commits of a branch",
        || {
            object(
                json!({"workspace_id": workspace_id(), "branch": text("Branch name")}),
                &["workspace_id", "branch"],
            )
        },
        None,
    ),
    effect(
        "branch.open-session",
        "Open a session on an existing branch",
        || {
            object(
                json!({
                    "workspace_id": workspace_id(),
                    "branch": text("Branch name"),
                    "placement": {"type": "string", "enum": ["focused", "side"]},
                }),
                &["workspace_id", "branch"],
            )
        },
        NEVER,
        Some(Precheck::FrontendReady),
        30,
    ),
    effect(
        "branch.delete",
        "Delete a local branch that still points at `expected_sha`",
        || {
            object(
                json!({
                    "workspace_id": workspace_id(),
                    "branch": text("Branch name"),
                    "expected_sha": text("The commit the branch must still point at"),
                }),
                &["workspace_id", "branch", "expected_sha"],
            )
        },
        ALWAYS,
        RS,
        20,
    ),
    effect(
        "ship.run",
        "Commit, push and open a pull request in one step",
        || {
            session_scoped(
                json!({
                    "message": text("Commit message; omit to skip the commit"),
                    "pr_title": text("Pull request title"),
                    "pr_body": text("Pull request body"),
                    "auto_merge": {"type": "boolean"},
                    "target_branch": text("Base branch of the pull request"),
                }),
                &["pr_title", "pr_body"],
            )
        },
        ALWAYS,
        PUBLISH_SHIP,
        60,
    ),
    read(
        "ship.preview",
        "What a ship would commit and push",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "pr.create",
        "Open a pull request for the session branch",
        || {
            session_scoped(
                json!({"title": text("Pull request title"), "body": text("Pull request body")}),
                &["title", "body"],
            )
        },
        ALWAYS,
        PUBLISH_GH,
        45,
    ),
    read(
        "pr.status",
        "The pull request of a session branch",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "pr.list",
        "Open pull requests of a workspace",
        || object(json!({"workspace_id": workspace_id()}), &["workspace_id"]),
        GH,
    ),
    read(
        "pr.diff",
        "Diff of a pull request (cut at 1 MiB)",
        || {
            object(
                json!({"workspace_id": workspace_id(), "pr_number": pr_number()}),
                &["workspace_id", "pr_number"],
            )
        },
        GH,
    ),
    read(
        "pr.checks",
        "CI checks of a pull request: pass `session_id`, or `workspace_id` with `pr_number`",
        || {
            session_scoped(
                json!({"workspace_id": workspace_id(), "pr_number": pr_number()}),
                &[],
            )
        },
        GH,
    ),
    effect(
        "pr.merge",
        "Merge a pull request",
        || {
            object(
                json!({
                    "workspace_id": workspace_id(),
                    "pr_number": pr_number(),
                    "strategy": {"type": "string", "enum": ["merge", "squash", "rebase"]},
                }),
                &["workspace_id", "pr_number"],
            )
        },
        ALWAYS,
        PR_MERGE,
        45,
    ),
    effect(
        "pr.auto-merge",
        "Turn on auto-merge for a pull request",
        || session_scoped(json!({"pr_number": pr_number()}), &["pr_number"]),
        ALWAYS,
        PR_MERGE,
        45,
    ),
    effect(
        "session.cleanup-merged",
        "Delete a merged session with its worktree and branch",
        || {
            object(
                json!({"session_id": text("The session to clean up")}),
                &["session_id"],
            )
        },
        ALWAYS,
        Some(Precheck::Cleanup),
        30,
    ),
    read(
        "conflict.list",
        "Conflicted files of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "conflict.versions",
        "Ours, theirs and base of a conflicted file",
        || session_scoped(json!({"path": path_prop("Conflicted file")}), &["path"]),
        RP,
    ),
    effect(
        "conflict.resolve",
        "Write the merged content of a conflicted file and stage it",
        || {
            session_scoped(
                json!({"path": path_prop("Conflicted file"), "merged": text("The resolved content")}),
                &["path", "merged"],
            )
        },
        ALWAYS,
        RP,
        20,
    ),
    read(
        "conflict.prompt",
        "Build the prompt that asks an agent to resolve a conflict",
        || {
            session_scoped(
                json!({
                    "path": path_prop("Conflicted file"),
                    "ours": text("Our version"),
                    "theirs": text("Their version"),
                    "original_merged": text("The merged text with markers"),
                    "intent": text("What the change should achieve"),
                }),
                &["path", "ours", "theirs", "original_merged"],
            )
        },
        RS,
    ),
    read(
        "plan.get",
        "The plan of a session (the one under review when there is one)",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "plan.list",
        "Plan files of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "plan.load",
        "Open a plan file from the plans directory",
        || session_scoped(json!({"path": path_prop("Plan file")}), &["path"]),
        NEVER,
        RS,
        20,
    ),
    effect(
        "plan.save",
        "Save edited plan content to the plan under review, or to the current plan",
        || session_scoped(json!({"content": text("The new plan text")}), &["content"]),
        ALWAYS,
        Some(Precheck::PlanTarget),
        20,
    ),
    read(
        "plan.diff",
        "Diff between the original and the edited plan",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "plan.approve",
        "Approve the plan the agent is waiting on",
        || session_scoped(json!({}), &[]),
        ALWAYS,
        Some(Precheck::PlanReview),
        20,
    ),
    effect(
        "plan.reject",
        "Send the agent back with feedback on its plan",
        || session_scoped(json!({"feedback": text("What to change")}), &["feedback"]),
        NEVER,
        Some(Precheck::PlanReview),
        20,
    ),
    read(
        "annotation.list",
        "Plan annotations of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "annotation.add",
        "Add a global note to the plan of a session",
        || session_scoped(annotation_fields(), &["type", "target", "content"]),
        NEVER,
        RS,
        20,
    ),
    effect(
        "annotation.delete",
        "Delete one plan annotation of a session",
        || session_scoped(json!({"id": text("Annotation id")}), &["id"]),
        NEVER,
        PLAN_NOTE_DELETE,
        20,
    ),
    effect(
        "annotation.clear",
        "Delete every plan annotation of a session",
        || session_scoped(json!({}), &[]),
        ALWAYS,
        NOTES_CLEAR,
        20,
    ),
    read(
        "spec-annotation.list",
        "Annotations of a spec artifact",
        || {
            object(
                json!({"spec_key": text("<change>/<artifact path>")}),
                &["spec_key"],
            )
        },
        None,
    ),
    effect(
        "spec-annotation.add",
        "Add a global note to a spec artifact",
        || {
            let mut schema = annotation_fields();
            schema["spec_key"] = text("<change>/<artifact path>");
            object(schema, &["spec_key", "type", "target", "content"])
        },
        NEVER,
        None,
        20,
    ),
    effect(
        "spec-annotation.delete",
        "Delete one spec annotation",
        || object(json!({"id": text("Annotation id")}), &["id"]),
        NEVER,
        SPEC_NOTE_DELETE,
        20,
    ),
    effect(
        "spec-annotation.clear",
        "Delete every annotation of a spec artifact",
        || {
            object(
                json!({"spec_key": text("<change>/<artifact path>")}),
                &["spec_key"],
            )
        },
        ALWAYS,
        SPEC_NOTES_CLEAR,
        20,
    ),
    read(
        "spec-annotation.counts",
        "Annotation counts per spec key under a prefix",
        || object(json!({"prefix": text("Key prefix")}), &["prefix"]),
        None,
    ),
    read(
        "task.list",
        "Tasks of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    effect(
        "task.clear-completed",
        "Hide the completed tasks of a session",
        || session_scoped(json!({}), &[]),
        ALWAYS,
        TASK_SCOPE,
        20,
    ),
    effect(
        "task.delete",
        "Hide one task of a session",
        || session_scoped(json!({"task_id": text("Task id")}), &["task_id"]),
        ALWAYS,
        TASK_SCOPE,
        20,
    ),
    effect(
        "task.delete-all",
        "Hide every task of a session",
        || session_scoped(json!({}), &[]),
        ALWAYS,
        TASK_SCOPE,
        20,
    ),
    read(
        "openspec.list",
        "OpenSpec changes and master specs of a session",
        || session_scoped(json!({}), &[]),
        RS,
    ),
    read(
        "openspec.read",
        "Read an OpenSpec artifact (cut at 1 MiB)",
        || {
            session_scoped(
                json!({"change": text("Change name, `_master` or `archive/<name>`"), "path": path_prop("Artifact path")}),
                &["change", "path"],
            )
        },
        RS,
    ),
    effect(
        "openspec.write",
        "Write an OpenSpec artifact",
        || {
            session_scoped(
                json!({
                    "change": text("Change name"),
                    "path": path_prop("Artifact path"),
                    "content": text("The new content"),
                }),
                &["change", "path", "content"],
            )
        },
        ALWAYS,
        Some(Precheck::OpenspecWrite),
        20,
    ),
    read(
        "openspec.dirs",
        "The OpenSpec directory of a workspace and its override",
        || object(json!({"workspace_id": workspace_id()}), &["workspace_id"]),
        None,
    ),
    read(
        "file.list",
        "List a directory of a session worktree",
        || {
            session_scoped(
                json!({"path": path_prop("Directory, default the worktree root")}),
                &[],
            )
        },
        RS,
    ),
    read(
        "file.search",
        "Find files by name in a session worktree",
        || session_scoped(json!({"query": text("Part of the file name")}), &["query"]),
        RS,
    ),
    read(
        "file.read",
        "Read a text file in chunks of at most 1 MiB; pass `next_offset` to continue",
        || {
            session_scoped(
                json!({
                    "path": path_prop("File path"),
                    "offset": {"type": "integer", "minimum": 0},
                    "limit": number("Bytes to read", 1, 1_048_576),
                }),
                &["path"],
            )
        },
        RP,
    ),
    effect(
        "file.write",
        "Write a text file of at most 2 MiB",
        || {
            session_scoped(
                json!({"path": path_prop("File path"), "content": text("The new content")}),
                &["path", "content"],
            )
        },
        ALWAYS,
        RP,
        20,
    ),
    read(
        "file.editors",
        "Editors Nergal can open files in",
        no_args,
        None,
    ),
    effect(
        "file.open-in-editor",
        "Open a file or the worktree in an installed editor",
        || {
            session_scoped(
                json!({"editor_id": text("An id from file.editors"), "path": path_prop("File to open")}),
                &["editor_id"],
            )
        },
        NEVER,
        RP,
        20,
    ),
    read(
        "search.global",
        "Search files, notes and transcripts. A match inside a word longer than 240 characters gives no result. A credential in a form that neither filter knows can still appear in a fragment.",
        || {
            object(
                json!({
                    "text": text("What to look for"),
                    "scopes": {
                        "type": "array",
                        "description": "Where to search. Transcript text comes only with the kind `sessionTranscripts`, as `transcripts`: masked fragments of what the user and the agent wrote and of the commands the agent ran, newest first, 20 by default and 50 at most, in the caller's project and inside the history window",
                        "items": {
                            "type": "object",
                            "properties": {
                                "kind": {"type": "string"},
                                "workspaceId": {"type": "string"},
                            },
                            "required": ["kind"],
                            "additionalProperties": false,
                        },
                    },
                    "case_sensitive": {"type": "boolean"},
                    "titles_only": {"type": "boolean"},
                    "max_results": number("Result cap", 1, 200),
                    "active_workspace_id": text("Workspace whose OpenSpec directory is searched"),
                    "vault_subdir": text("Folder inside the Obsidian vault"),
                    "days_back": number("Transcripts only: look further back than the history window", 1, 365),
                    "all_projects": {"type": "boolean", "description": "Transcripts only: search every project, not only the caller's"},
                }),
                &["text"],
            )
        },
        None,
    ),
    read(
        "session.transcript",
        "The last messages of a session transcript",
        || {
            object(
                json!({
                    "session_id": text("A Nergal session id"),
                    "tail": number("How many messages", 1, 500),
                }),
                &["session_id"],
            )
        },
        None,
    ),
    internal_spec(
        "session.removed",
        "Drop a cleaned-up session from the sidebar",
        || {
            object(
                json!({"session_id": {"type": "string"}, "workspace_id": {"type": "string"}}),
                &["session_id", "workspace_id"],
            )
        },
        false,
    ),
];
