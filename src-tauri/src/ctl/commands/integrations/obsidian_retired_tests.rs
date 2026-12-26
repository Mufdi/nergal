use std::path::Path;

use serde_json::{Value, json};

use super::support::Ig;
use super::vault_tests::{set_root, world, world_with, write_file};
use crate::ctl::commands::git_files_support::{FREE, caller, reason};
use crate::obsidian::config::ObsidianConfig;

fn stored(ig: &Ig) -> ObsidianConfig {
    ig.gf
        .env
        .ctx
        .with_db(|db| db.get_obsidian_config("W1"))
        .unwrap()
        .unwrap()
}

fn store(ig: &Ig, change: impl FnOnce(&mut ObsidianConfig)) {
    let mut config = stored(ig);
    change(&mut config);
    ig.gf
        .env
        .ctx
        .with_db(|db| db.upsert_obsidian_config("W1", &config))
        .unwrap();
}

fn seed_retired(ig: &Ig, vault: &Path) {
    let log = vault.join("log.md").to_string_lossy().into_owned();
    let mocs = vault.join("MOCs").to_string_lossy().into_owned();
    let changed = ig
        .gf
        .env
        .ctx
        .with_db(|db| {
            Ok(db.conn().execute(
                "UPDATE obsidian_config SET session_log_path = ?1, moc_path = ?2, \
                 backlinks_enabled = 1 WHERE workspace_id = 'W1'",
                [&log, &mocs],
            )?)
        })
        .unwrap();
    assert_eq!(changed, 1);
}

async fn run(ig: &Ig, command: &str, args: Value) -> Value {
    let out = ig.run(&caller("S1"), command, args).await;
    assert_eq!(out["ok"], true, "{command}: {out}");
    out
}

#[tokio::test]
async fn a_config_read_omits_the_retired_settings() {
    let (ig, vault) = world();
    seed_retired(&ig, &vault);

    let out = run(&ig, "obsidian.config-get", json!({"workspace_id": "W1"})).await;

    let result = out["result"].to_string();
    assert!(result.contains("\"vault_root\""), "{result}");
    for key in ["session_log_path", "moc_path", "backlinks_enabled"] {
        assert!(!result.contains(key), "`{key}` is returned: {result}");
    }
}

#[tokio::test]
async fn a_retired_setting_is_an_unknown_field() {
    let (ig, vault) = world();

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.config-set",
            json!({"workspace_id": "W1", "config": {
                "moc_path": vault.join("MOCs").to_string_lossy(),
                "render_wikilinks": false,
            }}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(
        out["error"]["message"], "`moc_path` is not an Obsidian setting",
        "{out}"
    );
    assert_eq!(ig.gf.prompts(), 0);
    assert!(stored(&ig).render_wikilinks);
}

#[tokio::test]
async fn quick_capture_pins_and_templates_work_beside_retired_values() {
    let (ig, vault) = world_with(FREE);
    let inbox = vault.join("Inbox.md");
    write_file(&vault.join("Templates/daily.md"), "# Daily");
    write_file(&vault.join("a.md"), "a");
    store(&ig, |config| {
        config.quick_capture_path = Some(inbox.to_string_lossy().into_owned());
        config.templates_path = Some(vault.join("Templates").to_string_lossy().into_owned());
    });
    seed_retired(&ig, &vault);

    run(
        &ig,
        "obsidian.quick-capture",
        json!({"workspace_id": "W1", "text": "idea"}),
    )
    .await;
    run(
        &ig,
        "obsidian.pin",
        json!({"session_id": "S1", "path": vault.join("a.md").to_string_lossy()}),
    )
    .await;
    let templates = run(&ig, "obsidian.templates", json!({"workspace_id": "W1"})).await;
    let pins = run(&ig, "obsidian.pins", json!({"session_id": "S1"})).await;

    let body = std::fs::read_to_string(&inbox).unwrap();
    assert!(body.trim_end().ends_with("idea\n\n#nergal-inbox"), "{body}");
    assert!(pins["result"].to_string().contains("a.md"), "{pins}");
    assert!(
        templates["result"].to_string().contains("daily"),
        "{templates}"
    );
}

#[tokio::test]
async fn links_to_and_from_the_vault_still_work() {
    let (ig, _vault) = world();
    let notes = ig.gf.root().join("notes");
    write_file(&notes.join("a.md"), "a");
    set_root(&ig, &notes);
    seed_retired(&ig, &notes);

    let uri = run(
        &ig,
        "obsidian.uri",
        json!({"workspace_id": "W1", "path": notes.join("a.md").to_string_lossy()}),
    )
    .await;
    run(
        &ig,
        "obsidian.create-project-note",
        json!({"workspace_id": "W1", "target_path": "Projects/Alpha/index.md"}),
    )
    .await;

    assert!(
        uri["result"].to_string().contains("obsidian://open?"),
        "{uri}"
    );
    let note = std::fs::read_to_string(notes.join("Projects/Alpha/index.md")).unwrap();
    assert!(note.contains("nergal://open-workspace?path="), "{note}");
}
