use serde_json::json;

use super::git_files_support::*;

struct Setup {
    gf: Gf,
    repo: std::path::PathBuf,
    w1: std::path::PathBuf,
    w2: std::path::PathBuf,
}

fn setup(control: crate::config::AgentControlConfig) -> Setup {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    let w1 = gf.worktree_session("S1", "W1", &repo, "nergal/one");
    let w2 = gf.worktree_session("S2", "W1", &repo, "nergal/two");
    Setup { gf, repo, w1, w2 }
}

fn staged(dir: &std::path::Path) -> String {
    git(dir, &["diff", "--cached", "--name-only"])
}

#[tokio::test]
async fn act_on_another_session() {
    let s = setup(ON);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();
    std::fs::write(s.w2.join("a.txt"), "2\n").unwrap();

    let out =
        s.gf.run(
            &caller("S1"),
            "git.stage",
            json!({"session_id": "S2", "path": "a.txt"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["session_id"], "S2");
    assert_eq!(staged(&s.w2), "a.txt");
    assert_eq!(staged(&s.w1), "");
}

#[tokio::test]
async fn stage_and_commit() {
    let s = setup(ON);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();

    let stage =
        s.gf.run(&caller("S1"), "git.stage", json!({"path": "a.txt"}))
            .await;
    let commit =
        s.gf.run(&caller("S1"), "git.commit", json!({"message": "add a"}))
            .await;

    assert_eq!(stage["ok"], true, "{stage}");
    assert_eq!(commit["ok"], true, "{commit}");
    let hash = commit["result"]["hash"].as_str().unwrap();
    assert!((7..=40).contains(&hash.len()), "{hash}");
    assert_eq!(git(&s.w1, &["log", "-1", "--format=%s"]), "add a");
    assert_eq!(s.gf.prompts(), 0, "stage and commit never ask");
}

#[tokio::test]
async fn stage_everything() {
    let s = setup(ON);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();
    std::fs::write(s.w1.join("b.txt"), "2\n").unwrap();

    let out =
        s.gf.run(&caller("S1"), "git.stage", json!({"all": true}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(staged(&s.w1), "a.txt\nb.txt");
}

#[tokio::test]
async fn stage_with_both_selectors() {
    let s = setup(ON);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();

    let out =
        s.gf.run(
            &caller("S1"),
            "git.stage",
            json!({"path": "a.txt", "all": true}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(staged(&s.w1), "");
}

#[tokio::test]
async fn empty_commit_message() {
    let s = setup(ON);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();
    git(&s.w1, &["add", "a.txt"]);
    let head = git(&s.w1, &["rev-parse", "HEAD"]);

    let out =
        s.gf.run(&caller("S1"), "git.commit", json!({"message": "   "}))
            .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(git(&s.w1, &["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn commit_with_nothing_staged() {
    let s = setup(ON);
    let head = git(&s.w1, &["rev-parse", "HEAD"]);

    let out =
        s.gf.run(&caller("S1"), "git.commit", json!({"message": "nothing"}))
            .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert_eq!(git(&s.w1, &["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn pull_the_target_into_the_session() {
    let s = setup(ON);
    std::fs::write(s.repo.join("m.txt"), "m\n").unwrap();
    git(&s.repo, &["add", "m.txt"]);
    git(&s.repo, &["commit", "-q", "-m", "on main"]);

    let out =
        s.gf.run(&caller("S1"), "git.pull-target", json!({"target": "main"}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["conflicted_files"], json!([]));
    assert!(s.w1.join("m.txt").exists());
}

#[tokio::test]
async fn a_staged_rename_gives_its_old_path_and_is_unstaged_whole() {
    let s = setup(ON);
    std::fs::write(s.w1.join("old.txt"), "z\n").unwrap();
    git(&s.w1, &["add", "old.txt"]);
    git(&s.w1, &["commit", "-q", "-m", "work"]);
    git(&s.w1, &["mv", "old.txt", "new.txt"]);
    let renamed = json!([{"path": "new.txt", "status": "Rename", "old_path": "old.txt"}]);

    let status = s.gf.run(&caller("S1"), "git.status", json!({})).await;
    let changed =
        s.gf.run(&caller("S1"), "git.changed-files", json!({}))
            .await;
    assert_eq!(status["result"]["staged"], renamed, "{status}");
    assert_eq!(changed["result"]["files"], renamed, "{changed}");

    let out =
        s.gf.run(&caller("S1"), "git.unstage", json!({"path": "new.txt"}))
            .await;
    assert_eq!(out["ok"], true, "{out}");
    let status = s.gf.run(&caller("S1"), "git.status", json!({})).await;
    assert_eq!(status["result"]["staged"], json!([]), "{status}");
}

#[tokio::test]
async fn read_commands_return_the_core_output_with_the_session_echoed() {
    let s = setup(ON);
    std::fs::write(s.w1.join("z.txt"), "z\n").unwrap();
    git(&s.w1, &["add", "z.txt"]);
    git(&s.w1, &["commit", "-q", "-m", "work"]);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();
    git(&s.w1, &["add", "a.txt"]);

    let status = s.gf.run(&caller("S1"), "git.status", json!({})).await;
    let info = s.gf.run(&caller("S1"), "git.info", json!({})).await;
    let changed =
        s.gf.run(&caller("S1"), "git.changed-files", json!({}))
            .await;
    let diff =
        s.gf.run(&caller("S1"), "git.diff", json!({"file_path": "a.txt"}))
            .await;
    let commits =
        s.gf.run(&caller("S1"), "git.commits", json!({"count": 5}))
            .await;
    let branches =
        s.gf.run(&caller("S1"), "git.branches", json!({"workspace_id": "W1"}))
            .await;

    for out in [&status, &info, &changed, &diff, &commits] {
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["result"]["session_id"], "S1", "{out}");
    }
    assert_eq!(status["result"]["staged"][0]["path"], "a.txt");
    assert_eq!(info["result"]["branch"], "nergal/one");
    assert_eq!(changed["result"]["files"][0]["path"], "a.txt");
    assert!(diff["result"]["diff_text"].as_str().unwrap().contains("+1"));
    assert_eq!(commits["result"]["commits"][0]["message"], "work");
    assert!(
        branches["result"]["branches"]
            .as_array()
            .unwrap()
            .contains(&json!("main"))
    );
    assert_eq!(s.gf.prompts(), 0);
}

#[tokio::test]
async fn large_diff_is_cut() {
    let s = setup(ON);
    std::fs::write(s.w1.join("big.txt"), "x".repeat(3 * 1024 * 1024)).unwrap();

    let out =
        s.gf.run(&caller("S1"), "git.diff", json!({"file_path": "big.txt"}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["truncated"], true);
    assert!(out["result"]["diff_text"].as_str().unwrap().len() <= 1024 * 1024);
}

#[tokio::test]
async fn diff_of_a_file_outside_the_worktree() {
    let s = setup(ON);
    let outside = s.gf.root().join("outside.txt");
    std::fs::write(&outside, "secret\n").unwrap();
    let protected = s.gf.dirs.home.join(".ssh/id_ed25519");
    std::fs::create_dir_all(protected.parent().unwrap()).unwrap();
    std::fs::write(&protected, "key\n").unwrap();

    for path in [outside, protected] {
        let out =
            s.gf.run(
                &caller("S1"),
                "git.diff",
                json!({"file_path": path.to_string_lossy()}),
            )
            .await;

        assert_eq!(reason(&out), "path_denied", "{out}");
        assert!(!out.to_string().contains("secret"));
    }
}

#[tokio::test]
async fn failed_command_emits_nothing() {
    let s = setup(ON);

    let failed =
        s.gf.run(
            &caller("S1"),
            "git.commit",
            json!({"message": "nothing staged"}),
        )
        .await;

    assert_eq!(failed["ok"], false);
    assert!(s.gf.domain_events().is_empty());
}

#[tokio::test]
async fn git_panel_follows_a_ctl_commit() {
    let s = setup(ON);
    std::fs::write(s.w1.join("a.txt"), "1\n").unwrap();
    git(&s.w1, &["add", "a.txt"]);

    let out =
        s.gf.run(&caller("S1"), "git.commit", json!({"message": "add a"}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    let events = s.gf.domain_events();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["domain"], "git");
    assert_eq!(events[0]["session_id"], "S1");
}

#[tokio::test]
async fn rename_the_branch_through_ctl_keeps_the_session_record() {
    let s = setup(ON);

    let out =
        s.gf.run(
            &caller("S1"),
            "git.rename-branch",
            json!({"new_name": "nergal/renamed"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let stored =
        s.gf.env
            .ctx
            .with_db(|db| db.find_session("S1"))
            .unwrap()
            .unwrap();
    assert_eq!(stored.worktree_branch.as_deref(), Some("nergal/renamed"));
}
