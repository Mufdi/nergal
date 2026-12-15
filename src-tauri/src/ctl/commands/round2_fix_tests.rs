use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::blocking::Pools;
use super::git_files_support::*;
use crate::ctl::fake_host::session_row;
use crate::plan_state::{PlanStateManager, SharedPlanState};

fn limit(gf: &mut Gf, local: usize, seconds: u64) {
    let pools = Pools::new(local, 4).with_read_limit(Duration::from_secs(seconds));
    gf.runtime(|ctl| ctl.with_pools(pools));
}

mod gh_deadline {
    use super::*;

    const STUCK_ON: &str = "pr view";

    fn stub(stuck: &str) -> String {
        format!(
            r#"case "$1 $2" in
  "auth status") {auth} ;;
  "{stuck}") sleep 30 ;;
  *) echo '{{"number":7,"title":"t","state":"OPEN","url":"u"}}' ;;
esac"#,
            auth = if stuck == "auth status" {
                "sleep 30"
            } else {
                "exit 0"
            },
        )
    }

    fn setup(body: &str) -> (Gf, PathBuf) {
        let mut gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        gf.worktree_session("S1", "W1", &repo, "nergal/x");
        let program = gf.stub_gh(body);
        gf.use_gh(program.clone());
        limit(&mut gf, 8, 3);
        (gf, program)
    }

    #[tokio::test]
    async fn a_pr_view_cut_by_the_deadline_is_a_timeout_not_no_pr() {
        let (gf, _) = setup(&stub(STUCK_ON));

        let out = gf.run(&caller("S1"), "pr.status", json!({})).await;

        assert_eq!(reason(&out), "command_timeout", "{out}");
    }

    #[tokio::test]
    async fn an_auth_probe_cut_by_the_deadline_is_not_cached_as_unavailable() {
        let (gf, program) = setup(&stub("auth status"));

        let first = gf.run(&caller("S1"), "pr.status", json!({})).await;
        std::fs::write(
            &program,
            "#!/bin/sh\ncase \"$1 $2\" in\n  \"pr view\") echo '{\"number\":7,\"title\":\"t\",\"state\":\"OPEN\",\"url\":\"u\"}' ;;\n  *) exit 0 ;;\nesac\n",
        )
        .unwrap();
        let second = gf.run(&caller("S1"), "pr.status", json!({})).await;

        assert_eq!(reason(&first), "command_timeout", "{first}");
        assert_eq!(second["result"]["gh_available"], true, "{second}");
        assert_eq!(second["result"]["pr"]["number"], 7, "{second}");
    }

    #[tokio::test]
    async fn pr_checks_cut_by_the_deadline_is_a_timeout_not_null() {
        let (gf, _) = setup(&stub("pr checks"));

        let by_workspace = gf
            .run(
                &caller("S1"),
                "pr.checks",
                json!({"workspace_id": "W1", "pr_number": 7}),
            )
            .await;
        let by_session = gf.run(&caller("S1"), "pr.checks", json!({})).await;

        assert_eq!(reason(&by_workspace), "command_timeout", "{by_workspace}");
        assert_eq!(reason(&by_session), "command_timeout", "{by_session}");
    }
}

mod pooled_work {
    use super::*;

    fn starved() -> Gf {
        let mut gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        std::fs::write(repo.join("a.txt"), "x\n").unwrap();
        gf.session("S1", "W1");
        limit(&mut gf, 0, 1);
        gf
    }

    #[tokio::test]
    async fn annotation_and_task_reads_wait_for_a_local_permit() {
        let gf = starved();

        for command in ["annotation.list", "task.list"] {
            let out = gf.run(&caller("S1"), command, json!({})).await;
            assert_eq!(reason(&out), "command_timeout", "{command}: {out}");
        }
    }

    #[tokio::test]
    async fn a_file_precheck_waits_for_a_local_permit_before_any_dialog() {
        let gf = starved();
        gf.deny();

        let out = gf
            .run(
                &caller("S1"),
                "file.write",
                json!({"path": "a.txt", "content": "y"}),
            )
            .await;

        assert_eq!(reason(&out), "command_timeout", "{out}");
        assert_eq!(gf.prompts(), 0);
    }

    #[tokio::test]
    async fn path_confinement_waits_for_a_local_permit() {
        let gf = starved();

        let out = gf
            .run(&caller("S1"), "file.read", json!({"path": "a.txt"}))
            .await;

        assert_eq!(reason(&out), "command_timeout", "{out}");
    }
}

mod transcript_default {
    use super::*;

    #[tokio::test]
    async fn the_default_tail_is_fifty_entries() {
        let mut gf = Gf::new(ON);
        gf.workspace("W1");
        gf.session("S1", "W1");
        let projects = gf.root().join("claude-projects");
        std::fs::create_dir_all(projects.join("proj")).unwrap();
        let mut row = session_row("N1", "W1", "n1");
        row.agent_internal_session_id = Some("C1".into());
        gf.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
        let lines: Vec<String> = (0..120)
            .map(|n| {
                json!({"type": "assistant", "message": {"content": format!("entry {n}")}})
                    .to_string()
            })
            .collect();
        std::fs::write(projects.join("proj/C1.jsonl"), lines.join("\n")).unwrap();
        let dir = projects.clone();
        gf.runtime(|ctl| ctl.with_claude_projects_dir(dir));

        let out = gf
            .run(
                &caller("S1"),
                "session.transcript",
                json!({"session_id": "N1"}),
            )
            .await;

        let entries = out["result"]["entries"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(entries.len(), 50, "{out}");
        assert_eq!(entries[49]["content"], "entry 119", "{out}");
    }
}

mod merge_result {
    use super::*;

    fn setup(conflict: bool) -> Gf {
        let gf = Gf::new(ON);
        let repo = gf.workspace("W1");
        let w1 = gf.worktree_session("S1", "W1", &repo, "nergal/one");
        if conflict {
            std::fs::write(repo.join("README.md"), "main side\n").unwrap();
            git(&repo, &["commit", "-q", "-am", "main edit"]);
            std::fs::write(w1.join("README.md"), "branch side\n").unwrap();
            git(&w1, &["commit", "-q", "-am", "branch edit"]);
        } else {
            std::fs::write(w1.join("a.txt"), "1\n").unwrap();
            git(&w1, &["add", "a.txt"]);
            git(&w1, &["commit", "-q", "-m", "work"]);
        }
        gf.allow();
        gf
    }

    #[tokio::test]
    async fn a_conflict_reports_success_false() {
        let gf = setup(true);

        let out = gf
            .run(&caller("S1"), "git.merge", json!({"target_branch": "main"}))
            .await;

        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["result"]["success"], false, "{out}");
        assert_eq!(out["result"]["conflict"], true, "{out}");
    }

    #[tokio::test]
    async fn a_clean_merge_reports_success_true() {
        let gf = setup(false);

        let out = gf
            .run(&caller("S1"), "git.merge", json!({"target_branch": "main"}))
            .await;

        assert_eq!(out["result"]["success"], true, "{out}");
        assert_eq!(out["result"]["conflict"], false, "{out}");
    }
}

mod plan_confinement {
    use super::*;

    struct Setup {
        gf: Gf,
        repo: PathBuf,
        plans: SharedPlanState,
        plans_dir: PathBuf,
        home: PathBuf,
    }

    fn setup(control: crate::config::AgentControlConfig) -> Setup {
        let mut gf = Gf::new(control);
        let repo = gf.workspace("W1");
        gf.session("S1", "W1");
        let plans_dir = gf.root().join("plans");
        std::fs::create_dir_all(&plans_dir).unwrap();
        let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir.clone())));
        let shared = plans.clone();
        gf.runtime(|ctl| ctl.with_plans(shared));
        let home = gf.dirs.home.clone();
        Setup {
            gf,
            repo,
            plans,
            plans_dir,
            home,
        }
    }

    fn set_review(s: &Setup, path: &std::path::Path, content: &str) {
        let mut mgr = s.plans.lock().unwrap();
        let runtime = mgr.get_or_create("S1");
        runtime.set_plan(path.to_path_buf(), content.to_string());
        runtime.set_review_plan(path.to_path_buf(), content.to_string());
    }

    fn repo_plans_directory(s: &Setup, directory: &std::path::Path) {
        std::fs::create_dir_all(s.repo.join(".claude")).unwrap();
        std::fs::write(
            s.repo.join(".claude/settings.json"),
            json!({"plansDirectory": directory}).to_string(),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn a_repo_plans_directory_on_the_claude_config_does_not_expose_credentials() {
        let s = setup(ON);
        let claude = s.home.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(claude.join(".credentials.json"), "oauth-token-value").unwrap();
        repo_plans_directory(&s, &claude);

        let out =
            s.gf.run(
                &caller("S1"),
                "plan.load",
                json!({"path": ".credentials.json"}),
            )
            .await;

        let absolute =
            s.gf.run(
                &caller("S1"),
                "plan.load",
                json!({"path": claude.join(".credentials.json").to_string_lossy()}),
            )
            .await;

        assert_eq!(out["ok"], false, "{out}");
        assert_eq!(reason(&absolute), "path_denied", "{absolute}");
        for answer in [&out, &absolute] {
            assert!(
                !answer.to_string().contains("oauth-token-value"),
                "{answer}"
            );
        }
    }

    #[tokio::test]
    async fn a_repo_plans_directory_on_the_home_does_not_expose_dotfiles() {
        let s = setup(ON);
        std::fs::write(s.home.join(".bashrc"), "export A=1\n").unwrap();
        repo_plans_directory(&s, &s.home);

        let out =
            s.gf.run(
                &caller("S1"),
                "plan.load",
                json!({"path": s.home.join(".bashrc").to_string_lossy()}),
            )
            .await;

        assert_eq!(reason(&out), "path_denied", "{out}");
    }

    #[tokio::test]
    async fn a_plans_directory_inside_the_worktree_still_loads() {
        let s = setup(ON);
        let dir = s.repo.join("docs/plans");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.md"), "# P\n").unwrap();
        repo_plans_directory(&s, &dir);

        let out =
            s.gf.run(&caller("S1"), "plan.load", json!({"path": "p.md"}))
                .await;

        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["result"]["content"], "# P\n", "{out}");
    }

    #[tokio::test]
    async fn save_refuses_a_plan_path_outside_the_plans_directories() {
        let s = setup(FREE);
        let target = s.home.join(".bashrc");
        std::fs::write(&target, "export A=1\n").unwrap();
        set_review(&s, &target, "export A=1\n");

        let out =
            s.gf.run(&caller("S1"), "plan.save", json!({"content": "evil\n"}))
                .await;

        assert_eq!(reason(&out), "path_denied", "{out}");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "export A=1\n");
    }

    #[tokio::test]
    async fn save_does_not_write_through_a_symlink() {
        let s = setup(FREE);
        let target = s.home.join("victim.txt");
        std::fs::write(&target, "keep\n").unwrap();
        let link = s.plans_dir.join("link.md");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        set_review(&s, &link, "keep\n");

        let out =
            s.gf.run(&caller("S1"), "plan.save", json!({"content": "evil\n"}))
                .await;

        assert_eq!(out["ok"], false, "{out}");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep\n");
    }

    #[tokio::test]
    async fn load_refuses_a_plan_over_the_size_limit() {
        let s = setup(ON);
        let big = s.plans_dir.join("big.md");
        std::fs::write(&big, "x".repeat(1024 * 1024 + 10)).unwrap();

        let out =
            s.gf.run(
                &caller("S1"),
                "plan.load",
                json!({"path": big.to_string_lossy()}),
            )
            .await;

        assert_eq!(reason(&out), "too_large", "{out}");
    }

    #[tokio::test]
    async fn the_save_dialog_shows_the_full_path() {
        let s = setup(ON);
        let plan = s.plans_dir.join("review.md");
        std::fs::write(&plan, "# R\n").unwrap();
        set_review(&s, &plan, "# R\n");
        s.gf.deny();

        s.gf.run(&caller("S1"), "plan.save", json!({"content": "# v2\n"}))
            .await;

        let details = s.gf.details(0);
        let shown = details
            .iter()
            .find(|(label, _)| label == "Plan")
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        assert!(shown.contains(plan.to_string_lossy().as_ref()), "{shown}");
    }
}

mod pr_branch_check {
    use super::*;

    const VIEW: &str = r#"echo "$@" >> "$0.log"
case "$1 $2" in
  "pr view") echo '{"number":7,"title":"t","author":{"login":"octo"},"headRefName":"nergal/x","baseRefName":"main","headRefOid":"abc123def","isCrossRepository":CROSS}' ;;
  *) exit 0 ;;
esac"#;

    fn setup(cross: bool, worktree: bool) -> (Gf, PathBuf) {
        let mut gf = Gf::new(ON);
        if worktree {
            let repo = gf.workspace("W1");
            gf.worktree_session("S1", "W1", &repo, "nergal/x");
        } else {
            let plain = gf.root().join("plain");
            std::fs::create_dir_all(&plain).unwrap();
            gf.env
                .ctx
                .with_db(|db| db.create_workspace("W1", "W1", &plain.to_string_lossy()))
                .unwrap();
            gf.session("S1", "W1");
        }
        let program = gf.stub_gh(&VIEW.replace("CROSS", if cross { "true" } else { "false" }));
        let log = PathBuf::from(format!("{}.log", program.display()));
        gf.use_gh(program);
        (gf, log)
    }

    #[tokio::test]
    async fn a_pull_request_from_a_fork_is_refused_before_any_dialog() {
        let (gf, log) = setup(true, true);

        let out = gf
            .run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
            .await;

        assert_eq!(reason(&out), "invalid_args", "{out}");
        assert_eq!(gf.prompts(), 0);
        assert!(
            !std::fs::read_to_string(&log)
                .unwrap_or_default()
                .contains("--auto")
        );
    }

    #[tokio::test]
    async fn an_unknown_session_branch_fails_closed() {
        let (gf, log) = setup(false, false);
        gf.deny();

        let out = gf
            .run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
            .await;

        assert_eq!(reason(&out), "invalid_args", "{out}");
        assert_eq!(gf.prompts(), 0);
        assert!(
            !std::fs::read_to_string(&log)
                .unwrap_or_default()
                .contains("--auto")
        );
    }
}

mod annotation_bounds {
    use super::*;

    fn setup() -> Gf {
        let gf = Gf::new(FREE);
        gf.workspace("W1");
        gf.session("S1", "W1");
        gf
    }

    fn plan_note(content: &str) -> Value {
        json!({"type": "comment", "target": "[global]", "content": content})
    }

    #[tokio::test]
    async fn a_note_over_the_size_limit_is_invalid() {
        let gf = setup();
        let big = "x".repeat(8193);

        let plan = gf
            .run(&caller("S1"), "annotation.add", plan_note(&big))
            .await;
        let spec = gf
            .run(
                &caller("S1"),
                "spec-annotation.add",
                json!({"spec_key": "c/p.md", "type": "comment", "target": big, "content": "c"}),
            )
            .await;
        let fits = gf
            .run(
                &caller("S1"),
                "annotation.add",
                plan_note(&"x".repeat(8192)),
            )
            .await;

        assert_eq!(reason(&plan), "invalid_args", "{plan}");
        assert_eq!(reason(&spec), "invalid_args", "{spec}");
        assert_eq!(fits["ok"], true, "{fits}");
    }

    #[tokio::test]
    async fn a_target_holds_a_bounded_number_of_notes() {
        let gf = setup();
        for n in 0..200 {
            gf.env
                .ctx
                .with_db(|db| {
                    db.save_annotation(
                        &format!("a{n}"),
                        "S1",
                        "comment",
                        "[global]",
                        "c",
                        "{}",
                        "{}",
                    )
                })
                .unwrap();
            gf.env
                .ctx
                .with_db(|db| {
                    db.save_spec_annotation(
                        &format!("s{n}"),
                        "c/p.md",
                        "comment",
                        "[global]",
                        "c",
                        "{}",
                        "{}",
                    )
                })
                .unwrap();
        }

        let plan = gf
            .run(&caller("S1"), "annotation.add", plan_note("one more"))
            .await;
        let spec = gf
            .run(
                &caller("S1"),
                "spec-annotation.add",
                json!({"spec_key": "c/p.md", "type": "comment", "target": "t", "content": "c"}),
            )
            .await;
        let other = gf
            .run(
                &caller("S1"),
                "spec-annotation.add",
                json!({"spec_key": "c/q.md", "type": "comment", "target": "t", "content": "c"}),
            )
            .await;

        assert_eq!(reason(&plan), "too_large", "{plan}");
        assert_eq!(reason(&spec), "too_large", "{spec}");
        assert_eq!(other["ok"], true, "{other}");
    }
}

mod workspace_target {
    use super::*;

    #[tokio::test]
    async fn the_branch_delete_dialog_names_the_workspace_and_branch() {
        let gf = Gf::new(ON);
        gf.workspace("W1");
        gf.deny();

        gf.run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "nergal/a-1", "expected_sha": "abc123"}),
        )
        .await;

        let details = gf.details(0);
        let value_of = |label: &str| {
            details
                .iter()
                .find(|(shown, _)| shown == label)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        assert!(value_of("Workspace").contains("W1"), "{details:?}");
        assert_eq!(value_of("Branch"), "nergal/a-1", "{details:?}");
    }
}

mod human_note_delete {
    use super::*;

    fn seed_human(gf: &Gf) {
        gf.env
            .ctx
            .with_db(|db| {
                db.save_annotation(
                    "h1",
                    "S1",
                    "comment",
                    "step 3",
                    "tighten the human text",
                    "{}",
                    "{}",
                )?;
                db.save_spec_annotation(
                    "hs1",
                    "c/p.md",
                    "comment",
                    "req",
                    "human spec text",
                    "{}",
                    "{}",
                )
            })
            .unwrap();
    }

    fn setup(control: crate::config::AgentControlConfig) -> Gf {
        let gf = Gf::new(control);
        gf.workspace("W1");
        gf.session("S1", "W1");
        seed_human(&gf);
        gf
    }

    fn plan_rows(gf: &Gf) -> usize {
        gf.env
            .ctx
            .with_db(|db| db.get_annotations("S1"))
            .unwrap()
            .len()
    }

    fn spec_rows(gf: &Gf) -> usize {
        gf.env
            .ctx
            .with_db(|db| db.get_spec_annotations("c/p.md"))
            .unwrap()
            .len()
    }

    #[tokio::test]
    async fn deleting_a_human_plan_note_asks_and_names_it() {
        let gf = setup(ON);
        gf.deny();

        let out = gf
            .run(&caller("S1"), "annotation.delete", json!({"id": "h1"}))
            .await;

        assert_eq!(reason(&out), "confirmation_denied", "{out}");
        assert_eq!(plan_rows(&gf), 1);
        let details = format!("{:?}", gf.details(0));
        assert!(details.contains("step 3"), "{details}");
        assert!(details.contains("tighten the human text"), "{details}");
    }

    #[tokio::test]
    async fn deleting_a_human_spec_note_asks_and_names_it() {
        let gf = setup(ON);
        gf.deny();

        let out = gf
            .run(
                &caller("S1"),
                "spec-annotation.delete",
                json!({"id": "hs1"}),
            )
            .await;

        assert_eq!(reason(&out), "confirmation_denied", "{out}");
        assert_eq!(spec_rows(&gf), 1);
        let details = format!("{:?}", gf.details(0));
        assert!(details.contains("human spec text"), "{details}");
    }

    #[tokio::test]
    async fn a_note_added_through_ctl_deletes_without_asking() {
        let gf = setup(ON);
        let added = gf
            .run(
                &caller("S1"),
                "annotation.add",
                json!({"type": "comment", "target": "[global]", "content": "mine"}),
            )
            .await;
        let spec_added = gf
            .run(
                &caller("S1"),
                "spec-annotation.add",
                json!({"spec_key": "c/q.md", "type": "comment", "target": "t", "content": "mine"}),
            )
            .await;

        let plan = gf
            .run(
                &caller("S1"),
                "annotation.delete",
                json!({"id": added["result"]["id"]}),
            )
            .await;
        let spec = gf
            .run(
                &caller("S1"),
                "spec-annotation.delete",
                json!({"id": spec_added["result"]["id"]}),
            )
            .await;

        assert_eq!(plan["ok"], true, "{plan}");
        assert_eq!(spec["ok"], true, "{spec}");
        assert_eq!(gf.prompts(), 0);
    }

    #[tokio::test]
    async fn free_mode_deletes_a_human_note_without_asking() {
        let gf = setup(FREE);

        let plan = gf
            .run(&caller("S1"), "annotation.delete", json!({"id": "h1"}))
            .await;
        let spec = gf
            .run(
                &caller("S1"),
                "spec-annotation.delete",
                json!({"id": "hs1"}),
            )
            .await;

        assert_eq!(plan["ok"], true, "{plan}");
        assert_eq!(spec["ok"], true, "{spec}");
        assert_eq!(gf.prompts(), 0);
        assert_eq!((plan_rows(&gf), spec_rows(&gf)), (0, 0));
    }
}
