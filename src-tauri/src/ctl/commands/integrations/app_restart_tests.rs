use serde_json::json;

use super::support::Ig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};

fn two_live_sessions(ig: &Ig) {
    ig.gf.env.ctx.agents.mark_live("S1", "pty-1");
    ig.gf.env.ctx.agents.mark_live("S2", "pty-2");
}

#[tokio::test]
async fn restart_asks_and_deny_keeps_the_app_running() {
    let ig = Ig::new(ON);
    two_live_sessions(&ig);
    ig.gf.deny();

    let out = ig.run(&caller("S1"), "app.restart", json!({})).await;

    assert_eq!(ig.gf.prompts(), 1, "{out}");
    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.fake.app.restart_requests(), 0);
    let details = ig.gf.details(0);
    assert!(
        details.contains(&("Live sessions".to_string(), "2".to_string())),
        "{details:?}"
    );
    assert!(
        details.iter().any(|(label, value)| label == "Effect"
            && value == "every live session terminal ends and the agents in it stop"),
        "{details:?}"
    );
}

#[tokio::test]
async fn allow_restarts_after_the_result() {
    let ig = Ig::new(ON);
    ig.gf.allow();

    let out = ig.run(&caller("S1"), "app.restart", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"], json!({"restarting": true}), "{out}");
    assert_eq!(ig.fake.app.restart_requests(), 1);
    let rows = ig.gf.env.rows();
    assert!(
        rows.iter()
            .any(|row| row.command == "app.restart" && row.outcome == "ok"),
        "{rows:?}"
    );
}

#[tokio::test]
async fn free_mode_restarts_without_a_dialog() {
    let ig = Ig::new(FREE);

    let out = ig.run(&caller("S1"), "app.restart", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(ig.fake.app.restart_requests(), 1);
}
