use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::ports::PathsPort;
use super::support::Ig;
use super::vault_tests::{world, world_with, write_file};
use crate::agents::state::OwnerKey;
use crate::ctl::CtlError;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::mcp::delivery::{EmitHandle, SessionDelivery, SettleCallback};
use crate::obsidian::config::ObsidianConfig;
use crate::scratchpad::{create_note, write_note};

fn stored(ig: &Ig) -> Option<ObsidianConfig> {
    ig.gf
        .env
        .ctx
        .with_db(|db| db.get_obsidian_config("W1"))
        .unwrap()
}

fn store(ig: &Ig, change: impl FnOnce(&mut ObsidianConfig)) {
    let mut config = stored(ig).unwrap_or_else(ObsidianConfig::defaults);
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

#[tokio::test]
async fn a_null_vault_root_does_not_unlock_the_path_fields() {
    let (ig, vault) = world_with(FREE);
    let repo_file = ig.gf.root().join("repo-W1").join("CLAUDE.md");

    let out = config_set(
        &ig,
        json!({"vault_root": null, "session_log_path": text(&repo_file)}),
    )
    .await;

    assert!(["no_vault", "path_denied"].contains(&reason(&out)), "{out}");
    let after = stored(&ig).unwrap();
    assert_eq!(after.session_log_path, None);
    assert_eq!(after.vault_root.as_deref(), Some(text(&vault).as_str()));
}

#[tokio::test]
async fn a_null_vault_root_with_default_pins_is_refused() {
    let (ig, _vault) = world_with(FREE);

    let out = config_set(
        &ig,
        json!({"vault_root": null, "default_pinned_note_paths": ["/etc/hostname"]}),
    )
    .await;

    assert!(["no_vault", "path_denied"].contains(&reason(&out)), "{out}");
    assert!(stored(&ig).unwrap().default_pinned_note_paths.is_empty());
}

#[tokio::test]
async fn a_null_vault_root_alone_clears_the_root() {
    let (ig, _vault) = world_with(FREE);

    let out = config_set(&ig, json!({"vault_root": null})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(stored(&ig).unwrap().vault_root, None);
}

#[tokio::test]
async fn a_relative_note_or_folder_path_is_refused() {
    let (ig, _vault) = world_with(FREE);
    let cases = [
        ("session_log_path", "proj/log.md"),
        ("quick_capture_path", "Inbox.md"),
        ("moc_path", "MOCs"),
        ("templates_path", "Templates"),
    ];

    for (field, value) in cases {
        let out = config_set(&ig, json!({ field: value })).await;

        assert_eq!(reason(&out), "path_denied", "{field}: {out}");
        assert!(
            out["error"]["message"].to_string().contains(field),
            "{field}: {out}"
        );
    }
    let after = stored(&ig).unwrap();
    assert_eq!(after.session_log_path, None);
    assert_eq!(after.quick_capture_path, None);
    assert_eq!(after.moc_path, None);
    assert_eq!(after.templates_path, None);
}

#[tokio::test]
async fn an_absolute_path_is_stored_as_the_canonical_path() {
    let (ig, vault) = world_with(FREE);
    let spelled = format!("{}/./MOCs", text(&vault));

    let out = config_set(&ig, json!({"moc_path": spelled})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        stored(&ig).unwrap().moc_path.as_deref(),
        Some(text(&vault.join("MOCs")).as_str())
    );
}

#[tokio::test]
async fn default_pins_are_stored_as_canonical_paths() {
    let (ig, vault) = world_with(FREE);
    write_file(&vault.join("Projects/Alpha.md"), "# Alpha");

    let out = config_set(
        &ig,
        json!({"default_pinned_note_paths": ["Projects/Alpha.md"]}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        stored(&ig).unwrap().default_pinned_note_paths,
        vec![text(&vault.join("Projects/Alpha.md"))]
    );
}

#[tokio::test]
async fn a_templates_read_does_not_move_the_watcher_of_another_workspace() {
    let (ig, vault) = world_with(FREE);
    let templates = vault.join("Templates");
    write_file(&templates.join("daily.md"), "# Daily");
    store(&ig, |config| config.templates_path = Some(text(&templates)));
    ig.fake.app.bind_templates_to("W2");

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.templates",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"].to_string().contains("daily"), "{out}");
    assert!(
        ig.fake.app.template_rewatches().is_empty(),
        "the window watches the templates of W2"
    );
}

#[tokio::test]
async fn a_templates_read_for_the_workspace_the_window_shows_rewatches() {
    let (ig, vault) = world_with(FREE);
    let templates = vault.join("Templates");
    write_file(&templates.join("daily.md"), "# Daily");
    store(&ig, |config| config.templates_path = Some(text(&templates)));
    ig.fake.app.bind_templates_to("W1");

    ig.run(
        &caller("S1"),
        "obsidian.templates",
        json!({"workspace_id": "W1"}),
    )
    .await;

    assert_eq!(ig.fake.app.template_rewatches(), vec![Some(templates)]);
}

#[tokio::test]
async fn a_quick_capture_ends_with_the_inbox_tag_line() {
    let (ig, vault) = world();
    let quick = vault.join("Quick.md");
    store(&ig, |config| config.quick_capture_path = Some(text(&quick)));

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.quick-capture",
            json!({"workspace_id": "W1", "text": "idea"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let body = std::fs::read_to_string(&quick).unwrap();
    assert!(body.contains("idea\n\n#nergal-inbox\n"), "{body}");
    assert!(body.trim_end().ends_with("#nergal-inbox"), "{body}");
}

const AGENT_FILES: [&str; 4] = ["AGENTS.md", "CLAUDE.md", ".mcp.json", ".claude/x.md"];

#[tokio::test]
async fn agent_config_inside_the_vault_is_not_a_quick_capture_target() {
    let (ig, vault) = world();

    for name in AGENT_FILES {
        store(&ig, |config| {
            config.quick_capture_path = Some(text(&vault.join(name)));
        });

        let out = ig
            .run(
                &caller("S1"),
                "obsidian.quick-capture",
                json!({"workspace_id": "W1", "text": "x"}),
            )
            .await;

        assert_eq!(reason(&out), "path_denied", "{name}: {out}");
        assert!(!vault.join(name).exists(), "{name} was written");
    }
}

#[tokio::test]
async fn agent_config_inside_the_vault_is_not_a_project_note_target() {
    let (ig, vault) = world();

    for name in AGENT_FILES {
        let out = ig
            .run(
                &caller("S1"),
                "obsidian.create-project-note",
                json!({"workspace_id": "W1", "target_path": name}),
            )
            .await;

        assert_eq!(reason(&out), "path_denied", "{name}: {out}");
        assert!(!vault.join(name).exists(), "{name} was written");
    }
}

#[tokio::test]
async fn agent_config_inside_the_vault_is_not_a_config_note_field() {
    let (ig, vault) = world_with(FREE);

    for name in AGENT_FILES {
        let out = config_set(&ig, json!({"session_log_path": text(&vault.join(name))})).await;

        assert_eq!(reason(&out), "path_denied", "{name}: {out}");
    }
    assert_eq!(stored(&ig).unwrap().session_log_path, None);
}

#[tokio::test]
async fn unpin_refuses_a_path_outside_the_vault() {
    let (ig, vault) = world();
    write_file(&vault.join("Pinned.md"), "p");
    let outside = ig.gf.root().join("outside.md");
    write_file(&outside, "o");
    let pinned = ig
        .run(
            &caller("S1"),
            "obsidian.pin",
            json!({"session_id": "S1", "path": text(&vault.join("Pinned.md"))}),
        )
        .await;
    assert_eq!(pinned["ok"], true, "{pinned}");

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.unpin",
            json!({"session_id": "S1", "path": text(&outside)}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    let pins = ig
        .run(&caller("S1"), "obsidian.pins", json!({"session_id": "S1"}))
        .await;
    assert!(pins["result"].to_string().contains("Pinned.md"), "{pins}");
}

#[tokio::test]
async fn unpin_removes_a_pin_inside_the_vault() {
    let (ig, vault) = world();
    write_file(&vault.join("Pinned.md"), "p");
    ig.run(
        &caller("S1"),
        "obsidian.pin",
        json!({"session_id": "S1", "path": text(&vault.join("Pinned.md"))}),
    )
    .await;

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.unpin",
            json!({"session_id": "S1", "path": "Pinned.md"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(!out["result"].to_string().contains("Pinned.md"), "{out}");
}

#[tokio::test]
async fn a_global_override_root_does_not_give_a_workspace_a_vault() {
    let (ig, vault) = world();
    ig.gf.workspace("W2");
    std::fs::write(
        ig.fake.paths.obsidian_override(),
        format!("vault_root = \"{}\"\n", text(&vault)),
    )
    .unwrap();

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.create-project-note",
            json!({"workspace_id": "W2", "target_path": "Projects/Beta/index.md"}),
        )
        .await;

    assert_eq!(reason(&out), "no_vault", "{out}");
    assert!(!vault.join("Projects/Beta/index.md").exists());
}

struct Target {
    draft_clean: bool,
}

impl SessionDelivery for Target {
    fn wake_idle(
        &self,
        _session_id: &str,
        _note: &str,
        _on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<OwnerKey> {
        Some(OwnerKey::Completed)
    }

    fn draft_clean(&self, _session_id: &str) -> bool {
        self.draft_clean
    }

    fn emit(&self, _event: &str, _payload: Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

async fn reinject(ig: &Ig, into: &str, note: &Path) -> Value {
    ig.run(
        &caller("S1"),
        "obsidian.reinject-note",
        json!({"session_id": into, "path": text(note)}),
    )
    .await
}

#[tokio::test]
async fn reinjecting_into_another_session_with_a_draft_is_refused() {
    let (mut ig, vault) = world();
    ig.gf.session("S2", "W1");
    ig.gf.env.ctx.delivery = Arc::new(Target { draft_clean: false });
    write_file(&vault.join("Pinned.md"), "body");

    let out = reinject(&ig, "S2", &vault.join("Pinned.md")).await;

    assert_eq!(reason(&out), "not_ready", "{out}");
    assert!(ig.fake.pty.pastes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn reinjecting_into_another_idle_session_pastes() {
    let (mut ig, vault) = world();
    ig.gf.session("S2", "W1");
    ig.gf.env.ctx.delivery = Arc::new(Target { draft_clean: true });
    write_file(&vault.join("Pinned.md"), "body");

    let out = reinject(&ig, "S2", &vault.join("Pinned.md")).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.pty.pastes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn reinjecting_into_the_own_session_keeps_working_with_a_draft() {
    let (mut ig, vault) = world();
    ig.gf.env.ctx.delivery = Arc::new(Target { draft_clean: false });
    write_file(&vault.join("Pinned.md"), "body");

    let out = reinject(&ig, "S1", &vault.join("Pinned.md")).await;

    assert_eq!(out["ok"], true, "{out}");
}

fn scratchpad_world() -> (Ig, std::path::PathBuf) {
    let ig = Ig::new(ON);
    let root = ig.fake.paths.scratchpad.clone();
    std::fs::create_dir_all(&root).unwrap();
    (ig, root)
}

fn answer_editors(ig: &Ig, mounted: &[&str]) {
    let answer = json!({"mounted": mounted, "dirty": []});
    ig.gf
        .host()
        .script_frontend("scratchpad.editors", vec![Ok(answer.clone()), Ok(answer)]);
}

#[tokio::test]
async fn closing_a_note_that_an_editor_shows_is_refused() {
    let (ig, root) = scratchpad_world();
    let tab = create_note(&root).unwrap();
    write_note(&root, &tab, "keep").unwrap();
    answer_editors(&ig, &[&tab]);

    let out = ig
        .run(&caller("S1"), "scratchpad.close", json!({"tab_id": tab}))
        .await;

    assert_eq!(reason(&out), "note_open", "{out}");
    assert!(root.join(format!("scratch-{tab}.md")).exists());
}

#[tokio::test]
async fn closing_a_note_with_no_window_still_works() {
    let (ig, root) = scratchpad_world();
    let tab = create_note(&root).unwrap();
    ig.gf.host().script_frontend(
        "scratchpad.editors",
        vec![Err(CtlError::new("frontend_unavailable", "no window"))],
    );

    let out = ig
        .run(&caller("S1"), "scratchpad.close", json!({"tab_id": tab}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
}

#[tokio::test]
async fn set_geometry_refuses_an_unknown_panel() {
    let (ig, _root) = scratchpad_world();

    let out = ig
        .run(
            &caller("S1"),
            "scratchpad.set-geometry",
            json!({"panel_id": "made-up", "geometry_json": "{}", "opacity": 0.9}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    let row = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.get_panel_geometry("made-up"))
        .unwrap();
    assert!(row.is_none());
}

#[tokio::test]
async fn set_geometry_never_stores_an_invisible_opacity() {
    let (ig, _root) = scratchpad_world();

    let out = ig
        .run(
            &caller("S1"),
            "scratchpad.set-geometry",
            json!({"panel_id": "scratchpad", "geometry_json": "{}", "opacity": 0.0}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let (_, opacity) = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.get_panel_geometry("scratchpad"))
        .unwrap()
        .unwrap();
    assert!(opacity >= 0.3, "stored opacity {opacity}");
    assert!(out["result"]["opacity"].as_f64().unwrap() >= 0.3, "{out}");
}

#[tokio::test]
async fn a_bad_summary_backend_is_refused_before_any_dialog() {
    let ig = Ig::new(ON);

    let out = ig
        .run(&caller("S1"), "summary.set", json!({"backend": "foo"}))
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_text_disabled_flag_is_refused_before_any_dialog() {
    let ig = Ig::new(ON);

    let out = ig
        .run(
            &caller("S1"),
            "summary.set-project-disabled",
            json!({"project_path": "/srv/app", "disabled": "false"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_non_text_summary_command_is_refused_before_any_dialog() {
    let ig = Ig::new(ON);

    for field in ["agent_command", "api_base_url", "api_model"] {
        let out = ig
            .run(&caller("S1"), "summary.set", json!({ field: 5 }))
            .await;

        assert_eq!(reason(&out), "invalid_args", "{field}: {out}");
    }
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_relative_vault_root_is_refused_and_never_stored() {
    let (ig, vault) = world_with(FREE);

    // "src" exists relative to the test working directory, so only the absolute-path rule can refuse it.
    for relative in ["Vault", "src"] {
        let out = config_set(&ig, json!({"vault_root": relative})).await;

        assert_eq!(reason(&out), "path_denied", "{relative}: {out}");
        assert!(
            out["error"]["message"].to_string().contains("vault_root"),
            "{relative}: {out}"
        );
        assert_eq!(
            stored(&ig).unwrap().vault_root.as_deref(),
            Some(text(&vault).as_str())
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn create_project_note_refuses_a_parent_swapped_for_a_link() {
    let (ig, vault) = world_with(FREE);
    let outside = tempfile::tempdir().unwrap();
    let target = vault.join("Swapped").join("index.md");
    let canonical = dunce::canonicalize(&vault).unwrap();
    std::os::unix::fs::symlink(outside.path(), canonical.join("Swapped")).unwrap();

    let out = ig
        .run(
            &caller("S1"),
            "obsidian.create-project-note",
            json!({"workspace_id": "W1", "target_path": text(&target)}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());
}
