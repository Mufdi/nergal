use serde_json::json;

use super::support::Ig;
use crate::ctl::commands::git_files_support::{ON, caller};

#[tokio::test]
async fn codex_setup_refreshes_the_hook_trust_once_after_allow_and_never_on_deny() {
    let ig = Ig::new(ON);
    ig.gf.deny();

    ig.run(&caller("S1"), "hooks.setup-codex", json!({})).await;
    assert_eq!(ig.fake.app.trust_refresh_count(), 0);

    ig.gf.allow();
    ig.run(&caller("S1"), "hooks.setup-codex", json!({})).await;
    assert_eq!(ig.fake.app.trust_refresh_count(), 1);
}

#[tokio::test]
async fn the_frontend_rows_are_registered_without_a_backend_executor() {
    for name in super::support::FRONTEND_NAMES {
        let row = crate::ctl::registry::find(name).unwrap_or_else(|| panic!("{name} registered"));

        assert_eq!(
            row.executor,
            crate::ctl::registry::Executor::Frontend,
            "{name}"
        );
        assert!(row.public, "{name}");
    }
}

#[tokio::test]
async fn an_agent_override_changes_nothing_when_the_agent_is_unknown_and_free_mode_is_off() {
    let ig = Ig::new(ON);

    let out = ig
        .run(
            &caller("S1"),
            "agent.override-set",
            json!({"project_path": "/work/app", "agent": 7}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "invalid_args", "{out}");
}
