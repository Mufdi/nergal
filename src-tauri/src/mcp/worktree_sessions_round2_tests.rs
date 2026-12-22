use super::*;
use crate::config::Config;
use crate::ctl::fake_host::{TestEnv, init_git_repo};
use crate::models::PermissionPreset;
use serde_json::{Value, json};

const CONTROL_ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn on() -> AgentWorktreesConfig {
    AgentWorktreesConfig {
        enabled: true,
        ..Default::default()
    }
}

fn world() -> TestEnv {
    let world = TestEnv::new(CONTROL_ON);
    let repo = world.dir.path().join("repo-w1");
    init_git_repo(&repo);
    world
        .ctx
        .with_db(|db| db.create_workspace("W1", "w1", &repo.to_string_lossy()))
        .unwrap();
    world.seed_session("R", "W1", "requester");
    world
}

fn create(world: &TestEnv, prompt: &str, agent: Option<&str>, preset: Option<&str>) -> Value {
    let launch = preset
        .map(|preset| serde_json::from_value(json!({ "permission_preset": preset })).unwrap());
    create_worktree_session(
        &world.ctx,
        &on(),
        &CONTROL_ON,
        "R",
        "W1",
        prompt,
        None,
        agent,
        launch,
    )
}

#[test]
fn auto_approval_skips_escalating_requests() {
    let world = world();

    let v = create(&world, "go", Some("codex"), Some("accept-edits"));
    let cleared = create(&world, "/clear", None, None);

    assert_eq!(v["auto_approve"], false, "{v}");
    assert_eq!(cleared["auto_approve"], false, "{cleared}");
    assert!(world.host.spawned_ids().is_empty());
}

#[test]
fn the_project_default_agent_decides_when_the_request_names_none() {
    let world = world();

    let v = create(&world, "go", None, Some("auto"));

    assert_eq!(v["auto_approve"], false, "{v}");
}

#[test]
fn a_prompt_that_runs_as_a_command_waits_in_the_gate() {
    let world = world();

    for prompt in ["!rm -rf build", "/clear", "# note"] {
        let v = create(&world, prompt, None, None);

        assert_eq!(v["auto_approve"], false, "{prompt}: {v}");
    }
    assert!(world.host.spawned_ids().is_empty());
}

#[test]
fn an_ordinary_request_is_still_auto_approved() {
    let world = world();

    let v = create(
        &world,
        "update the README",
        Some("claude-code"),
        Some("accept-edits"),
    );

    assert_eq!(v["auto_approve"], true, "{v}");
}

fn resume_request(agent: &str, stored: PermissionPreset) -> PendingWorktreeRequest {
    let mut req = PendingWorktreeRequest {
        settings_cwd: None,
        id: "R1".into(),
        kind: RequestKind::Resume {
            target_session_id: "T".into(),
        },
        requesting_session: "R".into(),
        workspace_id: "W1".into(),
        repo_path: std::path::PathBuf::from("/nowhere"),
        branch_name: None,
        prompt: "hello".into(),
        agent: Some(agent.into()),
        permission_preset: None,
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
    };
    let options = LaunchOptions {
        permission_preset: stored,
        ..Default::default()
    };
    refresh_resume_escalation(&mut req, Some(&options), None);
    req
}

#[test]
fn a_resume_of_a_session_stored_in_an_escalating_preset_for_its_agent_asks() {
    let config = Config::default();

    assert!(request_escalates(
        &resume_request("claude-code", PermissionPreset::Auto),
        &config
    ));
    assert!(request_escalates(
        &resume_request("codex", PermissionPreset::AcceptEdits),
        &config
    ));
    assert!(!request_escalates(
        &resume_request("claude-code", PermissionPreset::AcceptEdits),
        &config
    ));
    assert!(!request_escalates(
        &resume_request("codex", PermissionPreset::Default),
        &config
    ));
}
