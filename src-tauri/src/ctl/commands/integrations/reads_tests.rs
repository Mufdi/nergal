use serde_json::json;

use super::support::Ig;
use crate::ctl::commands::git_files_support::{ON, caller};

#[tokio::test]
async fn a_read_never_asks() {
    let ig = Ig::new(ON);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");

    for (command, args) in [
        ("linear.issues", json!({})),
        ("obsidian.pins", json!({"session_id": "S1"})),
        ("crosssession.threads", json!({})),
    ] {
        let out = ig.run(&caller("S1"), command, args).await;

        assert_eq!(out["ok"], true, "{command}: {out}");
    }
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_read_does_not_ask_with_free_mode_off_even_for_every_listed_read() {
    let ig = Ig::new(ON);
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");

    for command in ["summary.get", "agent.list", "hooks.status", "system.health"] {
        let out = ig.run(&caller("S1"), command, json!({})).await;

        assert_eq!(out["ok"], true, "{command}: {out}");
    }
    assert_eq!(ig.gf.prompts(), 0);
}
