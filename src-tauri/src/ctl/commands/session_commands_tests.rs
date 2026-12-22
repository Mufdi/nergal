use crate::config::Config;
use crate::ctl::fake_host::{ConfirmStep, session_row};
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::*;
use crate::pty::{SearchError, SearchLine, SearchOutput};
use serde_json::{Value, json};

fn deny(sl: &SlEnv) {
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
}

fn workspace(sl: &SlEnv) {
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
}

fn create_args(extra: Value) -> Value {
    let mut base = json!({"workspace_id": "W1", "name": "docs"});
    base.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    base
}

#[tokio::test]
async fn create_a_session_with_a_first_prompt() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            create_args(json!({"prompt": "update the README"})),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let result = &out["result"];
    assert!(result["session_id"].is_string());
    assert_eq!(result["name"], "docs");
    assert_eq!(result["workspace_id"], "W1");
    assert!(result.get("worktree_path").is_some());
    assert_eq!(result["opened"], true);
    assert_eq!(result["activation"], "opened");
    let created = sl.host.created();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].prompt.as_deref(), Some("update the README"));
    let activation = sl.fake().calls_to("session.activate-new");
    assert_eq!(activation.len(), 1);
    assert_eq!(activation[0].args["placement"], "focused");
    assert_eq!(activation[0].args["kind"], "create");
}

#[tokio::test]
async fn a_blank_prompt_queues_nothing_and_side_placement_is_passed_on() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    sl.run(
        &session_caller("S1"),
        "session.create",
        create_args(json!({"prompt": "   ", "placement": "side"})),
    )
    .await;

    assert_eq!(sl.host.created()[0].prompt, None);
    assert_eq!(
        sl.fake().calls_to("session.activate-new")[0].args["placement"],
        "side"
    );
}

#[tokio::test]
async fn the_first_session_of_a_workspace_is_created_in_the_repository_root() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W3");

    let out = sl
        .run(
            &external(),
            "session.create",
            json!({"workspace_id": "W3", "name": "main"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["worktree_path"], Value::Null);
}

#[tokio::test]
async fn bad_create_arguments_are_refused_before_anything_is_built() {
    let cases = [
        (json!({"workspace_id": "W1", "name": "  "}), "invalid_args"),
        (
            json!({"workspace_id": "nope", "name": "x"}),
            "unknown_workspace",
        ),
        (
            json!({"workspace_id": "W1", "name": "x", "agent": "not-an-agent"}),
            "invalid_args",
        ),
        (
            json!({"workspace_id": "W1", "name": "x", "placement": "middle"}),
            "invalid_args",
        ),
    ];
    for (args, expected) in cases {
        let sl = SlEnv::new(ON);
        workspace(&sl);

        let out = sl
            .run(&session_caller("S1"), "session.create", args.clone())
            .await;

        assert_eq!(reason(&out), expected, "{args}: {out}");
        assert!(sl.host.created().is_empty(), "{args}");
    }
}

#[tokio::test]
async fn the_agent_is_resolved_from_the_project_override_then_the_default() {
    let repo_default = {
        let sl = SlEnv::with_config(Config {
            agent_control: ON,
            default_agent: Some("codex".into()),
            ..Config::default()
        });
        workspace(&sl);
        sl.run(
            &session_caller("S1"),
            "session.create",
            create_args(json!({})),
        )
        .await;
        sl.host.created()[0].agent.clone()
    };
    let overridden = {
        let sl = SlEnv::new(ON);
        let repo = sl.git_workspace("W1");
        sl.session("S1", "W1", "caller");
        let mut cfg = Config {
            agent_control: ON,
            default_agent: Some("opencode".into()),
            ..Config::default()
        };
        cfg.agent_overrides
            .insert(Config::canonicalize_project_path(&repo), "codex".into());
        crate::ctl::fake_host::write_config(&sl.env.config_path, &cfg);
        sl.run(
            &session_caller("S1"),
            "session.create",
            create_args(json!({})),
        )
        .await;
        sl.host.created()[0].agent.clone()
    };
    let explicit = {
        let sl = SlEnv::with_config(Config {
            agent_control: ON,
            default_agent: Some("codex".into()),
            ..Config::default()
        });
        workspace(&sl);
        sl.run(
            &session_caller("S1"),
            "session.create",
            create_args(json!({"agent": "claude-code"})),
        )
        .await;
        sl.host.created()[0].agent.clone()
    };
    let none = {
        let sl = SlEnv::new(ON);
        workspace(&sl);
        sl.run(
            &session_caller("S1"),
            "session.create",
            create_args(json!({})),
        )
        .await;
        sl.host.created()[0].agent.clone()
    };

    assert_eq!(repo_default, "codex");
    assert_eq!(overridden, "codex");
    assert_eq!(explicit, "claude-code");
    assert_eq!(none, "claude-code");
}

#[tokio::test]
async fn a_failed_build_is_reported_as_failed() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    sl.host.script_create(|_| Err("disk full".into()));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            create_args(json!({})),
        )
        .await;

    assert_eq!(reason(&out), "failed", "{out}");
}

#[tokio::test]
async fn renaming_updates_the_row_and_the_window() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.rename",
            json!({"session_id": "S1", "name": "parser tests"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let stored = sl
        .ctx()
        .with_db(|db| db.find_session("S1"))
        .unwrap()
        .unwrap();
    assert_eq!(stored.name, "parser tests");
    let calls = sl.fake().calls_to("ui.session-renamed");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args["name"], "parser tests");
}

#[tokio::test]
async fn a_blank_or_oversized_name_and_an_unknown_session_are_refused() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    for name in [String::from("  "), "n".repeat(201)] {
        let out = sl
            .run(
                &session_caller("S1"),
                "session.rename",
                json!({"session_id": "S1", "name": name}),
            )
            .await;
        assert_eq!(reason(&out), "invalid_args", "{out}");
    }
    let unknown = sl
        .run(
            &session_caller("S1"),
            "session.rename",
            json!({"session_id": "ghost", "name": "x"}),
        )
        .await;

    assert_eq!(reason(&unknown), "unknown_session", "{unknown}");
    let stored = sl
        .ctx()
        .with_db(|db| db.find_session("S1"))
        .unwrap()
        .unwrap();
    assert_eq!(stored.name, "caller");
}

#[tokio::test]
async fn delete_refuses_the_last_root_session() {
    let sl = SlEnv::new(FREE);
    sl.git_workspace("W1");
    sl.session("R1", "W1", "root");

    let out = sl
        .run(&external(), "session.delete", json!({"session_id": "R1"}))
        .await;

    assert_eq!(reason(&out), "last_root_session", "{out}");
    assert!(sl.fake().calls_to("ui.session-delete").is_empty());
    assert!(
        sl.ctx()
            .with_db(|db| db.find_session("R1"))
            .unwrap()
            .is_some()
    );
}

fn worktree_session(sl: &SlEnv, id: &str) {
    let mut row = session_row(id, "W1", id);
    row.worktree_path = Some(format!("/tmp/wt/{id}").into());
    row.worktree_branch = Some(format!("nergal/{id}"));
    sl.ctx().with_db(|db| db.create_session(&row)).unwrap();
}

#[tokio::test]
async fn delete_is_soft_and_asks() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    worktree_session(&sl, "S2");
    sl.fake().script_frontend(
        "ui.session-delete",
        vec![Ok(json!({"scheduled": true, "finalizes_in_ms": 7000}))],
    );

    let out = sl
        .run(
            &session_caller("S1"),
            "session.delete",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["scheduled"], true);
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    assert_eq!(sl.fake().calls_to("ui.session-delete").len(), 1);
    assert!(
        sl.ctx()
            .with_db(|db| db.find_session("S2"))
            .unwrap()
            .is_some(),
        "the row stays until the grace window ends"
    );
}

#[tokio::test]
async fn delete_failures_are_reported_and_schedule_nothing() {
    let sl = SlEnv::new(FREE);
    workspace(&sl);
    worktree_session(&sl, "S2");

    let unknown = sl
        .run(
            &external(),
            "session.delete",
            json!({"session_id": "ghost"}),
        )
        .await;
    sl.fake().set_ready(false);
    let no_window = sl
        .run(&external(), "session.delete", json!({"session_id": "S2"}))
        .await;

    assert_eq!(reason(&unknown), "unknown_session", "{unknown}");
    assert_eq!(reason(&no_window), "frontend_unavailable", "{no_window}");
    assert!(
        sl.ctx()
            .with_db(|db| db.find_session("S2"))
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn double_delete() {
    let sl = SlEnv::new(FREE);
    workspace(&sl);
    worktree_session(&sl, "S2");
    sl.fake().script_frontend(
        "ui.pending-deletes",
        vec![Ok(json!({"session_ids": ["S2"], "workspace_ids": []}))],
    );

    let out = sl
        .run(&external(), "session.delete", json!({"session_id": "S2"}))
        .await;

    assert_eq!(reason(&out), "pending_delete", "{out}");
    assert!(sl.fake().calls_to("ui.session-delete").is_empty());
}

#[tokio::test]
async fn session_not_listed_by_the_window() {
    let sl = SlEnv::new(FREE);
    workspace(&sl);
    worktree_session(&sl, "S9");
    sl.fake().script_frontend(
        "ui.session-delete",
        vec![Err(crate::ctl::CtlError::new(
            "not_in_window",
            "the window does not list this session",
        ))],
    );

    let out = sl
        .run(&external(), "session.delete", json!({"session_id": "S9"}))
        .await;

    assert_eq!(reason(&out), "not_in_window", "{out}");
}

#[tokio::test]
async fn session_env_shells_ask_only_for_a_command() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    deny(&sl);

    let with_command = sl
        .run(
            &session_caller("S1"),
            "session.set-env-shells",
            json!({"session_id": "S1", "env_shells": [{"label": "dev", "command": "make dev"}]}),
        )
        .await;
    let label_only = sl
        .run(
            &session_caller("S1"),
            "session.set-env-shells",
            json!({"session_id": "S1", "env_shells": [{"label": "dev", "command": ""}]}),
        )
        .await;

    assert_eq!(
        reason(&with_command),
        "confirmation_denied",
        "{with_command}"
    );
    assert_eq!(label_only["ok"], true, "{label_only}");
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
}

fn hit(row: i64, text: &str) -> SearchLine {
    SearchLine {
        row,
        text: text.into(),
    }
}

#[tokio::test]
async fn search_the_output() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    sl.host.script_search(Ok(SearchOutput {
        matches: vec![hit(3, "error[E0382]: borrow of moved value")],
        truncated: false,
    }));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "E0382"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["matches"][0]["row"], 3);
    assert!(
        out["result"]["matches"][0]["text"]
            .as_str()
            .unwrap()
            .contains("E0382")
    );
    assert_eq!(out["result"]["truncated"], false);
    let calls = sl.host.searched.lock().unwrap().clone();
    assert_eq!(calls[0].limit, 20);
    assert!(!calls[0].case_sensitive);
}

#[tokio::test]
async fn search_caps_the_result() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    sl.host.script_search(Ok(SearchOutput {
        matches: (0..100).map(|row| hit(row, "line")).collect(),
        truncated: true,
    }));

    let over = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "line", "limit": 500}),
        )
        .await;
    let at_cap = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "line", "limit": 100}),
        )
        .await;

    assert_eq!(reason(&over), "invalid_args", "{over}");
    assert_eq!(
        at_cap["result"]["matches"].as_array().map(Vec::len),
        Some(100)
    );
    assert_eq!(at_cap["result"]["truncated"], true);
}

#[tokio::test]
async fn a_search_hit_is_cut_to_200_characters() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    sl.host.script_search(Ok(SearchOutput {
        matches: vec![hit(1, &"x".repeat(900))],
        truncated: false,
    }));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "x"}),
        )
        .await;

    let text = out["result"]["matches"][0]["text"].as_str().unwrap();
    assert!(text.chars().count() <= 200, "{}", text.chars().count());
}

#[tokio::test]
async fn search_over_the_length_limit() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "q".repeat(300)}),
        )
        .await;

    assert_eq!(reason(&out), "query_too_long", "{out}");
}

#[tokio::test]
async fn blank_and_oversized_queries_and_dead_sessions_are_refused() {
    let sl = SlEnv::new(ON);
    workspace(&sl);
    sl.host.script_search(Err(SearchError::NotLive));

    let blank = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "  "}),
        )
        .await;
    let long = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "q".repeat(300)}),
        )
        .await;
    let dead = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "S1", "query": "x"}),
        )
        .await;
    let unknown = sl
        .run(
            &session_caller("S1"),
            "session.search-output",
            json!({"session_id": "ghost", "query": "x"}),
        )
        .await;

    assert_eq!(reason(&blank), "invalid_args", "{blank}");
    let named = reason(&long) == "query_too_long"
        || (reason(&long) == "invalid_args"
            && long["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("query_too_long")));
    assert!(named, "{long}");
    assert_eq!(reason(&dead), "not_live", "{dead}");
    assert_eq!(reason(&unknown), "unknown_session", "{unknown}");
}
