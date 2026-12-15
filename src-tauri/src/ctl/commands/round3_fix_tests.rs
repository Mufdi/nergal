use std::path::{Path, PathBuf};

use serde_json::json;

use super::git_files_support::*;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::tasks::{Task, TaskStatus};

fn during(gf: &Gf, action: impl FnOnce() + Send + 'static) {
    gf.script(ConfirmStep::Do(Box::new(action), ConfirmOutcome::Allow));
}

fn commit_file(dir: &Path, name: &str) {
    std::fs::write(dir.join(name), "late\n").unwrap();
    git(dir, &["add", name]);
    git(dir, &["commit", "-q", "-m", "late commit"]);
}

mod publish_pin {
    use super::*;

    fn setup() -> (Gf, PathBuf) {
        let mut gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
        let program = gf.stub_gh("exit 0");
        gf.use_gh(program);
        (gf, worktree)
    }

    async fn refused_after_a_late_commit(command: &str, args: serde_json::Value) {
        let (gf, worktree) = setup();
        let dir = worktree.clone();
        during(&gf, move || commit_file(&dir, "late.txt"));

        let out = gf.run(&caller("S1"), command, args).await;

        assert_eq!(reason(&out), "target_changed", "{command}: {out}");
    }

    #[tokio::test]
    async fn push_refuses_a_commit_made_while_the_dialog_was_open() {
        refused_after_a_late_commit("git.push", json!({})).await;
    }

    #[tokio::test]
    async fn ship_refuses_a_commit_made_while_the_dialog_was_open() {
        refused_after_a_late_commit("ship.run", json!({"pr_title": "t", "pr_body": "b"})).await;
    }

    #[tokio::test]
    async fn pr_create_refuses_a_commit_made_while_the_dialog_was_open() {
        refused_after_a_late_commit("pr.create", json!({"title": "t", "body": "b"})).await;
    }

    #[tokio::test]
    async fn merge_refuses_a_commit_made_while_the_dialog_was_open() {
        refused_after_a_late_commit("git.merge", json!({"target_branch": "main"})).await;
    }

    #[tokio::test]
    async fn complete_merge_refuses_a_commit_made_while_the_dialog_was_open() {
        refused_after_a_late_commit("git.complete-merge", json!({})).await;
    }

    #[tokio::test]
    async fn merge_refuses_when_the_target_branch_moved() {
        let (gf, worktree) = setup();
        let repo = gf.root().join("repo-W1");
        std::fs::write(worktree.join("a.txt"), "1\n").unwrap();
        git(&worktree, &["add", "a.txt"]);
        git(&worktree, &["commit", "-q", "-m", "work"]);
        during(&gf, move || commit_file(&repo, "on-main.txt"));

        let out = gf
            .run(&caller("S1"), "git.merge", json!({"target_branch": "main"}))
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
    }

    #[tokio::test]
    async fn a_root_session_refuses_a_branch_switch_while_the_dialog_was_open() {
        let gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        gf.session("S0", "W1");
        let dir = repo.clone();
        during(&gf, move || {
            git(&dir, &["checkout", "-q", "-b", "other"]);
        });

        let out = gf.run(&caller("S0"), "git.push", json!({})).await;

        assert_eq!(reason(&out), "target_changed", "{out}");
    }

    #[tokio::test]
    async fn the_dialog_names_the_commit_that_will_be_published() {
        let (gf, worktree) = setup();
        let head = git(&worktree, &["rev-parse", "--short", "HEAD"]);

        gf.run(&caller("S1"), "git.push", json!({})).await;

        let shown = gf
            .details(0)
            .into_iter()
            .find(|(label, _)| label == "Head commit")
            .map(|(_, value)| value)
            .unwrap_or_default();
        assert!(shown.contains(&head) && shown.contains("init"), "{shown}");
    }

    #[tokio::test]
    async fn an_unchanged_repository_still_reaches_the_push() {
        let (gf, _worktree) = setup();

        let out = gf.run(&caller("S1"), "git.push", json!({})).await;

        assert_ne!(reason(&out), "target_changed", "{out}");
    }
}

mod stash_pin {
    use super::*;

    fn stash_count(dir: &Path) -> usize {
        git(dir, &["stash", "list"]).lines().count()
    }

    fn setup() -> (Gf, PathBuf) {
        let gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
        std::fs::write(worktree.join("README.md"), "first change\n").unwrap();
        git(&worktree, &["stash", "push", "-q", "-m", "first stash"]);
        (gf, worktree)
    }

    #[tokio::test]
    async fn the_drop_dialog_names_the_stash_commit_and_message() {
        let (gf, worktree) = setup();
        let sha = git(&worktree, &["rev-parse", "--short", "stash@{0}"]);

        gf.run(&caller("S1"), "git.stash.drop", json!({"index": 0}))
            .await;

        let details = gf.details(0);
        let value = |label: &str| {
            details
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        assert!(value("Stash commit").contains(&sha), "{details:?}");
        assert!(
            value("Stash message").contains("first stash"),
            "{details:?}"
        );
    }

    #[tokio::test]
    async fn a_stash_pushed_while_the_dialog_was_open_is_not_dropped() {
        let (gf, worktree) = setup();
        let dir = worktree.clone();
        during(&gf, move || {
            std::fs::write(dir.join("README.md"), "second change\n").unwrap();
            git(&dir, &["stash", "push", "-q", "-m", "another session"]);
        });

        let out = gf
            .run(&caller("S1"), "git.stash.drop", json!({"index": 0}))
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(stash_count(&worktree), 2);
    }

    #[tokio::test]
    async fn the_approved_stash_is_dropped_when_nothing_moved() {
        let (gf, worktree) = setup();

        let out = gf
            .run(&caller("S1"), "git.stash.drop", json!({"index": 0}))
            .await;

        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(stash_count(&worktree), 0);
    }
}

mod clear_pin {
    use super::*;

    fn note(gf: &Gf, id: &'static str, session: bool) -> impl FnOnce() + Send + 'static + use<> {
        let db = gf.env.ctx.db.clone();
        move || {
            let db = db.lock().unwrap();
            if session {
                db.save_annotation(id, "S1", "comment", "t", "c", "{}", "{}")
                    .unwrap();
            } else {
                db.save_spec_annotation(id, "chg/proposal.md", "comment", "t", "c", "{}", "{}")
                    .unwrap();
            }
        }
    }

    fn setup() -> Gf {
        let gf = Gf::new(ON);
        gf.workspace("W1");
        gf.session("S1", "W1");
        gf
    }

    #[tokio::test]
    async fn the_plan_clear_dialog_counts_the_notes() {
        let gf = setup();
        note(&gf, "n1", true)();

        gf.run(&caller("S1"), "annotation.clear", json!({})).await;

        let notes = gf
            .details(0)
            .into_iter()
            .find(|(label, _)| label == "Notes")
            .map(|(_, v)| v);
        assert_eq!(notes.as_deref(), Some("1"));
    }

    #[tokio::test]
    async fn a_note_added_while_the_dialog_was_open_survives_a_plan_clear() {
        let gf = setup();
        note(&gf, "n1", true)();
        during(&gf, note(&gf, "n2", true));

        let out = gf.run(&caller("S1"), "annotation.clear", json!({})).await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        let left = gf
            .env
            .ctx
            .with_db(|db| db.get_annotations("S1"))
            .unwrap()
            .len();
        assert_eq!(left, 2);
    }

    #[tokio::test]
    async fn a_note_added_while_the_dialog_was_open_survives_a_spec_clear() {
        let gf = setup();
        note(&gf, "n1", false)();
        during(&gf, note(&gf, "n2", false));

        let out = gf
            .run(
                &caller("S1"),
                "spec-annotation.clear",
                json!({"spec_key": "chg/proposal.md"}),
            )
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        let left = gf
            .env
            .ctx
            .with_db(|db| db.get_spec_annotations("chg/proposal.md"))
            .unwrap()
            .len();
        assert_eq!(left, 2);
    }

    #[tokio::test]
    async fn the_spec_clear_dialog_counts_the_notes() {
        let gf = setup();
        note(&gf, "n1", false)();

        gf.run(
            &caller("S1"),
            "spec-annotation.clear",
            json!({"spec_key": "chg/proposal.md"}),
        )
        .await;

        let notes = gf
            .details(0)
            .into_iter()
            .find(|(label, _)| label == "Notes")
            .map(|(_, v)| v);
        assert_eq!(notes.as_deref(), Some("1"));
    }
}

mod task_pin {
    use super::*;

    fn task(id: &str, status: TaskStatus) -> Task {
        Task {
            id: id.to_string(),
            subject: format!("task {id}"),
            description: String::new(),
            status,
            active_form: None,
            blocked_by: vec![],
        }
    }

    fn setup() -> Gf {
        let gf = Gf::new(ON);
        gf.workspace("W1");
        gf.session("S1", "W1");
        gf.env
            .ctx
            .with_db(|db| {
                db.upsert_task("S1", &task("T1", TaskStatus::Completed))?;
                db.upsert_task("S1", &task("T2", TaskStatus::Pending))
            })
            .unwrap();
        gf
    }

    fn upsert(gf: &Gf, id: &'static str, status: TaskStatus) -> impl FnOnce() + Send + 'static {
        let db = gf.env.ctx.db.clone();
        move || {
            db.lock()
                .unwrap()
                .upsert_task("S1", &task(id, status))
                .unwrap();
        }
    }

    fn visible(gf: &Gf) -> usize {
        gf.env
            .ctx
            .with_db(|db| db.get_visible_tasks("S1"))
            .unwrap()
            .len()
    }

    #[tokio::test]
    async fn a_task_completed_while_the_dialog_was_open_is_not_cleared() {
        let gf = setup();
        during(&gf, upsert(&gf, "T2", TaskStatus::Completed));

        let out = gf
            .run(&caller("S1"), "task.clear-completed", json!({}))
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(visible(&gf), 2);
    }

    #[tokio::test]
    async fn a_task_added_while_the_dialog_was_open_is_not_deleted_with_the_rest() {
        let gf = setup();
        during(&gf, upsert(&gf, "T3", TaskStatus::Pending));

        let out = gf.run(&caller("S1"), "task.delete-all", json!({})).await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(visible(&gf), 3);
    }

    #[tokio::test]
    async fn the_delete_dialog_names_the_task() {
        let gf = setup();

        gf.run(&caller("S1"), "task.delete", json!({"task_id": "T2"}))
            .await;

        let shown = gf
            .details(0)
            .into_iter()
            .find(|(label, _)| label == "Task")
            .map(|(_, v)| v)
            .unwrap_or_default();
        assert!(shown.contains("task T2"), "{shown}");
    }

    #[tokio::test]
    async fn the_approved_clear_runs_when_nothing_moved() {
        let gf = setup();

        let out = gf
            .run(&caller("S1"), "task.clear-completed", json!({}))
            .await;

        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(visible(&gf), 1);
    }
}

mod resolved_path_pin {
    use super::*;

    fn setup() -> (Gf, PathBuf) {
        let gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
        std::fs::write(worktree.join("a.txt"), "a\n").unwrap();
        std::fs::write(worktree.join("b.txt"), "b\n").unwrap();
        std::os::unix::fs::symlink("a.txt", worktree.join("link")).unwrap();
        (gf, worktree)
    }

    fn repoint(worktree: &Path) {
        std::fs::remove_file(worktree.join("link")).unwrap();
        std::os::unix::fs::symlink("b.txt", worktree.join("link")).unwrap();
    }

    #[tokio::test]
    async fn file_write_refuses_a_symlink_repointed_while_the_dialog_was_open() {
        let (gf, worktree) = setup();
        let dir = worktree.clone();
        during(&gf, move || repoint(&dir));

        let out = gf
            .run(
                &caller("S1"),
                "file.write",
                json!({"path": "link", "content": "new\n"}),
            )
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(
            std::fs::read_to_string(worktree.join("b.txt")).unwrap(),
            "b\n"
        );
    }

    #[tokio::test]
    async fn conflict_resolve_refuses_a_symlink_repointed_while_the_dialog_was_open() {
        let (gf, worktree) = setup();
        let dir = worktree.clone();
        during(&gf, move || repoint(&dir));

        let out = gf
            .run(
                &caller("S1"),
                "conflict.resolve",
                json!({"path": "link", "merged": "new\n"}),
            )
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(
            std::fs::read_to_string(worktree.join("b.txt")).unwrap(),
            "b\n"
        );
    }

    #[tokio::test]
    async fn a_plain_write_still_lands() {
        let (gf, worktree) = setup();

        let out = gf
            .run(
                &caller("S1"),
                "file.write",
                json!({"path": "a.txt", "content": "new\n"}),
            )
            .await;

        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(
            std::fs::read_to_string(worktree.join("a.txt")).unwrap(),
            "new\n"
        );
    }
}

mod cleanup_branch_pin {
    use super::*;

    #[tokio::test]
    async fn cleanup_refuses_when_the_branch_was_renamed_after_the_dialog() {
        let gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        gf.session("S0", "W1");
        gf.worktree_session("S2", "W1", &repo, "nergal/two");
        gf.host().set_cleanup(|_| {
            Ok(crate::commands::CleanupResult {
                deleted: true,
                warnings: vec![],
                archived_plans_path: None,
            })
        });
        let db = gf.env.ctx.db.clone();
        during(&gf, move || {
            let _ = db
                .lock()
                .unwrap()
                .update_worktree_branch("S2", "nergal/other");
        });

        let out = gf
            .run(
                &caller("S0"),
                "session.cleanup-merged",
                json!({"session_id": "S2"}),
            )
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert!(gf.host().cleanup_calls().is_empty());
    }
}

mod openspec_path_pin {
    use super::*;

    #[tokio::test]
    async fn openspec_write_refuses_a_symlink_repointed_while_the_dialog_was_open() {
        let gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        gf.session("S1", "W1");
        let change = repo.join("openspec/changes/my-change");
        std::fs::create_dir_all(&change).unwrap();
        std::fs::write(change.join("a.md"), "a\n").unwrap();
        std::fs::write(change.join("b.md"), "b\n").unwrap();
        std::os::unix::fs::symlink("a.md", change.join("proposal.md")).unwrap();
        let dir = change.clone();
        during(&gf, move || {
            std::fs::remove_file(dir.join("proposal.md")).unwrap();
            std::os::unix::fs::symlink("b.md", dir.join("proposal.md")).unwrap();
        });

        let out = gf
            .run(
                &caller("S1"),
                "openspec.write",
                json!({"change": "my-change", "path": "proposal.md", "content": "new\n"}),
            )
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(std::fs::read_to_string(change.join("b.md")).unwrap(), "b\n");
    }
}

mod approve_after_save {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::plan_state::{PlanStateManager, SharedPlanState};

    #[tokio::test]
    async fn an_approval_does_not_rewrite_a_plan_swapped_for_a_symlink_after_the_save() {
        let mut gf = Gf::new(FREE);
        gf.workspace("W1");
        gf.session("S1", "W1");
        let plans_dir = gf.root().join("plans");
        std::fs::create_dir_all(&plans_dir).unwrap();
        let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir.clone())));
        let shared = plans.clone();
        gf.runtime(|ctl| ctl.with_plans(shared));
        let plan = plans_dir.join("r.md");
        std::fs::write(&plan, "# R\n").unwrap();
        {
            let mut mgr = plans.lock().unwrap();
            let runtime = mgr.get_or_create("S1");
            runtime.set_plan(plan.clone(), "# R\n".to_string());
            runtime.set_review_plan(plan.clone(), "# R\n".to_string());
        }
        let fifo = gf.dirs.ipc_dir.join("r.fifo");
        make_fifo(&fifo);
        gf.env
            .ctx
            .agents
            .claude_code
            .register_pending_plan_fifo("S1", fifo.clone());
        let _reader = fifo_reader(&fifo);
        let victim = gf.root().join("victim.txt");
        std::fs::write(&victim, "keep\n").unwrap();

        let saved = gf
            .run(&caller("S1"), "plan.save", json!({"content": "# Edited\n"}))
            .await;
        std::fs::remove_file(&plan).unwrap();
        std::os::unix::fs::symlink(&victim, &plan).unwrap();
        let approved = gf.run(&caller("S1"), "plan.approve", json!({})).await;

        assert_eq!(saved["ok"], true, "{saved}");
        assert_eq!(approved["ok"], false, "{approved}");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep\n");
    }
}

mod write_dialog {
    use super::*;

    fn setup() -> Gf {
        let gf = Gf::new(ON);
        gf.workspace("W1");
        gf.session("S1", "W1");
        gf
    }

    fn value(gf: &Gf, label: &str) -> Option<String> {
        gf.details(0)
            .into_iter()
            .find(|(l, _)| l == label)
            .map(|(_, v)| v)
    }

    const LATE: &str = "run-the-late-payload --now";

    fn payload() -> String {
        format!("{}\n{LATE}\n", "# harmless\n".repeat(60))
    }

    #[tokio::test]
    async fn the_dialog_shows_the_end_of_the_content_the_line_count_and_a_hash() {
        let gf = setup();

        gf.run(
            &caller("S1"),
            "file.write",
            json!({"path": "notes.txt", "content": payload()}),
        )
        .await;

        let tail = value(&gf, "Ends with").unwrap_or_default();
        assert!(tail.contains(LATE), "{tail}");
        assert_eq!(value(&gf, "Lines").as_deref(), Some("62"));
        assert_eq!(value(&gf, "SHA-256").map(|h| h.len()), Some(16));
    }

    #[tokio::test]
    async fn a_hook_or_ci_path_is_marked_as_running_code() {
        for path in [
            ".husky/pre-commit",
            ".github/workflows/ci.yml",
            "scripts/run.sh",
        ] {
            let gf = setup();

            gf.run(
                &caller("S1"),
                "file.write",
                json!({"path": path, "content": "x\n"}),
            )
            .await;

            assert!(value(&gf, "Runs as code").is_some(), "{path}");
        }
    }

    #[tokio::test]
    async fn an_ordinary_path_is_not_marked() {
        let gf = setup();

        gf.run(
            &caller("S1"),
            "file.write",
            json!({"path": "docs/readme.md", "content": "x\n"}),
        )
        .await;

        assert!(value(&gf, "Runs as code").is_none());
    }
}

mod caller_identity {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::plan_state::{PlanStateManager, SharedPlanState};

    #[tokio::test]
    async fn a_plan_note_carries_the_session_id_of_its_author() {
        let gf = Gf::new(FREE);
        gf.workspace("W1");
        gf.session("S1", "W1");

        gf.run(
            &caller("S1"),
            "annotation.add",
            json!({"type": "comment", "target": "t", "content": "c"}),
        )
        .await;

        let notes = gf.env.ctx.with_db(|db| db.get_annotations("S1")).unwrap();
        let meta: serde_json::Value = serde_json::from_str(&notes[0].start_meta).unwrap();
        assert!(
            meta["origin"]
                .as_str()
                .unwrap_or_default()
                .contains("session id S1"),
            "{meta}"
        );
    }

    #[tokio::test]
    async fn rejected_feedback_names_the_session_id_apart_from_its_chosen_name() {
        let mut gf = Gf::new(FREE);
        gf.workspace("W1");
        gf.session("S1", "W1");
        let plans_dir = gf.root().join("plans");
        std::fs::create_dir_all(&plans_dir).unwrap();
        let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir.clone())));
        let shared = plans.clone();
        gf.runtime(|ctl| ctl.with_plans(shared));
        let plan = plans_dir.join("r.md");
        std::fs::write(&plan, "# R\n").unwrap();
        {
            let mut mgr = plans.lock().unwrap();
            let runtime = mgr.get_or_create("S1");
            runtime.set_plan(plan.clone(), "# R\n".to_string());
            runtime.set_review_plan(plan.clone(), "# R\n".to_string());
        }
        let fifo = gf.dirs.ipc_dir.join("r.fifo");
        make_fifo(&fifo);
        gf.env
            .ctx
            .agents
            .claude_code
            .register_pending_plan_fifo("S1", fifo.clone());
        let reader = fifo_reader(&fifo);
        let mut who = caller("S1");
        who.label = "the user".into();

        gf.run(
            &who,
            "plan.reject",
            json!({"session_id": "S1", "feedback": "redo it"}),
        )
        .await;

        let body: serde_json::Value = serde_json::from_slice(&reader.join().unwrap()).unwrap();
        let message = body["message"].as_str().unwrap_or_default().to_string();
        assert!(message.contains("session id S1"), "{message}");
        assert!(
            message.find("session id S1") < message.find("redo it"),
            "{message}"
        );
    }
}

mod spec_note_total {
    use super::*;

    fn seed(gf: &Gf, notes: usize) {
        gf.env
            .ctx
            .with_db(|db| {
                for n in 0..notes {
                    db.save_spec_annotation(
                        &format!("n{n}"),
                        &format!("chg{}/proposal.md", n % 400),
                        "comment",
                        "t",
                        "c",
                        "{}",
                        "{}",
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    async fn add(gf: &Gf, key: &str) -> serde_json::Value {
        gf.run(
            &caller("S1"),
            "spec-annotation.add",
            json!({"spec_key": key, "type": "comment", "target": "t", "content": "c"}),
        )
        .await
    }

    #[tokio::test]
    async fn invented_keys_cannot_grow_the_table_without_bound() {
        let gf = Gf::new(FREE);
        gf.workspace("W1");
        gf.session("S1", "W1");
        seed(&gf, 2000);

        let out = add(&gf, "invented/proposal.md").await;

        assert_eq!(reason(&out), "too_large", "{out}");
    }

    #[tokio::test]
    async fn a_table_below_the_total_still_accepts_a_note() {
        let gf = Gf::new(FREE);
        gf.workspace("W1");
        gf.session("S1", "W1");
        seed(&gf, 1999);

        let out = add(&gf, "invented/proposal.md").await;

        assert_eq!(out["ok"], true, "{out}");
    }
}

mod editor_rate {
    use std::sync::{Arc, Mutex};

    use super::*;

    fn setup() -> (Gf, Arc<Mutex<usize>>) {
        let mut gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        gf.session("S1", "W1");
        gf.session("S2", "W1");
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        let opened: Arc<Mutex<usize>> = Arc::default();
        let count = opened.clone();
        gf.runtime(|ctl| {
            ctl.with_editors(crate::ctl::EditorHooks {
                which: Box::new(|command| Some(format!("/fake/{command}"))),
                spawn: Box::new(move |_, _, _| {
                    *count.lock().unwrap() += 1;
                    Ok(())
                }),
            })
        });
        (gf, opened)
    }

    async fn open(gf: &Gf, session: &str) -> serde_json::Value {
        gf.run(
            &caller(session),
            "file.open-in-editor",
            json!({"editor_id": "code", "path": "a.txt"}),
        )
        .await
    }

    #[tokio::test]
    async fn a_caller_cannot_flood_the_screen_with_editor_windows() {
        let (gf, opened) = setup();

        let mut last = json!(null);
        for _ in 0..8 {
            last = open(&gf, "S1").await;
        }

        assert_eq!(reason(&last), "rate_limited", "{last}");
        assert_eq!(*opened.lock().unwrap(), 6);
    }

    #[tokio::test]
    async fn the_limit_is_per_caller() {
        let (gf, _opened) = setup();
        for _ in 0..6 {
            open(&gf, "S1").await;
        }

        let other = open(&gf, "S2").await;

        assert_eq!(other["ok"], true, "{other}");
    }
}
