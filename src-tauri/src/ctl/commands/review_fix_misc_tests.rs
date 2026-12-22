use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::git_files_support::*;
use crate::ctl::fake_host::session_row;

const GH_BODY: &str = r#"echo "$@" >> "$0.log"
case "$1 $2" in
  "pr create") echo https://example.invalid/o/r/pull/7 ;;
  "pr view") echo '{"number":7,"title":"Add the thing","author":{"login":"octo"},"headRefName":"nergal/x","baseRefName":"main","headRefOid":"abc123def","state":"OPEN","url":"https://example.invalid/o/r/pull/7","mergeable":"MERGEABLE"}' ;;
  "pr merge") exit 0 ;;
  "auth status") exit 0 ;;
  *) exit 0 ;;
esac"#;

struct Ship {
    gf: Gf,
    worktree: PathBuf,
    gh_log: PathBuf,
}

fn ship_setup(control: crate::config::AgentControlConfig, gh_body: Option<&str>) -> Ship {
    let mut gf = Gf::new(control);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
    let remote = gf.root().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(
        &repo,
        &["remote", "add", "origin", &remote.to_string_lossy()],
    );
    git(&repo, &["push", "-q", "origin", "main"]);
    let gh = match gh_body {
        Some(body) => gf.stub_gh(body),
        None => gf.root().join("missing-gh"),
    };
    let gh_log = PathBuf::from(format!("{}.log", gh.display()));
    gf.use_gh(gh);
    Ship {
        gf,
        worktree,
        gh_log,
    }
}

fn gh_calls(s: &Ship) -> String {
    std::fs::read_to_string(&s.gh_log).unwrap_or_default()
}

#[tokio::test]
async fn the_merge_dialog_shows_the_pull_request_and_pins_its_head() {
    let s = ship_setup(ON, Some(GH_BODY));
    s.gf.allow();

    let out =
        s.gf.run(
            &caller("S1"),
            "pr.merge",
            json!({"workspace_id": "W1", "pr_number": 7}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let details = format!("{:?}", s.gf.details(0));
    for shown in ["Add the thing", "octo", "nergal/x", "main", "abc123def"] {
        assert!(details.contains(shown), "{shown} missing in {details}");
    }
    assert!(
        gh_calls(&s).contains("pr merge 7 --squash --match-head-commit abc123def"),
        "{}",
        gh_calls(&s)
    );
}

#[tokio::test]
async fn auto_merge_only_takes_the_pull_request_of_the_session_branch() {
    let other = GH_BODY.replace(
        "\"headRefName\":\"nergal/x\"",
        "\"headRefName\":\"someone/else\"",
    );
    let s = ship_setup(FREE, Some(&other));

    let refused =
        s.gf.run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
            .await;

    assert_eq!(reason(&refused), "invalid_args", "{refused}");
    assert!(!gh_calls(&s).contains("--auto"));

    let own = ship_setup(FREE, Some(GH_BODY));
    let allowed = own
        .gf
        .run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
        .await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert!(
        gh_calls(&own).contains("--auto --squash --match-head-commit abc123def"),
        "{}",
        gh_calls(&own)
    );
}

#[tokio::test]
async fn a_pull_request_view_without_the_head_fields_is_refused_before_any_dialog() {
    let no_oid = GH_BODY.replace("\"headRefOid\":\"abc123def\",", "");
    let s = ship_setup(ON, Some(&no_oid));
    let merge =
        s.gf.run(
            &caller("S1"),
            "pr.merge",
            json!({"workspace_id": "W1", "pr_number": 7}),
        )
        .await;
    assert_eq!(reason(&merge), "failed", "{merge}");
    assert_eq!(s.gf.prompts(), 0);
    assert!(!gh_calls(&s).contains("pr merge"));

    let no_ref = GH_BODY.replace("\"headRefName\":\"nergal/x\",", "");
    let t = ship_setup(ON, Some(&no_ref));
    let auto =
        t.gf.run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
            .await;
    assert_eq!(reason(&auto), "failed", "{auto}");
    assert_eq!(t.gf.prompts(), 0);
    assert!(!gh_calls(&t).contains("--auto"));
}

#[tokio::test]
async fn gh_missing_answers_before_any_dialog() {
    let s = ship_setup(ON, None);

    let merge =
        s.gf.run(
            &caller("S1"),
            "pr.merge",
            json!({"workspace_id": "W1", "pr_number": 7}),
        )
        .await;
    let auto =
        s.gf.run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
            .await;
    let status = s.gf.run(&caller("S1"), "pr.status", json!({})).await;

    assert_eq!(reason(&merge), "gh_unavailable", "{merge}");
    assert_eq!(reason(&auto), "gh_unavailable", "{auto}");
    assert_eq!(status["ok"], true, "{status}");
    assert_eq!(status["result"]["gh_available"], false, "{status}");
    assert_eq!(s.gf.prompts(), 0);
}

#[tokio::test]
async fn auto_merge_is_the_last_ship_stage() {
    let s = ship_setup(FREE, Some(GH_BODY));
    std::fs::write(s.worktree.join("n.txt"), "n\n").unwrap();
    git(&s.worktree, &["add", "n.txt"]);

    let out =
        s.gf.run(
            &caller("S1"),
            "ship.run",
            json!({"message": "m", "pr_title": "t", "pr_body": "b", "auto_merge": true}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let stages: Vec<String> =
        s.gf.host()
            .emitted("ship:progress")
            .iter()
            .map(|event| event["stage"].as_str().unwrap_or_default().to_string())
            .collect();
    assert_eq!(
        stages.last().map(String::as_str),
        Some("auto-merge"),
        "{stages:?}"
    );
}

#[tokio::test]
async fn a_push_that_outlives_the_caller_still_records_one_ok_row() {
    let s = ship_setup(FREE, Some(GH_BODY));
    let remote = s.gf.root().join("remote.git");
    let hook = remote.join("hooks/pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\nsleep 2\n").unwrap();
    git(
        &remote,
        &[
            "config",
            "core.hooksPath",
            &hook.parent().unwrap().to_string_lossy(),
        ],
    );
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(s.worktree.join("p.txt"), "p\n").unwrap();
    git(&s.worktree, &["add", "p.txt"]);
    git(&s.worktree, &["commit", "-q", "-m", "p"]);
    let ctx = s.gf.env.ctx.clone();
    let who = caller("S1");

    let call = tokio::spawn(async move {
        crate::ctl::execute(
            &ctx,
            &who,
            &json!({"command": "git.push", "args": {}}),
            crate::ctl::cancel::CancelToken::never(),
        )
        .await
    });
    let impatient = tokio::time::timeout(std::time::Duration::from_millis(300), async {
        std::future::pending::<()>().await
    })
    .await;
    assert!(impatient.is_err(), "the client gave up first");

    assert!(
        s.gf.env.rows().iter().all(|row| row.command != "git.push"),
        "no row before the push ends"
    );

    let out = call.await.unwrap();

    assert_eq!(out["ok"], true, "{out}");
    let rows: Vec<_> =
        s.gf.env
            .rows()
            .into_iter()
            .filter(|row| row.command == "git.push")
            .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].outcome, "ok");
    assert!(
        git(
            &s.gf.root().join("remote.git"),
            &["branch", "--list", "nergal/x"]
        )
        .contains("nergal/x")
    );
}

#[tokio::test]
async fn a_non_nergal_branch_is_invalid_for_commits_and_delete() {
    let gf = Gf::new(ON);
    gf.workspace("W1");
    gf.session("S1", "W1");

    let commits = gf
        .run(
            &caller("S1"),
            "branch.commits",
            json!({"workspace_id": "W1", "branch": "main"}),
        )
        .await;
    let delete = gf
        .run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "main", "expected_sha": "abc"}),
        )
        .await;

    assert_eq!(reason(&commits), "invalid_args", "{commits}");
    assert!(commits.to_string().contains("is not a Nergal branch name"));
    assert_eq!(reason(&delete), "invalid_args", "{delete}");
    assert_eq!(gf.prompts(), 0, "the name is checked before the dialog");
}

#[tokio::test]
async fn open_session_is_refused_for_low_disk_and_for_the_seventh_request() {
    let mut gf = Gf::new(FREE);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    git(&repo, &["branch", "nergal/feature"]);
    gf.runtime(|mut ctl| {
        ctl.free_disk = Arc::new(|_| 1024 * 1024 * 1024);
        ctl
    });
    gf.host()
        .set_open_branch(|_, _| Ok(session_row("S-new", "W1", "feature")));

    let low = gf
        .run(
            &caller("S1"),
            "branch.open-session",
            json!({"workspace_id": "W1", "branch": "nergal/feature"}),
        )
        .await;
    assert_eq!(reason(&low), "worktree_limit", "{low}");
    assert!(low.to_string().contains("disk"), "{low}");
    assert!(gf.host().open_branch_calls().is_empty());

    gf.runtime(|mut ctl| {
        ctl.free_disk = Arc::new(|_| 50 * 1024 * 1024 * 1024);
        ctl
    });
    let mut last = json!({});
    for _ in 0..7 {
        gf.host()
            .script_frontend("session.activate-new", vec![Ok(json!({}))]);
        last = gf
            .run(
                &caller("S1"),
                "branch.open-session",
                json!({"workspace_id": "W1", "branch": "nergal/feature"}),
            )
            .await;
    }
    assert_eq!(reason(&last), "rate_limited", "{last}");
}

#[tokio::test]
async fn open_a_file_in_an_available_editor() {
    let mut gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    type Launches = Arc<Mutex<Vec<(String, Option<PathBuf>)>>>;
    let launched: Launches = Arc::default();
    let record = launched.clone();
    gf.runtime(|ctl| {
        ctl.with_editors(crate::ctl::EditorHooks {
            which: Box::new(|command| Some(format!("/fake/{command}"))),
            spawn: Box::new(move |command, _cwd, file| {
                record
                    .lock()
                    .unwrap()
                    .push((command.to_string(), file.map(PathBuf::from)));
                Ok(())
            }),
        })
    });

    let out = gf
        .run(
            &caller("S1"),
            "file.open-in-editor",
            json!({"editor_id": "code", "path": "a.txt"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let launched = launched.lock().unwrap();
    assert_eq!(launched.len(), 1);
    assert!(launched[0].0.starts_with("/fake/"), "{launched:?}");
    assert!(launched[0].1.as_ref().is_some_and(|f| f.ends_with("a.txt")));
}

#[tokio::test]
async fn cleanup_refuses_when_the_session_changed_after_the_dialog() {
    let gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    gf.session("S0", "W1");
    let worktree = gf.worktree_session("S2", "W1", &repo, "nergal/two");
    gf.host().set_cleanup(|_| {
        Ok(crate::commands::CleanupResult {
            deleted: true,
            warnings: vec![],
            archived_plans_path: None,
        })
    });
    let dirty = worktree.join("late.txt");
    gf.script(crate::ctl::fake_host::ConfirmStep::Do(
        Box::new(move || std::fs::write(&dirty, "work done while the dialog was open\n").unwrap()),
        crate::ctl::host::ConfirmOutcome::Allow,
    ));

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

#[tokio::test]
async fn the_ssh_probe_waits_for_the_first_git_or_gh_start() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let pools = crate::ctl::commands::blocking::Pools::new(1, 1);

    let before = crate::ctl::commands::blocking::run_read(
        &pools,
        crate::ctl::commands::blocking::Pool::Local,
        Some(dir.path()),
        || Ok(crate::worktree::no_prompt_probed()),
    )
    .await
    .unwrap();
    let cwd = dir.path().to_path_buf();
    let after = crate::ctl::commands::blocking::run_read(
        &pools,
        crate::ctl::commands::blocking::Pool::Local,
        Some(dir.path()),
        move || {
            crate::worktree::current_branch(&cwd).map_err(|e| e.to_string())?;
            Ok(crate::worktree::no_prompt_probed())
        },
    )
    .await
    .unwrap();

    assert_eq!(before, None, "a read that starts no git never probes");
    assert!(after.is_some(), "the first git start probes once");
}
