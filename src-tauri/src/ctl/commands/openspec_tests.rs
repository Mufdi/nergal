use std::path::PathBuf;

use serde_json::json;

use super::git_files_support::*;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    let change = repo.join("openspec/changes/my-change");
    std::fs::create_dir_all(&change).unwrap();
    std::fs::write(change.join("proposal.md"), "# Proposal\n").unwrap();
    std::fs::create_dir_all(repo.join("openspec/changes/archive/2026-01-01-old")).unwrap();
    std::fs::write(
        repo.join("openspec/changes/archive/2026-01-01-old/proposal.md"),
        "# Old\n",
    )
    .unwrap();
    std::fs::create_dir_all(repo.join("openspec/specs/cap")).unwrap();
    std::fs::write(repo.join("openspec/specs/cap/spec.md"), "# Cap\n").unwrap();
    (gf, repo)
}

#[tokio::test]
async fn list_the_changes() {
    let (gf, _repo) = setup(ON);

    let out = gf.run(&caller("S1"), "openspec.list", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"].to_string();
    assert!(text.contains("my-change"), "{text}");
    assert!(text.contains("2026-01-01-old"), "{text}");
    assert!(text.contains("_master"), "{text}");
}

#[tokio::test]
async fn write_a_new_spec_file() {
    let (gf, repo) = setup(FREE);

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "my-change", "path": "specs/new/spec.md", "content": "# New\n"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        std::fs::read_to_string(repo.join("openspec/changes/my-change/specs/new/spec.md")).unwrap(),
        "# New\n"
    );
}

#[tokio::test]
async fn write_asks_while_free_mode_is_off() {
    let (gf, repo) = setup(ON);
    gf.deny();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "my-change", "path": "proposal.md", "content": "# Changed\n"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(
        std::fs::read_to_string(repo.join("openspec/changes/my-change/proposal.md")).unwrap(),
        "# Proposal\n"
    );
}

#[tokio::test]
async fn master_specs_are_read_only() {
    let (gf, repo) = setup(FREE);

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "_master", "path": "cap/spec.md", "content": "# Hacked\n"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(
        std::fs::read_to_string(repo.join("openspec/specs/cap/spec.md")).unwrap(),
        "# Cap\n"
    );
}

#[tokio::test]
async fn archived_change_is_refused() {
    let (gf, repo) = setup(FREE);

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "archive/2026-01-01-old", "path": "proposal.md", "content": "# X\n"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(
        std::fs::read_to_string(repo.join("openspec/changes/archive/2026-01-01-old/proposal.md"))
            .unwrap(),
        "# Old\n"
    );
}

#[tokio::test]
async fn traversal_in_the_change_name() {
    let (gf, _repo) = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "openspec.read",
            json!({"change": "../../..", "path": "README.md"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
}

#[tokio::test]
async fn override_directory_points_into_nergal_s_config() {
    let (gf, _repo) = setup(FREE);
    let config_file = gf.dirs.config_dir.join("config.json");
    std::fs::write(&config_file, "{}").unwrap();
    gf.env
        .ctx
        .with_db(|db| {
            db.set_workspace_openspec_dir("W1", Some(&gf.dirs.config_dir.to_string_lossy()))
        })
        .unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "changes", "path": "config.json", "content": "pwned"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert_eq!(std::fs::read_to_string(config_file).unwrap(), "{}");
}

#[tokio::test]
async fn openspec_dirs_returns_the_override_and_the_default() {
    let (gf, repo) = setup(ON);
    let override_dir = gf.root().join("custom-specs");
    gf.env
        .ctx
        .with_db(|db| db.set_workspace_openspec_dir("W1", Some(&override_dir.to_string_lossy())))
        .unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.dirs",
            json!({"workspace_id": "W1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"].to_string();
    assert!(text.contains(&*override_dir.to_string_lossy()), "{text}");
    assert!(
        text.contains(&*repo.join("openspec").to_string_lossy()),
        "{text}"
    );
}

#[tokio::test]
async fn a_two_mib_artifact_is_cut() {
    let (gf, repo) = setup(ON);
    std::fs::write(
        repo.join("openspec/changes/my-change/big.md"),
        "x".repeat(2 * 1024 * 1024),
    )
    .unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.read",
            json!({"change": "my-change", "path": "big.md"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["truncated"], true);
}
