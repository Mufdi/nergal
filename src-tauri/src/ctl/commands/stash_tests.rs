use serde_json::json;

use super::git_files_support::*;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, std::path::PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    let w1 = gf.worktree_session("S1", "W1", &repo, "nergal/one");
    (gf, w1)
}

fn dirty_and_stash(dir: &std::path::Path, body: &str) {
    std::fs::write(dir.join("README.md"), body).unwrap();
    git(dir, &["stash", "push", "-q", "-m", "wip"]);
}

#[tokio::test]
async fn create_list_show() {
    let (gf, w1) = setup(ON);
    std::fs::write(w1.join("README.md"), "changed\n").unwrap();

    let created = gf
        .run(&caller("S1"), "git.stash.create", json!({"message": "wip"}))
        .await;
    let listed = gf.run(&caller("S1"), "git.stash.list", json!({})).await;
    let shown = gf
        .run(&caller("S1"), "git.stash.show", json!({"index": 0}))
        .await;

    assert_eq!(created["ok"], true, "{created}");
    let entries = listed["result"]["stashes"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{listed}");
    assert!(entries[0]["message"].as_str().unwrap().contains("wip"));
    assert!(
        shown["result"]["files"].to_string().contains("README.md"),
        "{shown}"
    );
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn drop_asks_and_keeps_the_stash_on_deny() {
    let (gf, w1) = setup(ON);
    dirty_and_stash(&w1, "changed\n");
    gf.deny();

    let out = gf
        .run(&caller("S1"), "git.stash.drop", json!({"index": 0}))
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(git(&w1, &["stash", "list"]).lines().count(), 1);
}

#[tokio::test]
async fn drop_after_allow() {
    let (gf, w1) = setup(ON);
    dirty_and_stash(&w1, "changed\n");
    gf.allow();

    let out = gf
        .run(&caller("S1"), "git.stash.drop", json!({"index": 0}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(git(&w1, &["stash", "list"]), "");
}

#[tokio::test]
async fn pop_with_a_conflict_keeps_the_stash() {
    let (gf, w1) = setup(ON);
    dirty_and_stash(&w1, "stashed side\n");
    std::fs::write(w1.join("README.md"), "committed side\n").unwrap();
    git(&w1, &["commit", "-q", "-am", "diverge"]);

    let out = gf
        .run(&caller("S1"), "git.stash.pop", json!({"index": 0}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["conflicted_files"], json!(["README.md"]));
    assert_eq!(out["result"]["stash_kept"], true);
    assert_eq!(git(&w1, &["stash", "list"]).lines().count(), 1);
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn negative_index() {
    let (gf, _) = setup(ON);

    let out = gf
        .run(&caller("S1"), "git.stash.drop", json!({"index": -1}))
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn a_stash_branch_name_that_looks_like_an_option_is_refused() {
    let (gf, w1) = setup(ON);
    dirty_and_stash(&w1, "changed\n");

    let out = gf
        .run(
            &caller("S1"),
            "git.stash.branch",
            json!({"index": 0, "branch_name": "-x"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert_eq!(git(&w1, &["stash", "list"]).lines().count(), 1);
}
