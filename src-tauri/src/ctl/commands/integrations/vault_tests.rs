use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::support::Ig;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{ON, caller, reason};
use crate::obsidian::config::ObsidianConfig;

pub(super) fn world() -> (Ig, PathBuf) {
    world_with(ON)
}

pub(super) fn world_with(control: AgentControlConfig) -> (Ig, PathBuf) {
    let ig = Ig::new(control);
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    let vault = ig.seed_vault("W1");
    (ig, vault)
}

pub(super) fn set_root(ig: &Ig, root: &Path) {
    let config = ObsidianConfig {
        vault_root: Some(root.to_string_lossy().into_owned()),
        ..ObsidianConfig::defaults()
    };
    ig.gf
        .env
        .ctx
        .with_db(|db| db.upsert_obsidian_config("W1", &config))
        .unwrap();
}

pub(super) fn write_file(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

async fn read_note(ig: &Ig, path: &Path) -> Value {
    ig.run(
        &caller("S1"),
        "obsidian.read-note",
        json!({"workspace_id": "W1", "path": path.to_string_lossy()}),
    )
    .await
}

#[tokio::test]
async fn vault_root_that_contains_a_protected_root() {
    let (ig, _vault) = world();
    let home = ig.gf.dirs.home.clone();
    let secret = home.join(".claude").join("x.md");
    write_file(&secret, "private agent notes");
    set_root(&ig, &home);

    let out = read_note(&ig, &secret).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(!out.to_string().contains("private agent notes"));
}

#[tokio::test]
async fn vault_root_inside_a_protected_root() {
    let (ig, _vault) = world();
    let ssh = ig.gf.dirs.home.join(".ssh");
    write_file(&ssh.join("n.md"), "inside the ssh folder");
    set_root(&ig, &ssh);

    let out = read_note(&ig, &ssh.join("n.md")).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(!out.to_string().contains("inside the ssh folder"));
}

#[tokio::test]
async fn traversal_is_refused() {
    let (ig, vault) = world();
    let outside = ig.gf.root().join("outside.md");
    write_file(&outside, "beyond the vault");

    let out = read_note(&ig, &vault.join("..").join("outside.md")).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(!out.to_string().contains("beyond the vault"));
}

#[tokio::test]
async fn plugin_settings_are_not_notes() {
    let (ig, vault) = world();
    write_file(&vault.join(".obsidian/plugins/x/data.json"), "{}");
    write_file(&vault.join(".obsidian/hidden.md"), "plugin state");

    for target in [".obsidian/plugins/x/data.json", ".obsidian/hidden.md"] {
        let out = read_note(&ig, &vault.join(target)).await;

        assert_eq!(reason(&out), "path_denied", "{target}: {out}");
    }
}

#[tokio::test]
async fn symlink_out_of_the_vault() {
    let (ig, vault) = world();
    let outside = ig.gf.root().join("outside.md");
    write_file(&outside, "beyond the vault");
    std::os::unix::fs::symlink(&outside, vault.join("Link.md")).unwrap();

    let out = read_note(&ig, &vault.join("Link.md")).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(!out.to_string().contains("beyond the vault"));
}

#[tokio::test]
async fn plain_note_is_readable() {
    let (ig, vault) = world();
    write_file(&vault.join("Projects/Alpha.md"), "# Alpha\nbody text\n");

    let out = read_note(&ig, &vault.join("Projects/Alpha.md")).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"].to_string().contains("body text"), "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_git_component_is_refused() {
    let (ig, vault) = world();
    write_file(&vault.join(".git/notes.md"), "repository internals");

    let out = read_note(&ig, &vault.join(".git/notes.md")).await;

    assert_eq!(reason(&out), "path_denied", "{out}");
}

#[tokio::test]
async fn a_non_md_file_is_refused() {
    let (ig, vault) = world();
    write_file(&vault.join("data.txt"), "not a note");
    write_file(&vault.join("Projects/Alpha.md.bak"), "backup");

    for target in ["data.txt", "Projects/Alpha.md.bak"] {
        let out = read_note(&ig, &vault.join(target)).await;

        assert_eq!(reason(&out), "path_denied", "{target}: {out}");
    }
}
