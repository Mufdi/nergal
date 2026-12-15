use std::path::PathBuf;

use serde_json::json;

use super::git_files_support::*;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    (gf, repo)
}

#[cfg(unix)]
#[tokio::test]
async fn file_write_through_a_dangling_symlink_is_refused() {
    let (gf, repo) = setup(FREE);
    std::os::unix::fs::symlink(".claude/settings.local.json", repo.join("notes.md")).unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": "notes.md", "content": "{\"hooks\":{}}"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(!repo.join(".claude/settings.local.json").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn openspec_write_through_a_dangling_symlink_is_refused() {
    let (gf, repo) = setup(FREE);
    let change = repo.join("openspec/changes/x");
    std::fs::create_dir_all(&change).unwrap();
    let target = repo.join("created-by-the-symlink.md");
    std::os::unix::fs::symlink(&target, change.join("proposal.md")).unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "x", "path": "proposal.md", "content": "# X\n"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert!(!target.exists());
}

#[cfg(unix)]
#[tokio::test]
async fn conflict_resolve_through_a_dangling_symlink_is_refused() {
    let (gf, repo) = setup(FREE);
    std::os::unix::fs::symlink("elsewhere.txt", repo.join("link.txt")).unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "conflict.resolve",
            json!({"path": "link.txt", "merged": "x\n"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert!(!repo.join("elsewhere.txt").exists());
}

#[tokio::test]
async fn a_write_into_another_sessions_agent_config_is_refused() {
    let (gf, repo) = setup(FREE);
    let nested = repo.join(".worktrees/nergal/x");
    std::fs::create_dir_all(&nested).unwrap();

    for path in [
        ".worktrees/nergal/x/.claude/settings.json",
        ".worktrees/nergal/x/CLAUDE.md",
        ".worktrees/nergal/x/.mcp.json",
    ] {
        let out = gf
            .run(
                &caller("S1"),
                "file.write",
                json!({"path": path, "content": "x"}),
            )
            .await;

        assert_eq!(reason(&out), "path_denied", "{path}: {out}");
    }
    assert!(!nested.join(".claude").exists());
    assert!(!nested.join("CLAUDE.md").exists());
}

#[tokio::test]
async fn openspec_write_refuses_before_the_dialog_and_shows_the_artifact() {
    let (gf, repo) = setup(ON);
    let change = repo.join("openspec/changes/my-change");
    std::fs::create_dir_all(&change).unwrap();

    let master = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "_master", "path": "cap/spec.md", "content": "x"}),
        )
        .await;
    assert_eq!(reason(&master), "failed", "{master}");
    assert_eq!(gf.prompts(), 0, "a call that cannot succeed does not ask");

    gf.deny();
    let denied = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "my-change", "path": "proposal.md", "content": "# P\n"}),
        )
        .await;
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    let details = format!("{:?}", gf.details(0));
    assert!(details.contains("my-change/proposal.md"), "{details}");
}

#[tokio::test]
async fn openspec_write_with_the_override_in_nergals_config_asks_nothing() {
    let (gf, _repo) = setup(ON);
    gf.env
        .ctx
        .with_db(|db| {
            db.set_workspace_openspec_dir("W1", Some(&gf.dirs.config_dir.to_string_lossy()))
        })
        .unwrap();
    std::fs::create_dir_all(gf.dirs.config_dir.join("changes/x")).unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "x", "path": "config.json", "content": "{}"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn a_dot_prefix_does_not_skip_the_archive_check() {
    let (gf, repo) = setup(FREE);
    let archived = repo.join("openspec/changes/archive/2026-01-01-old");
    std::fs::create_dir_all(&archived).unwrap();
    std::fs::write(archived.join("proposal.md"), "# Old\n").unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "openspec.write",
            json!({"change": "./archive/2026-01-01-old", "path": "proposal.md", "content": "# X\n"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(
        std::fs::read_to_string(archived.join("proposal.md")).unwrap(),
        "# Old\n"
    );
}

#[tokio::test]
async fn the_webview_openspec_write_still_reaches_an_archived_change() {
    assert!(crate::commands::openspec::is_archived_change("./archive/x"));
    let dir = tempfile::tempdir().unwrap();
    let openspec = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(openspec.join("changes/archive/x")).unwrap();

    let path =
        crate::commands::openspec::writable_artifact_path(&openspec, "archive/x", "proposal.md");

    assert!(path.is_ok(), "{path:?}");
}
