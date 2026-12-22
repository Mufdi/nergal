use super::sessions_layout_support::*;
use crate::browser_agent::fake_host::FakeBrowserAgentHost;
use crate::browser_agent::host::BrowserAgentHost;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use serde_json::json;

fn deny(sl: &SlEnv) {
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
}

fn grant_browser(sl: &mut SlEnv, session: &str) {
    let fake = FakeBrowserAgentHost::new();
    fake.set_on(session, true);
    sl.env.ctx.ctl = sl.env.ctx.ctl.clone().with_browser(fake);
}

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl
}

#[tokio::test]
async fn sending_a_prompt_to_a_session_with_browser_control_asks_the_user() {
    let mut sl = world(ON);
    sl.session("sec6-ask", "W1", "target");
    sl.make_live("sec6-ask", crate::agents::AgentId::claude_code());
    grant_browser(&mut sl, "sec6-ask");
    deny(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "sec6-ask", "text": "open the settings page"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(sl.delivery.pastes().is_empty());
    let details = details_of(&sl.prompt_json(0));
    assert_eq!(
        detail(&details, "Browser control"),
        Some("on"),
        "{details:?}"
    );
}

#[tokio::test]
async fn sending_a_prompt_to_a_session_without_browser_control_does_not_ask() {
    let mut sl = world(ON);
    sl.session("sec6-no-browser", "W1", "target");
    sl.make_live("sec6-no-browser", crate::agents::AgentId::claude_code());
    grant_browser(&mut sl, "someone-else");

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "sec6-no-browser", "text": "hi"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn free_mode_sends_to_a_session_with_browser_control_without_a_dialog() {
    let mut sl = world(FREE);
    sl.session("sec6-free", "W1", "target");
    sl.make_live("sec6-free", crate::agents::AgentId::claude_code());
    grant_browser(&mut sl, "sec6-free");

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "sec6-free", "text": "hi"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn resuming_a_session_with_browser_control_asks_the_user() {
    let mut sl = world(ON);
    sl.session("S5", "W1", "target");
    grant_browser(&mut sl, "S5");
    deny(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.resume",
            json!({"session_id": "S5"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(sl.host.resumed().is_empty());
    let details = details_of(&sl.prompt_json(0));
    assert_eq!(
        detail(&details, "Browser control"),
        Some("on"),
        "{details:?}"
    );
}
