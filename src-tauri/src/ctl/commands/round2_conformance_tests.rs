use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::git_files_support::*;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::plan_state::{PlanStateManager, SharedPlanState};

mod gh_missing {
    use super::*;

    #[tokio::test]
    async fn pr_list_names_gh_unavailable_and_pr_status_still_answers() {
        let mut gf = Gf::new(ON);
        gf.workspace("W1");
        gf.session("S1", "W1");
        let missing = gf.root().join("missing-gh");
        gf.use_gh(missing);

        let list = gf
            .run(&caller("S1"), "pr.list", json!({"workspace_id": "W1"}))
            .await;
        let status = gf.run(&caller("S1"), "pr.status", json!({})).await;

        assert_eq!(reason(&list), "gh_unavailable", "{list}");
        assert_eq!(status["ok"], true, "{status}");
        assert_eq!(status["result"]["gh_available"], false, "{status}");
        assert_eq!(gf.prompts(), 0);
    }
}

mod plan_review {
    use super::*;

    struct Setup {
        gf: Gf,
        plans: SharedPlanState,
        plans_dir: PathBuf,
    }

    fn setup(control: crate::config::AgentControlConfig) -> Setup {
        let mut gf = Gf::new(control);
        gf.workspace("W1");
        gf.session("S1", "W1");
        let plans_dir = gf.root().join("plans");
        std::fs::create_dir_all(&plans_dir).unwrap();
        let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir.clone())));
        let shared = plans.clone();
        gf.runtime(|ctl| ctl.with_plans(shared));
        Setup {
            gf,
            plans,
            plans_dir,
        }
    }

    #[tokio::test]
    async fn a_codex_session_reports_the_not_applicable_capability() {
        let s = setup(ON);
        let mut row = crate::ctl::fake_host::session_row("C1", "W1", "codex");
        row.agent_id = "codex".to_string();
        s.gf.env.ctx.with_db(|db| db.create_session(&row)).unwrap();

        let list =
            s.gf.run(&caller("S1"), "plan.list", json!({"session_id": "C1"}))
                .await;

        assert_eq!(list["result"]["capability"], "NotApplicable", "{list}");
        assert_eq!(list["result"]["plans"], json!([]), "{list}");
    }

    #[tokio::test]
    async fn save_names_the_browsed_plan_then_fails_when_a_review_took_its_place() {
        let s = setup(ON);
        let (plan_a, plan_b) = (s.plans_dir.join("a.md"), s.plans_dir.join("b.md"));
        std::fs::write(&plan_a, "# A\n").unwrap();
        std::fs::write(&plan_b, "# B\n").unwrap();
        let browsed =
            s.gf.run(
                &caller("S1"),
                "plan.load",
                json!({"path": plan_b.to_string_lossy()}),
            )
            .await;
        let (plans, review) = (s.plans.clone(), plan_a.clone());
        s.gf.script(ConfirmStep::Do(
            Box::new(move || {
                let mut mgr = plans.lock().unwrap();
                mgr.get_or_create("S1")
                    .set_review_plan(review, "# A\n".to_string());
            }),
            ConfirmOutcome::Allow,
        ));

        let out =
            s.gf.run(&caller("S1"), "plan.save", json!({"content": "# X"}))
                .await;

        let plan_line =
            s.gf.details(0)
                .into_iter()
                .find(|(label, _)| label == "Plan")
                .map(|(_, value)| value)
                .unwrap_or_default();
        assert_eq!(browsed["ok"], true, "{browsed}");
        assert!(plan_line.contains("b.md"), "{plan_line}");
        assert!(plan_line.contains("current"), "{plan_line}");
        assert_eq!(reason(&out), "target_changed", "{out}");
        assert_eq!(std::fs::read_to_string(&plan_a).unwrap(), "# A\n");
        assert_eq!(std::fs::read_to_string(&plan_b).unwrap(), "# B\n");
    }

    #[tokio::test]
    async fn plan_get_returns_what_plan_save_stored_for_the_review() {
        let s = setup(FREE);
        let review = s.plans_dir.join("review.md");
        std::fs::write(&review, "# Stored by the hook\n").unwrap();
        {
            let mut mgr = s.plans.lock().unwrap();
            let runtime = mgr.get_or_create("S1");
            runtime.set_plan(review.clone(), "# Stored by the hook\n".to_string());
            runtime.set_review_plan(review.clone(), "# Stored by the hook\n".to_string());
        }

        let saved =
            s.gf.run(&caller("S1"), "plan.save", json!({"content": "# X"}))
                .await;
        let got = s.gf.run(&caller("S1"), "plan.get", json!({})).await;

        assert_eq!(saved["ok"], true, "{saved}");
        assert_eq!(got["result"]["content"], "# X", "{got}");
        assert_eq!(std::fs::read_to_string(&review).unwrap(), "# X");
    }
}

mod openspec {
    use super::*;

    fn setup() -> (Gf, PathBuf) {
        let gf = Gf::new(FREE);
        let repo = gf.workspace("W1");
        gf.session("S1", "W1");
        let specs = repo.join("openspec");
        for dir in [
            "changes/a",
            "changes/archive/b",
            "changes/archive/old",
            "specs/s",
        ] {
            std::fs::create_dir_all(specs.join(dir)).unwrap();
        }
        std::fs::write(specs.join("changes/a/proposal.md"), "# A\n").unwrap();
        std::fs::write(specs.join("changes/archive/b/proposal.md"), "# B\n").unwrap();
        std::fs::write(specs.join("changes/archive/old/proposal.md"), "# Old\n").unwrap();
        std::fs::write(specs.join("specs/s/spec.md"), "# S\n").unwrap();
        (gf, repo)
    }

    #[tokio::test]
    async fn master_specs_fail_with_the_read_only_message() {
        let (gf, repo) = setup();

        let out = gf
            .run(
                &caller("S1"),
                "openspec.write",
                json!({"change": "_master", "path": "specs/a/spec.md", "content": "x"}),
            )
            .await;

        assert_eq!(reason(&out), "failed", "{out}");
        assert_eq!(
            out["error"]["message"], "master specs are read-only",
            "{out}"
        );
        assert!(!repo.join("openspec/specs/a").exists());
    }

    #[tokio::test]
    async fn an_archived_change_named_old_is_refused_with_its_message() {
        let (gf, repo) = setup();

        let out = gf
            .run(
                &caller("S1"),
                "openspec.write",
                json!({"change": "old", "path": "proposal.md", "content": "x"}),
            )
            .await;

        assert_eq!(reason(&out), "failed", "{out}");
        assert_eq!(
            out["error"]["message"], "change not found or is archived",
            "{out}"
        );
        assert_eq!(
            std::fs::read_to_string(repo.join("openspec/changes/archive/old/proposal.md")).unwrap(),
            "# Old\n"
        );
    }

    #[tokio::test]
    async fn the_list_carries_the_active_archived_and_master_entries() {
        let (gf, _repo) = setup();

        let out = gf.run(&caller("S1"), "openspec.list", json!({})).await;

        let changes = out["result"]["changes"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let status_of = |name: &str| {
            changes
                .iter()
                .find(|change| change["name"] == name)
                .map(|change| change["status"].clone())
        };
        assert_eq!(status_of("a"), Some(json!("active")), "{out}");
        assert_eq!(status_of("b"), Some(json!("archived")), "{out}");
        let master = changes.iter().find(|change| change["name"] == "_master");
        let listed = master
            .and_then(|entry| entry["specs"].as_array())
            .map(|specs| specs.iter().any(|spec| spec["name"] == "s"));
        assert_eq!(listed, Some(true), "{out}");
    }
}

mod push_failure {
    use super::*;

    #[tokio::test]
    async fn the_ctl_error_carries_the_core_failure_text() {
        let gf = Gf::new(FREE);
        let repo = gf.workspace("W1");
        let remote = gf.root().join("remote.git");
        std::fs::create_dir_all(&remote).unwrap();
        git(&remote, &["init", "-q", "--bare", "-b", "main"]);
        git(
            &repo,
            &["remote", "add", "origin", &remote.to_string_lossy()],
        );
        let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/one");
        std::fs::write(worktree.join("a.txt"), "1\n").unwrap();
        git(&worktree, &["add", "a.txt"]);
        git(&worktree, &["commit", "-q", "-m", "work"]);
        std::fs::write(repo.join("other.txt"), "2\n").unwrap();
        git(&repo, &["add", "other.txt"]);
        git(&repo, &["commit", "-q", "-m", "diverge"]);
        git(
            &repo,
            &["push", "-q", "origin", "main:refs/heads/nergal/one"],
        );

        let out = gf.run(&caller("S1"), "git.push", json!({})).await;

        assert_eq!(out["ok"], false, "{out}");
        let message = out["error"]["message"].as_str().unwrap_or_default();
        assert!(message.contains("git push failed:"), "{message}");
        assert!(message.contains("rejected"), "{message}");
    }
}
