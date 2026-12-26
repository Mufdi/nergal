use serde_json::json;

use crate::ctl::sessions_layout_support::*;
use crate::obsidian::config::ObsidianConfig;

#[tokio::test]
async fn a_workspace_that_an_agent_adds_gets_no_vault() {
    let sl = SlEnv::new(ON);
    let [a, b] = ["donor", "api"].map(|name| {
        let repo = sl.env.dir.path().join(name);
        crate::ctl::fake_host::init_git_repo(&repo);
        repo
    });
    let first = sl
        .run(
            &external(),
            "workspace.create",
            json!({"path": a.to_string_lossy()}),
        )
        .await;
    assert_eq!(first["ok"], true, "{first}");
    let donor = first["result"]["workspace"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let config = ObsidianConfig {
        vault_root: Some("/srv/notes".into()),
        ..ObsidianConfig::defaults()
    };
    sl.env
        .ctx
        .with_db(|db| db.upsert_obsidian_config(&donor, &config))
        .unwrap();

    let out = sl
        .run(
            &external(),
            "workspace.create",
            json!({"path": b.to_string_lossy()}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let added = out["result"]["workspace"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let stored = sl
        .env
        .ctx
        .with_db(|db| db.get_obsidian_config(&added))
        .unwrap();
    assert!(stored.is_none(), "the agent's workspace holds {stored:?}");
}
