use std::path::PathBuf;

use serde_json::json;

use super::git_files_support::*;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    (gf, repo)
}

#[tokio::test]
async fn read_inside_the_worktree() {
    let (gf, repo) = setup(ON);
    std::fs::write(repo.join("notes.txt"), "hello\n").unwrap();

    let out = gf
        .run(&caller("S1"), "file.read", json!({"path": "notes.txt"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["content"], "hello\n");
    assert_eq!(out["result"]["truncated"], false);
}

#[tokio::test]
async fn read_a_large_file_in_pages() {
    let (gf, repo) = setup(ON);
    std::fs::write(repo.join("big.txt"), "a".repeat(1_572_864)).unwrap();

    let first = gf
        .run(&caller("S1"), "file.read", json!({"path": "big.txt"}))
        .await;
    let next = first["result"]["next_offset"].as_u64().unwrap_or_default();
    let second = gf
        .run(
            &caller("S1"),
            "file.read",
            json!({"path": "big.txt", "offset": next}),
        )
        .await;

    assert_eq!(first["result"]["truncated"], true, "{first}");
    assert_eq!(
        first["result"]["content"].as_str().map(str::len),
        Some(1_048_576)
    );
    assert_eq!(second["result"]["truncated"], false, "{second}");
    assert_eq!(
        second["result"]["content"].as_str().map(str::len),
        Some(1_572_864 - 1_048_576)
    );
}

#[tokio::test]
async fn binary_file() {
    let (gf, repo) = setup(ON);
    std::fs::write(repo.join("blob.bin"), [0u8, 159, 146, 150]).unwrap();

    let out = gf
        .run(&caller("S1"), "file.read", json!({"path": "blob.bin"}))
        .await;

    assert_eq!(reason(&out), "not_text", "{out}");
}

#[tokio::test]
async fn write_asks_while_free_mode_is_off() {
    let (gf, repo) = setup(ON);
    gf.deny();
    let denied = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": "new/dir/a.txt", "content": "x"}),
        )
        .await;
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert!(!repo.join("new").exists());

    let (gf, repo) = setup(ON);
    gf.allow();
    let allowed = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": "new/dir/a.txt", "content": "x"}),
        )
        .await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(
        std::fs::read_to_string(repo.join("new/dir/a.txt")).unwrap(),
        "x"
    );
}

#[tokio::test]
async fn write_too_large() {
    let (gf, repo) = setup(FREE);
    std::fs::write(repo.join("keep.txt"), "kept").unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": "keep.txt", "content": "x".repeat(3 * 1024 * 1024)}),
        )
        .await;

    assert_eq!(reason(&out), "too_large", "{out}");
    assert_eq!(
        std::fs::read_to_string(repo.join("keep.txt")).unwrap(),
        "kept"
    );
}

#[tokio::test]
async fn search() {
    let (gf, repo) = setup(ON);
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::create_dir_all(repo.join("node_modules/pkg")).unwrap();
    std::fs::write(repo.join("src/Button.tsx"), "x").unwrap();
    std::fs::write(repo.join("src/button.md"), "x").unwrap();
    std::fs::write(repo.join("node_modules/pkg/button.js"), "x").unwrap();

    let out = gf
        .run(&caller("S1"), "file.search", json!({"query": "button"}))
        .await;

    let text = out["result"].to_string();
    assert!(
        text.contains("Button.tsx") && text.contains("button.md"),
        "{text}"
    );
    assert!(!text.contains("node_modules"), "{text}");
}

#[tokio::test]
async fn file_list_skips_dot_entries_and_returns_relative_paths() {
    let (gf, repo) = setup(ON);
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::write(repo.join("src/a.rs"), "x").unwrap();
    std::fs::write(repo.join(".hidden"), "x").unwrap();

    let out = gf
        .run(&caller("S1"), "file.list", json!({"path": "."}))
        .await;

    let text = out["result"].to_string();
    assert!(text.contains("src"), "{text}");
    assert!(!text.contains(".hidden"), "{text}");
    assert!(!text.contains(&*repo.to_string_lossy()), "{text}");
}

#[tokio::test]
async fn open_in_an_unknown_editor() {
    let (gf, _repo) = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "file.open-in-editor",
            json!({"editor_id": "rm", "path": "a.txt"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_editor", "{out}");
}

#[tokio::test]
async fn file_editors_lists_the_known_editors() {
    let (gf, _repo) = setup(ON);

    let out = gf.run(&caller("S1"), "file.editors", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let editors = out["result"]["editors"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        editors
            .iter()
            .any(|e| e["id"] == "code" && e["available"].is_boolean())
    );
}

#[tokio::test]
async fn symlink_to_the_nergal_config_directory() {
    let (gf, repo) = setup(FREE);
    std::os::unix::fs::symlink(&gf.dirs.config_dir, repo.join("cfg")).unwrap();
    std::fs::write(gf.dirs.config_dir.join("config.json"), "{}").unwrap();

    let read = gf
        .run(
            &caller("S1"),
            "file.read",
            json!({"path": "cfg/config.json"}),
        )
        .await;
    let write = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": "cfg/config.json", "content": "pwned"}),
        )
        .await;

    assert_eq!(reason(&read), "path_denied", "{read}");
    assert_eq!(reason(&write), "path_denied", "{write}");
    assert_eq!(
        std::fs::read_to_string(gf.dirs.config_dir.join("config.json")).unwrap(),
        "{}"
    );
}

#[tokio::test]
async fn write_inside_git_is_refused() {
    let (gf, repo) = setup(FREE);

    let out = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": ".git/hooks/pre-commit", "content": "#!/bin/sh\n"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert!(!repo.join(".git/hooks/pre-commit").exists());
}

#[tokio::test]
async fn reading_a_file_next_to_git_is_allowed() {
    let (gf, repo) = setup(ON);
    std::fs::write(repo.join(".gitignore"), "target\n").unwrap();

    let out = gf
        .run(&caller("S1"), "file.read", json!({"path": ".gitignore"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
}

#[tokio::test]
async fn a_symlink_into_git_is_a_git_write() {
    let (gf, repo) = setup(FREE);
    std::os::unix::fs::symlink(repo.join(".git/hooks"), repo.join("hooks")).unwrap();

    let out = gf
        .run(
            &caller("S1"),
            "file.write",
            json!({"path": "hooks/pre-commit", "content": "x"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
}

#[tokio::test]
async fn absolute_path_inside_and_outside_the_root() {
    let (gf, repo) = setup(ON);
    std::fs::write(repo.join("a.txt"), "in\n").unwrap();
    let outside = gf.root().join("outside.txt");
    std::fs::write(&outside, "out\n").unwrap();

    let inside = gf
        .run(
            &caller("S1"),
            "file.read",
            json!({"path": repo.join("a.txt").to_string_lossy()}),
        )
        .await;
    let denied = gf
        .run(
            &caller("S1"),
            "file.read",
            json!({"path": outside.to_string_lossy()}),
        )
        .await;

    assert_eq!(inside["ok"], true, "{inside}");
    assert_eq!(reason(&denied), "path_denied", "{denied}");
}

#[tokio::test]
async fn a_dot_directory_workspace_is_not_blocked() {
    let gf = Gf::new(ON);
    let repo = gf.root().join(".worktrees").join("ws");
    init_repo(&repo);
    gf.env
        .ctx
        .with_db(|db| db.create_workspace("W9", "W9", &repo.to_string_lossy()))
        .unwrap();
    gf.session("S9", "W9");

    let out = gf
        .run(&caller("S9"), "file.read", json!({"path": "README.md"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
}
