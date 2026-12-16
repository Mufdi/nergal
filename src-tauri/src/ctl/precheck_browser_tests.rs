use serde_json::json;

use crate::browser_agent::fake_host::{Rig, rig_with};
use crate::config::AgentControlConfig;
use crate::ctl::precheck;
use crate::ctl::registry::Precheck;
use crate::mcp::CallerInfo;

fn two_workspaces() -> Rig {
    let rig = rig_with(AgentControlConfig {
        enabled: true,
        free_mode: false,
    });
    rig.env.seed_workspace("W1");
    rig.env.seed_workspace("W2");
    rig.env.seed_session("a-id", "W1", "main-work");
    rig.env.seed_session("b-id", "W2", "main-work");
    rig
}

fn caller(session: &str) -> CallerInfo {
    CallerInfo::new(Some(session.to_string()), "main-work", None)
}

fn line<'a>(out: &'a precheck::PrecheckOutcome, label: &str) -> Option<&'a str> {
    out.details
        .iter()
        .find(|detail| detail.label == label)
        .map(|detail| detail.value.as_str())
}

#[tokio::test]
async fn the_grant_dialog_names_the_agent_and_the_workspace() {
    let rig = two_workspaces();

    let out = precheck::run(
        &rig.ctx,
        &caller("a-id"),
        Precheck::BrowserAccess,
        &json!({"enabled": true}),
    )
    .await
    .expect("precheck passes");

    assert_eq!(line(&out, "Workspace"), Some("W1"));
    assert!(line(&out, "Branch").is_some(), "{:?}", out.details);
    assert!(line(&out, "Agent").is_some_and(|agent| !agent.is_empty()));
}

#[tokio::test]
async fn a_grant_for_another_session_also_names_where_the_requester_lives() {
    let rig = two_workspaces();

    let out = precheck::run(
        &rig.ctx,
        &caller("a-id"),
        Precheck::BrowserAccess,
        &json!({"enabled": true, "session_id": "b-id"}),
    )
    .await
    .expect("precheck passes");

    assert_eq!(line(&out, "Workspace"), Some("W2"));
    assert_eq!(line(&out, "Requester workspace"), Some("W1"));
}
