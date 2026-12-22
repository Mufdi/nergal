use std::path::{Path, PathBuf};

use serde_json::json;

use super::git_files_support::*;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;

fn during(gf: &Gf, action: impl FnOnce() + Send + 'static) {
    gf.script(ConfirmStep::Do(Box::new(action), ConfirmOutcome::Allow));
}

fn setup() -> (Gf, PathBuf) {
    let mut gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
    let program = gf.stub_gh("exit 0");
    gf.use_gh(program);
    (gf, worktree)
}

fn shown(gf: &Gf, label: &str) -> Option<String> {
    gf.details(0)
        .into_iter()
        .find(|(l, _)| l == label)
        .map(|(_, v)| v)
}

fn stage(dir: &Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).unwrap();
    git(dir, &["add", name]);
}

mod staged_index_pin {
    use super::*;

    fn ship_args() -> serde_json::Value {
        json!({"pr_title": "t", "pr_body": "b", "message": "ship it"})
    }

    #[tokio::test]
    async fn ship_with_a_message_refuses_a_file_staged_while_the_dialog_was_open() {
        let (gf, worktree) = setup();
        stage(&worktree, "seen.txt", "seen\n");
        let dir = worktree.clone();
        during(&gf, move || stage(&dir, "unseen.txt", "unseen\n"));

        let out = gf.run(&caller("S1"), "ship.run", ship_args()).await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert!(
            git(&worktree, &["log", "--format=%s"])
                .lines()
                .all(|s| s != "ship it")
        );
    }

    #[tokio::test]
    async fn the_ship_dialog_shows_how_many_files_are_staged() {
        let (gf, worktree) = setup();
        stage(&worktree, "a.txt", "a\n");

        gf.run(&caller("S1"), "ship.run", ship_args()).await;

        assert_eq!(shown(&gf, "Staged files").as_deref(), Some("1"));
    }

    #[tokio::test]
    async fn ship_without_a_message_does_not_pin_the_index() {
        let (gf, worktree) = setup();
        let dir = worktree.clone();
        during(&gf, move || stage(&dir, "later.txt", "later\n"));

        let out = gf
            .run(
                &caller("S1"),
                "ship.run",
                json!({"pr_title": "t", "pr_body": "b"}),
            )
            .await;

        assert_ne!(reason(&out), "target_changed", "{out}");
        assert!(shown(&gf, "Staged files").is_none());
    }

    fn start_merge(gf: &Gf, worktree: &Path) {
        let repo = gf.root().join("repo-W1");
        stage(&repo, "m.txt", "m\n");
        git(&repo, &["commit", "-q", "-m", "on main"]);
        git(worktree, &["merge", "--no-ff", "--no-commit", "main"]);
    }

    #[tokio::test]
    async fn complete_merge_refuses_a_resolution_changed_while_the_dialog_was_open() {
        let (gf, worktree) = setup();
        start_merge(&gf, &worktree);
        let dir = worktree.clone();
        during(&gf, move || stage(&dir, "m.txt", "swapped resolution\n"));

        let out = gf.run(&caller("S1"), "git.complete-merge", json!({})).await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert!(!git(&worktree, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_empty());
    }

    #[tokio::test]
    async fn complete_merge_shows_the_staged_files_and_still_completes_when_unchanged() {
        let (gf, worktree) = setup();
        start_merge(&gf, &worktree);

        let out = gf.run(&caller("S1"), "git.complete-merge", json!({})).await;

        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(shown(&gf, "Staged files").as_deref(), Some("1"));
    }

    #[tokio::test]
    async fn push_does_not_pin_the_index() {
        let (gf, worktree) = setup();
        let dir = worktree.clone();
        during(&gf, move || stage(&dir, "later.txt", "later\n"));

        let out = gf.run(&caller("S1"), "git.push", json!({})).await;

        assert_ne!(reason(&out), "target_changed", "{out}");
    }
}

mod ship_target {
    use super::*;

    #[tokio::test]
    async fn ship_proceeds_when_the_local_target_branch_moves() {
        let (gf, _worktree) = setup();
        let repo = gf.root().join("repo-W1");
        let dir = repo.clone();
        during(&gf, move || {
            stage(&dir, "on-main.txt", "x\n");
            git(&dir, &["commit", "-q", "-m", "main moved"]);
        });

        let out = gf
            .run(
                &caller("S1"),
                "ship.run",
                json!({"pr_title": "t", "pr_body": "b", "target_branch": "main"}),
            )
            .await;

        assert_ne!(reason(&out), "target_changed", "{out}");
    }
}
