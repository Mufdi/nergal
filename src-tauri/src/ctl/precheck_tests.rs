use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;

use crate::ctl::commands::git_files_support::*;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, std::path::PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
    (gf, worktree)
}

#[tokio::test]
async fn a_call_that_cannot_succeed_does_not_ask() {
    let (mut gf, _worktree) = setup(ON);
    gf.use_gh(gf.root().join("missing-gh"));
    gf.session("S2", "W1");

    let cases = [
        (
            "file.write",
            json!({"path": ".git/hooks/pre-commit", "content": "x"}),
            "path_denied",
        ),
        ("plan.approve", json!({}), "no_pending_review"),
        (
            "git.stage",
            json!({"path": "a", "all": true}),
            "invalid_args",
        ),
        (
            "pr.create",
            json!({"title": "t", "body": "b"}),
            "gh_unavailable",
        ),
        (
            "git.pull-target",
            json!({"target": "--allow-unrelated-histories"}),
            "invalid_args",
        ),
        (
            "session.cleanup-merged",
            json!({"session_id": "S1"}),
            "self_target",
        ),
    ];
    for (command, args, expected) in cases {
        let out = gf.run(&caller("S1"), command, args).await;
        assert_eq!(reason(&out), expected, "{command}: {out}");
    }

    assert_eq!(gf.prompts(), 0, "no confirm was shown for a doomed call");
}

#[tokio::test]
async fn the_dialog_names_the_target() {
    let (gf, _worktree) = setup(ON);
    gf.deny();

    gf.run(&caller("S1"), "git.push", json!({})).await;

    let details = gf.details(0);
    assert!(
        details.iter().any(|(_, value)| value.contains("S1")),
        "{details:?}"
    );
    assert!(
        details.iter().any(|(_, value)| value.contains("nergal/x")),
        "{details:?}"
    );
}

#[tokio::test]
async fn file_content_is_not_logged() {
    let (gf, _worktree) = setup(FREE);

    gf.run(
        &caller("S1"),
        "file.write",
        json!({"path": ".env", "content": "TOKEN=abc123"}),
    )
    .await;
    gf.run(
        &caller("S1"),
        "plan.save",
        json!({"content": "secret plan text"}),
    )
    .await;

    let rows = gf.env.rows();
    let write = rows.iter().find(|row| row.command == "file.write").unwrap();
    assert!(
        write.args_summary.contains("***(12 bytes)"),
        "{}",
        write.args_summary
    );
    assert!(
        !write.args_summary.contains("TOKEN"),
        "{}",
        write.args_summary
    );
    for row in rows.iter().filter(|row| row.command == "plan.save") {
        assert!(!row.args_summary.contains("secret plan text"));
    }
}

#[tokio::test]
async fn a_blocking_precheck_that_hangs_times_out() {
    let (mut gf, worktree) = setup(ON);
    gf.use_pools(0, 4);

    let started = std::time::Instant::now();
    let out = gf
        .run(
            &external_caller(),
            "session.cleanup-merged",
            json!({"session_id": "S1"}),
        )
        .await;

    assert_eq!(reason(&out), "command_timeout", "{out}");
    assert!(started.elapsed() < std::time::Duration::from_secs(40));
    assert_eq!(gf.prompts(), 0);
    assert!(worktree.exists());
}

#[tokio::test]
async fn gh_available_starts_no_process() {
    let (mut gf, _worktree) = setup(ON);
    let marker = gf.root().join("gh-ran");
    let gh = gf.stub_gh(&format!("touch '{}'", marker.display()));
    gf.use_gh(gh);
    gf.deny();

    gf.run(
        &caller("S1"),
        "pr.create",
        json!({"title": "t", "body": "b"}),
    )
    .await;

    assert!(
        !marker.exists(),
        "the availability check only stats the binary"
    );
}

#[tokio::test]
async fn pr_status_with_a_missing_gh_is_not_refused_by_the_precheck() {
    let (mut gf, _worktree) = setup(ON);
    gf.use_gh(gf.root().join("missing-gh"));

    let out = gf.run(&caller("S1"), "pr.status", json!({})).await;

    assert_ne!(reason(&out), "gh_unavailable", "{out}");
}

#[tokio::test]
async fn the_target_changed_between_dialog_and_allow() {
    let (gf, _worktree) = setup(ON);
    let repo = gf.root().join("repo-W1");
    let touched = Arc::new(AtomicBool::new(false));
    let seen = touched.clone();
    let env_ctx_db = gf.env.ctx.db.clone();
    gf.script(ConfirmStep::Do(
        Box::new(move || {
            let db = env_ctx_db.lock().unwrap();
            let _ = db.update_worktree_branch("S1", "nergal/other");
            seen.store(true, Ordering::SeqCst);
        }),
        ConfirmOutcome::Allow,
    ));

    let out = gf.run(&caller("S1"), "git.push", json!({})).await;

    assert!(touched.load(Ordering::SeqCst));
    assert_eq!(reason(&out), "target_changed", "{out}");
    let _ = repo;
}

mod browser_access {
    use serde_json::json;

    use crate::browser_agent::fake_host::{Rig, rig_with};
    use crate::browser_agent::host::BrowserAgentHost;
    use crate::ctl::precheck;
    use crate::ctl::registry::Precheck;
    use crate::mcp::CallerInfo;

    const GRANT: &str = "Allow this agent to control the browser pages of this session (read, click, type, run scripts, upload files) with no further prompts? Pages can use logins saved for this workspace.";

    fn rig() -> Rig {
        let rig = rig_with(crate::config::AgentControlConfig {
            enabled: true,
            free_mode: false,
        });
        rig.env.seed_workspace("W1");
        rig.env.seed_session("api-fix-id", "W1", "api-fix");
        rig
    }

    fn caller(session: Option<&str>) -> CallerInfo {
        CallerInfo {
            session: session.map(str::to_string),
            label: "api-fix".into(),
            peer_pid: None,
        }
    }

    #[tokio::test]
    async fn turning_access_on_forces_the_destructive_dialog_and_always_asks() {
        let rig = rig();

        let out = precheck::run(
            &rig.ctx,
            &caller(Some("api-fix-id")),
            Precheck::BrowserAccess,
            &json!({"enabled": true}),
        )
        .await
        .expect("precheck passes");

        assert_eq!(
            out.force_destructive,
            Some(
                "It gives this agent control of the browser pages of this session; the Grant line says what that covers."
            )
        );
        assert!(out.always_ask, "free mode must not skip this dialog");
        assert_eq!(out.pin_session.as_deref(), Some("api-fix-id"));
        let session = out
            .details
            .iter()
            .find(|d| d.label == "Session")
            .expect("Session line");
        assert_eq!(session.value, "api-fix (api-fix-id)");
        let grant = out
            .details
            .iter()
            .find(|d| d.label == "Grant")
            .expect("Grant line");
        assert!(grant.block);
        assert_eq!(grant.value, GRANT);
    }

    #[tokio::test]
    async fn turning_access_off_or_leaving_it_on_asks_nothing() {
        let rig = rig();

        let off = precheck::run(
            &rig.ctx,
            &caller(Some("api-fix-id")),
            Precheck::BrowserAccess,
            &json!({"enabled": false}),
        )
        .await
        .expect("precheck passes");
        rig.fake.set_on("api-fix-id", true);
        let already = precheck::run(
            &rig.ctx,
            &caller(Some("api-fix-id")),
            Precheck::BrowserAccess,
            &json!({"enabled": true}),
        )
        .await
        .expect("precheck passes");

        for out in [off, already] {
            assert_eq!(out.force_destructive, None);
            assert!(!out.always_ask);
        }
    }

    #[tokio::test]
    async fn an_unknown_or_missing_session_fails_the_precheck() {
        let rig = rig();

        let unknown = precheck::run(
            &rig.ctx,
            &caller(None),
            Precheck::BrowserAccess,
            &json!({"enabled": true, "session_id": "nope"}),
        )
        .await
        .err()
        .expect("unknown session fails");
        let missing = precheck::run(
            &rig.ctx,
            &caller(None),
            Precheck::BrowserAccess,
            &json!({"enabled": true}),
        )
        .await
        .err()
        .expect("no session fails");

        assert_eq!(unknown.reason, "unknown_session");
        assert_eq!(missing.reason, "session_required");
    }
}
