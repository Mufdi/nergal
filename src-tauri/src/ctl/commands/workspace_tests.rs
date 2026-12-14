use crate::ctl::fake_host::{ConfirmStep, init_git_repo};
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::*;
use serde_json::{Value, json};

fn path_arg(path: &std::path::Path) -> Value {
    json!({"path": path.to_string_lossy()})
}

fn deny(sl: &SlEnv) {
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
}

fn listed(out: &Value) -> Vec<Value> {
    out["result"].as_array().cloned().unwrap_or_default()
}

fn api_repo(sl: &SlEnv) -> std::path::PathBuf {
    let repo = sl.env.dir.path().join("api");
    init_git_repo(&repo);
    repo
}

#[tokio::test]
async fn creating_a_workspace_stores_it_lists_it_and_updates_the_sidebar() {
    let sl = SlEnv::new(ON);
    let repo = api_repo(&sl);

    let out = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["created"], true);
    let list = sl.run(&external(), "workspace.list", json!({})).await;
    assert_eq!(listed(&list).len(), 1);
    assert_eq!(listed(&list)[0]["name"], "api");
    assert_eq!(sl.fake().calls_to("ui.workspace-upsert").len(), 1);
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn creating_without_a_window_still_stores_the_workspace() {
    let sl = SlEnv::new(ON);
    let repo = api_repo(&sl);
    sl.fake().set_ready(false);

    let out = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["shown"], false);
}

#[tokio::test]
async fn creating_the_same_path_again_is_idempotent() {
    let sl = SlEnv::new(ON);
    let repo = api_repo(&sl);
    let first = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;

    let second = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;

    assert_eq!(second["result"]["created"], false, "{second}");
    assert_eq!(
        second["result"]["workspace"]["id"],
        first["result"]["workspace"]["id"]
    );
    let list = sl.run(&external(), "workspace.list", json!({})).await;
    assert_eq!(listed(&list).len(), 1);
}

#[tokio::test]
async fn a_row_stored_with_a_trailing_separator_is_found() {
    let sl = SlEnv::new(ON);
    let repo = api_repo(&sl);
    let stored = format!("{}/", repo.display());
    sl.ctx()
        .with_db(|db| db.create_workspace("old", "api", &stored))
        .unwrap();

    let out = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;

    assert_eq!(out["result"]["created"], false, "{out}");
    assert_eq!(out["result"]["workspace"]["id"], "old");
}

#[tokio::test]
async fn a_trailing_separator_or_a_symlink_is_the_same_workspace() {
    let sl = SlEnv::new(ON);
    let repo = api_repo(&sl);
    let first = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;
    let id = first["result"]["workspace"]["id"].clone();
    let slash = format!("{}/", repo.display());

    let with_slash = sl
        .run(&external(), "workspace.create", json!({"path": slash}))
        .await;

    assert_eq!(with_slash["result"]["created"], false, "{with_slash}");
    assert_eq!(with_slash["result"]["workspace"]["id"], id);
    #[cfg(unix)]
    {
        let link = sl.env.dir.path().join("api-link");
        std::os::unix::fs::symlink(&repo, &link).unwrap();
        let through = sl
            .run(&external(), "workspace.create", path_arg(&link))
            .await;
        assert_eq!(through["result"]["created"], false, "{through}");
        assert_eq!(through["result"]["workspace"]["id"], id);
    }
}

#[tokio::test]
async fn a_file_is_not_a_workspace() {
    let sl = SlEnv::new(ON);
    let file = sl.env.dir.path().join("README.md");
    std::fs::write(&file, "x").unwrap();

    let out = sl
        .run(&external(), "workspace.create", path_arg(&file))
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    let list = sl.run(&external(), "workspace.list", json!({})).await;
    assert!(listed(&list).is_empty());
}

#[tokio::test]
async fn a_relative_path_is_refused_with_path_not_absolute() {
    let sl = SlEnv::new(ON);

    let out = sl
        .run(&external(), "workspace.create", json!({"path": "."}))
        .await;

    let named = reason(&out) == "path_not_absolute"
        || (reason(&out) == "invalid_args"
            && out["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("path_not_absolute")));
    assert!(named, "{out}");
    let list = sl.run(&external(), "workspace.list", json!({})).await;
    assert!(listed(&list).is_empty());
}

#[tokio::test]
async fn a_workspace_in_its_delete_grace_window_is_not_created_again() {
    let sl = SlEnv::new(ON);
    let repo = api_repo(&sl);
    let first = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;
    let id = first["result"]["workspace"]["id"].clone();
    sl.fake().script_frontend(
        "ui.pending-deletes",
        vec![Ok(json!({"session_ids": [], "workspace_ids": [id]}))],
    );

    let out = sl
        .run(&external(), "workspace.create", path_arg(&repo))
        .await;

    assert_eq!(reason(&out), "pending_delete", "{out}");
}

#[tokio::test]
async fn deleting_a_workspace_asks_then_schedules_it_through_the_window() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "one");
    sl.session("S2", "W1", "two");
    sl.fake().script_frontend(
        "ui.workspace-delete",
        vec![Ok(json!({"scheduled": true, "finalizes_in_ms": 7000}))],
    );

    let out = sl
        .run(
            &external(),
            "workspace.delete",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["scheduled"], true);
    assert_eq!(out["result"]["finalizes_in_ms"], 7000);
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    let calls = sl.fake().calls_to("ui.workspace-delete");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args["workspace_id"], "W1");
    assert!(
        sl.ctx()
            .with_db(|db| db.workspace_repo_path("W1"))
            .unwrap()
            .is_some(),
        "the row stays until the grace window ends"
    );
}

#[tokio::test]
async fn a_denied_workspace_delete_schedules_nothing() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    deny(&sl);

    let out = sl
        .run(
            &external(),
            "workspace.delete",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(sl.fake().calls_to("ui.workspace-delete").is_empty());
}

#[tokio::test]
async fn deleting_needs_the_window_and_changes_nothing_without_it() {
    let sl = SlEnv::new(FREE);
    sl.git_workspace("W1");
    sl.fake().set_ready(false);

    let out = sl
        .run(
            &external(),
            "workspace.delete",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(reason(&out), "frontend_unavailable", "{out}");
    assert!(
        sl.ctx()
            .with_db(|db| db.workspace_repo_path("W1"))
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn deleting_an_unknown_workspace_is_refused() {
    let sl = SlEnv::new(FREE);

    let out = sl
        .run(
            &external(),
            "workspace.delete",
            json!({"workspace_id": "nope"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_workspace", "{out}");
    assert!(sl.fake().calls_to("ui.workspace-delete").is_empty());
}

#[tokio::test]
async fn a_second_delete_of_the_same_workspace_reports_pending_delete() {
    let sl = SlEnv::new(FREE);
    sl.git_workspace("W1");
    sl.fake().script_frontend(
        "ui.workspace-delete",
        vec![Err(crate::ctl::CtlError::new(
            "pending_delete",
            "already in its grace window",
        ))],
    );

    let out = sl
        .run(
            &external(),
            "workspace.delete",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(reason(&out), "pending_delete", "{out}");
}

fn three(sl: &SlEnv) {
    for id in ["A", "B", "C"] {
        sl.git_workspace(id);
    }
}

fn order_of(sl: &SlEnv) -> Vec<String> {
    sl.ctx()
        .with_db(|db| Ok(db.get_workspaces()?.into_iter().map(|w| w.id).collect()))
        .unwrap()
}

#[tokio::test]
async fn a_partial_reorder_is_refused_and_changes_nothing() {
    let sl = SlEnv::new(FREE);
    three(&sl);
    let before = order_of(&sl);

    for ids in [
        json!(["A", "C"]),
        json!(["A", "A", "B", "C"]),
        json!(["A", "B", "C", "Z"]),
    ] {
        let out = sl
            .run(
                &external(),
                "workspace.reorder",
                json!({"ordered_ids": ids}),
            )
            .await;

        assert_eq!(reason(&out), "invalid_order", "{ids}: {out}");
    }

    assert_eq!(order_of(&sl), before);
    assert!(sl.fake().calls_to("ui.workspaces-reordered").is_empty());
}

#[tokio::test]
async fn a_full_reorder_persists_and_updates_the_sidebar() {
    let sl = SlEnv::new(FREE);
    three(&sl);

    let out = sl
        .run(
            &external(),
            "workspace.reorder",
            json!({"ordered_ids": ["C", "A", "B"]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(order_of(&sl), vec!["C", "A", "B"]);
    let list = sl.run(&external(), "workspace.list", json!({})).await;
    assert_eq!(listed(&list).len(), 3);
    assert_eq!(listed(&list)[0]["id"], "C");
    assert_eq!(sl.fake().calls_to("ui.workspaces-reordered").len(), 1);
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn a_directory_override_asks_and_clearing_it_does_not() {
    for command in ["workspace.set-plans-dir", "workspace.set-openspec-dir"] {
        let sl = SlEnv::new(ON);
        sl.git_workspace("W1");
        deny(&sl);

        let set = sl
            .run(
                &external(),
                command,
                json!({"workspace_id": "W1", "dir": "/tmp/plans"}),
            )
            .await;
        let clear_null = sl
            .run(
                &external(),
                command,
                json!({"workspace_id": "W1", "dir": null}),
            )
            .await;
        let clear_blank = sl
            .run(
                &external(),
                command,
                json!({"workspace_id": "W1", "dir": "  "}),
            )
            .await;

        assert_eq!(reason(&set), "confirmation_denied", "{command}: {set}");
        assert_eq!(clear_null["ok"], true, "{command}: {clear_null}");
        assert_eq!(clear_blank["ok"], true, "{command}: {clear_blank}");
        assert_eq!(sl.fake().confirm_prompts().len(), 1, "{command}");
    }
}

#[tokio::test]
async fn an_allowed_directory_override_is_stored_and_retargets_the_watcher() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");

    let out = sl
        .run(
            &external(),
            "workspace.set-openspec-dir",
            json!({"workspace_id": "W1", "dir": "/tmp/specs"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        sl.ctx()
            .with_db(|db| db.get_workspace_openspec_dir("W1"))
            .unwrap()
            .as_deref(),
        Some("/tmp/specs")
    );
    assert_eq!(sl.fake().calls_to("ui.openspec-retarget").len(), 1);
}

#[tokio::test]
async fn an_env_shell_command_asks_shows_the_command_and_is_stored_only_after_allow() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    deny(&sl);
    let args = json!({
        "workspace_id": "W1",
        "suggestions": [{"label": "api", "command": "pnpm dev"}],
    });

    let denied = sl
        .run(&external(), "workspace.set-env-shells", args.clone())
        .await;

    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert!(sl.prompt_json(0).to_string().contains("pnpm dev"));
    assert!(
        sl.ctx()
            .with_db(|db| db.get_workspace_env_shell_suggestions("W1"))
            .unwrap()
            .is_empty()
    );

    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    let allowed = sl.run(&external(), "workspace.set-env-shells", args).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(
        sl.ctx()
            .with_db(|db| db.get_workspace_env_shell_suggestions("W1"))
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn env_shells_with_only_labels_do_not_ask_and_blank_commands_are_dropped() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");

    let out = sl
        .run(
            &external(),
            "workspace.set-env-shells",
            json!({"workspace_id": "W1", "suggestions": [
                {"label": "empty", "command": "  "},
                {"label": "cwd", "command": "", "cwd": "~/x"},
            ]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    assert!(
        sl.ctx()
            .with_db(|db| db.get_workspace_env_shell_suggestions("W1"))
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn init_git_converts_a_plain_directory_once() {
    let sl = SlEnv::new(ON);
    sl.plain_workspace("W2");
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));

    let first = sl
        .run(
            &external(),
            "workspace.init-git",
            json!({"workspace_id": "W2"}),
        )
        .await;
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));
    let second = sl
        .run(
            &external(),
            "workspace.init-git",
            json!({"workspace_id": "W2"}),
        )
        .await;

    assert_eq!(first["result"]["initialized"], true, "{first}");
    assert_eq!(second["result"]["initialized"], false, "{second}");
    let got = sl
        .run(&external(), "workspace.get", json!({"workspace_id": "W2"}))
        .await;
    assert_eq!(got["result"]["is_git"], true, "{got}");
    assert!(!sl.fake().calls_to("ui.workspace-upsert").is_empty());
}

#[tokio::test]
async fn workspace_get_returns_the_row_its_sessions_and_the_suggestions() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "one");

    let out = sl
        .run(&external(), "workspace.get", json!({"workspace_id": "W1"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let result = &out["result"];
    assert_eq!(result["id"], "W1");
    assert!(result["repo_path"].is_string());
    assert_eq!(result["sessions"].as_array().map(Vec::len), Some(1));
    assert!(result["env_shell_suggestions"].is_array());
    assert!(result.get("openspec_dir").is_none());
}

#[tokio::test]
async fn workspace_get_of_an_unknown_id_is_refused() {
    let sl = SlEnv::new(ON);

    let out = sl
        .run(
            &external(),
            "workspace.get",
            json!({"workspace_id": "nope"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_workspace", "{out}");
}
