use serde_json::{Value, json};

use super::sessions_layout_support::*;

fn archived_w1() -> SlEnv {
    let sl = SlEnv::new(ON);
    sl.git_workspace("w1");
    sl.session("s1", "w1", "first");
    sl.git_workspace("w2");
    sl.session("s2", "w2", "second");
    sl.env
        .ctx
        .db
        .lock()
        .unwrap()
        .set_workspace_archived("w1", true)
        .unwrap();
    sl
}

#[tokio::test]
async fn agent_control_refuses_archived_ids() {
    let sl = archived_w1();
    let run = |command: &'static str, args: Value| {
        let sl = &sl;
        async move { sl.run(&external(), command, args).await }
    };

    let open = run("session.open", json!({"session_id": "s1"})).await;
    let get = run("workspace.get", json!({"workspace_id": "w1"})).await;
    let workspaces = run("workspace.list", json!({})).await;
    let sessions = run("session.list", json!({})).await;

    assert_eq!(reason(&open), "unknown_session", "{open}");
    assert_eq!(reason(&get), "unknown_workspace", "{get}");
    for (listed, gone, kept) in [(&workspaces, "w1", "w2"), (&sessions, "s1", "s2")] {
        assert_eq!(listed["ok"], true, "{listed}");
        let text = listed["result"].to_string();
        assert!(!text.contains(&format!("\"{gone}\"")), "{text}");
        assert!(text.contains(&format!("\"{kept}\"")), "{text}");
    }
}

#[tokio::test]
async fn an_archived_workspace_gives_no_vault_to_a_search() {
    let sl = SlEnv::new(ON);
    sl.git_workspace("w1");
    let home = sl.env.dir.path().canonicalize().unwrap();
    let vault = home.join("own-vault");
    let specs = home.join("own-specs");
    for folder in [&vault, &specs] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("note.md"), "the invoice is here\n").unwrap();
    }
    {
        let db = sl.env.ctx.db.lock().unwrap();
        let mut cfg = crate::obsidian::config::ObsidianConfig::defaults();
        cfg.vault_root = Some(vault.to_string_lossy().into_owned());
        db.upsert_obsidian_config("w1", &cfg).unwrap();
        db.set_workspace_openspec_dir("w1", Some(&specs.to_string_lossy()))
            .unwrap();
    }
    let search = || async {
        let out = sl
            .run(
                &external(),
                "search.global",
                json!({
                    "text": "invoice",
                    "active_workspace_id": "w1",
                    "scopes": [{"kind": "vault"}, {"kind": "openSpec"}],
                }),
            )
            .await;
        assert_eq!(out["ok"], true, "{out}");
        // Only hits under the temp folder are counted or printed: a machine-wide vault
        // override must never put real note paths in a test log.
        out["result"]["hits"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|hit| hit["path"].as_str())
            .filter(|path| path.starts_with(&*home.to_string_lossy()))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(search().await.len(), 2, "both folders hold a hit before");
    sl.env
        .ctx
        .db
        .lock()
        .unwrap()
        .set_workspace_archived("w1", true)
        .unwrap();

    assert_eq!(search().await, Vec::<String>::new());
}
