use std::path::Path;

use serde_json::{Value, json};

use super::ports::PathsPort;
use super::support::Ig;
use super::vault_tests::{set_root, world, world_with, write_file};
use crate::ctl::commands::git_files_support::{FREE, caller, reason};
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::obsidian::config::ObsidianConfig;

fn stored(ig: &Ig, workspace: &str) -> Option<ObsidianConfig> {
    ig.gf
        .env
        .ctx
        .with_db(|db| db.get_obsidian_config(workspace))
        .unwrap()
}

fn store(ig: &Ig, change: impl FnOnce(&mut ObsidianConfig)) {
    let mut config = stored(ig, "W1").unwrap_or_else(ObsidianConfig::defaults);
    change(&mut config);
    ig.gf
        .env
        .ctx
        .with_db(|db| db.upsert_obsidian_config("W1", &config))
        .unwrap();
}

async fn config_set(ig: &Ig, config: Value) -> Value {
    ig.run(
        &caller("S1"),
        "obsidian.config-set",
        json!({"workspace_id": "W1", "config": config}),
    )
    .await
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn dialog_text(ig: &Ig) -> String {
    ig.gf
        .details(0)
        .into_iter()
        .map(|(label, value)| format!("{label}={value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn read_the_config() {
    let (ig, vault) = world();

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.config-get",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"].to_string().contains(&text(&vault)), "{out}");
    assert!(
        out["result"].to_string().contains("\"enabled\":true"),
        "{out}"
    );
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn changing_the_vault_root_asks() {
    let (ig, vault) = world();
    let other = ig.gf.root().join("other-vault");
    std::fs::create_dir_all(&other).unwrap();
    ig.gf.deny();

    let out = config_set(&ig, json!({"vault_root": text(&other)})).await;

    assert_eq!(ig.gf.prompts(), 1, "{out}");
    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(
        stored(&ig, "W1").unwrap().vault_root.as_deref(),
        Some(text(&vault).as_str())
    );
}

#[tokio::test]
async fn the_dialog_details_list_the_path_fields() {
    let (ig, vault) = world();
    let moc = vault.join("MOCs");
    std::fs::create_dir_all(&moc).unwrap();
    ig.gf.deny();

    config_set(&ig, json!({"moc_path": text(&moc)})).await;

    let shown = dialog_text(&ig);
    for field in [
        "vault_root",
        "session_log_path",
        "quick_capture_path",
        "moc_path",
        "templates_path",
        "search_subdir",
    ] {
        assert!(shown.contains(field), "the dialog lacks `{field}`: {shown}");
    }
    assert!(shown.contains(&text(&moc)), "{shown}");
}

#[tokio::test]
async fn config_set_merges() {
    let (ig, vault) = world_with(FREE);
    let quick = vault.join("Quick.md");
    let pins = vec![text(&vault.join("a.md")), text(&vault.join("b.md"))];
    write_file(&vault.join("a.md"), "a");
    write_file(&vault.join("b.md"), "b");
    store(&ig, |config| {
        config.quick_capture_path = Some(text(&quick));
        config.default_pinned_note_paths = pins.clone();
    });

    let out = config_set(&ig, json!({"render_wikilinks": false})).await;

    assert_eq!(out["ok"], true, "{out}");
    let after = stored(&ig, "W1").unwrap();
    assert!(!after.render_wikilinks);
    assert_eq!(
        after.quick_capture_path.as_deref(),
        Some(text(&quick).as_str())
    );
    assert_eq!(after.default_pinned_note_paths, pins);
    assert_eq!(after.vault_root.as_deref(), Some(text(&vault).as_str()));
}

#[tokio::test]
async fn a_session_log_path_outside_the_vault_is_refused() {
    let (ig, vault) = world();
    let repo_file = ig.gf.root().join("repo-W1").join("CLAUDE.md");
    let before = stored(&ig, "W1").unwrap();

    let out = config_set(&ig, json!({"session_log_path": text(&repo_file)})).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(
        out["error"]["message"]
            .to_string()
            .contains("session_log_path")
    );
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(
        stored(&ig, "W1").unwrap().session_log_path,
        before.session_log_path
    );
    assert!(vault.exists());
}

#[tokio::test]
async fn a_dot_dot_escape_is_refused() {
    let (ig, vault) = world();
    let repo = ig.gf.root().join("repo-W1");
    let escaping = format!("{}/../repo-W1", text(&vault));
    assert!(repo.exists());

    let out = config_set(&ig, json!({"moc_path": escaping})).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(stored(&ig, "W1").unwrap().moc_path, None);
}

#[tokio::test]
async fn folder_fields_accept_folders() {
    let (ig, vault) = world_with(FREE);
    let mocs = vault.join("MOCs");
    let templates = vault.join("Templates");
    std::fs::create_dir_all(&mocs).unwrap();
    std::fs::create_dir_all(&templates).unwrap();

    let out = config_set(
        &ig,
        json!({"moc_path": text(&mocs), "templates_path": text(&templates)}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    let after = stored(&ig, "W1").unwrap();
    assert_eq!(after.moc_path.as_deref(), Some(text(&mocs).as_str()));
    assert_eq!(
        after.templates_path.as_deref(),
        Some(text(&templates).as_str())
    );
}

#[tokio::test]
async fn a_relative_search_subdir_with_dot_dot_is_refused() {
    let (ig, _vault) = world();

    let out = config_set(&ig, json!({"search_subdir": "../repo"})).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(
        out["error"]["message"]
            .to_string()
            .contains("search_subdir")
    );
    assert_eq!(stored(&ig, "W1").unwrap().search_subdir, None);
}

#[tokio::test]
async fn a_stored_value_outside_the_vault_does_not_block_an_unrelated_change() {
    let (ig, _vault) = world_with(FREE);
    let outside = ig.gf.root().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    store(&ig, |config| config.moc_path = Some(text(&outside)));

    let out = config_set(&ig, json!({"render_wikilinks": false})).await;

    assert_eq!(out["ok"], true, "{out}");
    let after = stored(&ig, "W1").unwrap();
    assert!(!after.render_wikilinks);
    assert_eq!(after.moc_path.as_deref(), Some(text(&outside).as_str()));
}

#[tokio::test]
async fn the_vault_root_changes_during_the_dialog() {
    let (ig, vault) = world();
    let mocs = vault.join("MOCs");
    std::fs::create_dir_all(&mocs).unwrap();
    let moved = ig.gf.root().join("moved-vault");
    std::fs::create_dir_all(&moved).unwrap();
    let ctx = ig.gf.env.ctx.clone();
    let new_root = text(&moved);
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            let config = ObsidianConfig {
                vault_root: Some(new_root),
                ..ObsidianConfig::defaults()
            };
            ctx.with_db(|db| db.upsert_obsidian_config("W1", &config))
                .unwrap();
        }),
        ConfirmOutcome::Allow,
    ));

    let out = config_set(&ig, json!({"moc_path": text(&mocs)})).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    let after = stored(&ig, "W1").unwrap();
    assert_eq!(after.moc_path, None);
    assert_eq!(after.vault_root.as_deref(), Some(text(&moved).as_str()));
}

#[tokio::test]
async fn pin_outside_the_vault() {
    let (ig, _vault) = world();
    let outside = ig.gf.root().join("outside.md");
    write_file(&outside, "not in the vault");

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.pin",
            json!({"session_id": "S1", "path": text(&outside)}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    let session = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.find_session("S1"))
        .unwrap()
        .unwrap();
    assert!(session.pinned_note_paths.is_empty());
}

#[tokio::test]
async fn unknown_config_field_rejected() {
    let (ig, _vault) = world_with(FREE);

    let out = config_set(
        &ig,
        json!({"render_wikilinks": false, "vault_colour": "red"}),
    )
    .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(
        stored(&ig, "W1").unwrap().render_wikilinks,
        "nothing may change"
    );
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn each_path_field_is_checked_by_its_type() {
    let (ig, vault) = world_with(FREE);
    let cases = [
        ("session_log_path", json!(text(&vault.join("log.txt")))),
        (
            "quick_capture_path",
            json!(text(&vault.join("capture.txt"))),
        ),
        ("moc_path", json!(text(&vault.join(".obsidian/mocs")))),
        ("templates_path", json!(text(&vault.join(".git/templates")))),
        ("search_subdir", json!("/absolute/folder")),
        ("search_subdir", json!(".obsidian/plugins")),
        (
            "default_pinned_note_paths",
            json!([text(&vault.join("n.txt"))]),
        ),
        ("default_pinned_note_paths", json!(["../escape.md"])),
    ];

    for (field, value) in cases {
        let out = config_set(&ig, json!({ field: value.clone() })).await;

        assert_eq!(reason(&out), "path_denied", "{field}={value}: {out}");
        assert!(
            out["error"]["message"].to_string().contains(field),
            "{field}: {out}"
        );
    }
    let after = stored(&ig, "W1").unwrap();
    assert_eq!(after.session_log_path, None);
    assert_eq!(after.moc_path, None);
    assert!(after.default_pinned_note_paths.is_empty());
}

#[tokio::test]
async fn a_note_path_without_an_extension_is_normalized_to_md() {
    let (ig, vault) = world_with(FREE);

    let out = config_set(&ig, json!({"session_log_path": text(&vault.join("Logs"))})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        stored(&ig, "W1").unwrap().session_log_path.as_deref(),
        Some(text(&vault.join("Logs.md")).as_str())
    );
}

#[tokio::test]
async fn shadowed_by_override_is_reported() {
    let (ig, vault) = world_with(FREE);
    let mocs = vault.join("MOCs");
    std::fs::create_dir_all(&mocs).unwrap();
    std::fs::write(
        ig.fake.paths.obsidian_override(),
        format!("moc_path = \"{}\"\n", text(&vault.join("Pinned-by-file"))),
    )
    .unwrap();

    let out = config_set(
        &ig,
        json!({"moc_path": text(&mocs), "render_wikilinks": false}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    let shadowed = out["result"]["shadowed_by_override"].to_string();
    assert!(shadowed.contains("moc_path"), "{out}");
    assert!(!shadowed.contains("render_wikilinks"), "{out}");
}

#[tokio::test]
async fn the_obsidian_global_override_points_at_nothing_in_every_test() {
    let (ig, _vault) = world();

    assert!(
        !ig.fake.paths.obsidian_override().exists(),
        "a test would read a real override file"
    );
    let out = ig
        .run(
            &caller("S1"),
            "obsidian.config-get",
            json!({"workspace_id": "W1"}),
        )
        .await;
    assert_eq!(out["ok"], true, "{out}");
    assert!(
        !out["result"].to_string().contains("shadowed_by_override"),
        "{out}"
    );
}

#[tokio::test]
async fn a_dot_directory_vault_root_is_refused() {
    let (ig, _vault) = world_with(FREE);
    let hidden = ig.gf.dirs.home.join(".agents");
    std::fs::create_dir_all(&hidden).unwrap();
    store(&ig, |config| {
        config.vault_root = Some(text(&hidden));
        config.quick_capture_path = Some(text(&hidden.join("Quick.md")));
    });

    let capture = ig
        .run(
            &caller("S1"),
            "obsidian.quick-capture",
            json!({"workspace_id": "W1", "text": "x"}),
        )
        .await;
    let set = config_set(&ig, json!({"vault_root": text(&hidden)})).await;

    assert_eq!(reason(&capture), "path_denied", "{capture}");
    assert_eq!(reason(&set), "path_denied", "{set}");
    assert!(!hidden.join("Quick.md").exists(), "a file was written");
}

#[tokio::test]
async fn quick_capture_appends_in_the_vault() {
    let (ig, vault) = world();
    let quick = vault.join("Quick.md");
    write_file(&quick, "# Quick\n");
    store(&ig, |config| config.quick_capture_path = Some(text(&quick)));

    let first = ig
        .run(
            &caller("S1"),
            "obsidian.quick-capture",
            json!({"workspace_id": "W1", "text": "idea"}),
        )
        .await;
    let second = ig
        .run(
            &caller("S1"),
            "obsidian.quick-capture",
            json!({"workspace_id": "W1", "text": "another idea"}),
        )
        .await;

    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(second["ok"], true, "{second}");
    let body = std::fs::read_to_string(&quick).unwrap();
    assert!(body.starts_with("# Quick\n"), "{body}");
    assert!(body.contains("idea"), "{body}");
    assert!(
        body.trim_end().ends_with("another idea\n\n#nergal-inbox"),
        "{body}"
    );
    assert!(first["result"].to_string().contains("Quick.md"), "{first}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn project_note_never_overwrites() {
    let (ig, vault) = world();
    let target = vault.join("Projects/Alpha/index.md");
    write_file(&target, "keep me");

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.create-project-note",
            json!({"workspace_id": "W1", "target_path": "Projects/Alpha/index.md"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["created"], false, "{out}");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep me");

    let fresh = ig
        .run(
            &caller("S1"),
            "obsidian.create-project-note",
            json!({"workspace_id": "W1", "target_path": "Projects/Beta/index.md"}),
        )
        .await;
    assert_eq!(fresh["result"]["created"], true, "{fresh}");
    assert!(vault.join("Projects/Beta/index.md").exists());
}

#[tokio::test]
async fn project_note_never_touches_the_config() {
    let (ig, _vault) = world();
    ig.gf.workspace("W2");

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.create-project-note",
            json!({"workspace_id": "W2", "target_path": "Projects/Beta/index.md"}),
        )
        .await;
    let with_layout = ig
        .run(
            &caller("S1"),
            "obsidian.create-project-note",
            json!({
                "workspace_id": "W1",
                "target_path": "Projects/Gamma/index.md",
                "suggested_layout": true,
            }),
        )
        .await;

    assert_eq!(reason(&out), "no_vault", "{out}");
    assert!(
        stored(&ig, "W2").is_none(),
        "the stored config of W2 was created"
    );
    assert_eq!(reason(&with_layout), "invalid_args", "{with_layout}");
}

#[tokio::test]
async fn obsidian_templates_rewatches_once() {
    let (ig, vault) = world_with(FREE);
    let templates = vault.join("Templates");
    write_file(&templates.join("daily.md"), "# Daily");
    store(&ig, |config| config.templates_path = Some(text(&templates)));

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.templates",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"].to_string().contains("daily"), "{out}");
    assert_eq!(
        ig.fake.app.template_rewatches(),
        vec![Some(templates)],
        "the watcher must be rebuilt once, on the configured folder"
    );
}

#[tokio::test]
async fn obsidian_reinject_note_pastes_without_enter() {
    let (ig, vault) = world();
    write_file(&vault.join("Pinned.md"), "remember the pinned body");

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.reinject-note",
            json!({"session_id": "S1", "path": text(&vault.join("Pinned.md"))}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let pastes = ig.fake.pty.pastes.lock().unwrap().clone();
    assert_eq!(pastes.len(), 1, "{pastes:?}");
    let (session, pasted, submitted) = &pastes[0];
    assert_eq!(session, "S1");
    assert!(pasted.contains("remember the pinned body"), "{pasted}");
    assert!(!submitted, "the paste must not press Enter");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn reinject_refuses_a_note_outside_the_vault() {
    let (ig, _vault) = world();
    let outside = ig.gf.root().join("outside.md");
    write_file(&outside, "not in the vault");
    set_root(&ig, &ig.gf.root().join("vault"));

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.reinject-note",
            json!({"session_id": "S1", "path": text(&outside)}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(ig.fake.pty.pastes.lock().unwrap().is_empty());
}
