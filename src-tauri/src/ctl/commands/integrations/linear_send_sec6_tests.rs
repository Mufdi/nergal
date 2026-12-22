use serde_json::json;

use super::linear_support::linear_world;
use crate::agents::AgentId;
use crate::browser_agent::fake_host::FakeBrowserAgentHost;
use crate::browser_agent::host::BrowserAgentHost;
use crate::ctl::commands::git_files_support::{ON, caller, reason};

#[tokio::test]
async fn sending_a_linear_issue_to_a_session_with_browser_control_asks_the_user() {
    let mut ig = linear_world(ON);
    ig.seed_issue("t1", "abc-690", "FRI-690");
    ig.gf.session("T-browser", "W1");
    ig.gf
        .env
        .ctx
        .agents
        .register_session("T-browser", AgentId::claude_code());
    ig.gf.env.ctx.agents.mark_live("T-browser", "pty-T-browser");
    let browser = FakeBrowserAgentHost::new();
    browser.set_on("T-browser", true);
    ig.gf.env.ctx.ctl = ig.gf.env.ctx.ctl.clone().with_browser(browser);
    ig.gf.deny();

    let out = ig
        .run(
            &caller("S1"),
            "linear.send-issue",
            json!({"session_id": "T-browser", "issue": "FRI-690"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 1);
}
