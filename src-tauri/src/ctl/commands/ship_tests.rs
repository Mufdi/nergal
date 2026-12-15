use serde_json::json;

use super::git_files_support::*;

const GH_OK: &str = r#"echo "$@" >> "$0.log"
case "$1 $2" in
  "pr create") echo https://example.invalid/o/r/pull/7 ;;
  "pr diff") head -c 1048576 /dev/zero | tr '\0' 'x' ;;
  "pr merge") exit 0 ;;
  "auth status") exit 0 ;;
  *) echo '{"number":7,"title":"t","state":"OPEN","url":"https://example.invalid/o/r/pull/7","mergeable":"MERGEABLE","headRefName":"nergal/x","baseRefName":"main","headRefOid":"abc123def","author":{"login":"octo"}}' ;;
esac"#;

struct Setup {
    gf: Gf,
    worktree: std::path::PathBuf,
    gh_log: std::path::PathBuf,
}

fn setup(control: crate::config::AgentControlConfig, gh_body: Option<&str>) -> Setup {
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
    let gh_log = std::path::PathBuf::from(format!("{}.log", gh.display()));
    gf.use_gh(gh);
    Setup {
        gf,
        worktree,
        gh_log,
    }
}

fn gh_calls(s: &Setup) -> String {
    std::fs::read_to_string(&s.gh_log).unwrap_or_default()
}

#[tokio::test]
async fn large_gh_output_completes() {
    let s = setup(ON, Some(GH_OK));

    let out =
        s.gf.run(
            &caller("S1"),
            "pr.diff",
            json!({"workspace_id": "W1", "pr_number": 7}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["truncated"], true);
    assert_eq!(
        out["result"]["diff_text"].as_str().map(str::len),
        Some(1_048_576)
    );
}

#[tokio::test]
async fn create_a_pr_and_get_the_url() {
    let s = setup(FREE, Some(GH_OK));
    git(&s.worktree, &["push", "-q", "-u", "origin", "nergal/x"]);

    let out =
        s.gf.run(
            &caller("S1"),
            "pr.create",
            json!({"title": "t", "body": "b"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["url"], "https://example.invalid/o/r/pull/7");
    assert_eq!(out["result"]["number"], 7);
}

#[tokio::test]
async fn create_a_pr_asks_while_free_mode_is_off() {
    let s = setup(ON, Some(GH_OK));
    s.gf.deny();

    let out =
        s.gf.run(
            &caller("S1"),
            "pr.create",
            json!({"title": "t", "body": "b"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(s.gf.prompts(), 1);
    assert!(!gh_calls(&s).contains("pr create"), "{}", gh_calls(&s));
}

#[tokio::test]
async fn a_hostile_ref_name_is_refused_before_any_dialog() {
    let s = setup(ON, Some(GH_OK));

    let out = s
        .gf
        .run(
            &caller("S1"),
            "ship.run",
            json!({"pr_title": "t", "pr_body": "b", "target_branch": "--allow-unrelated-histories"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(s.gf.prompts(), 0);
}

#[tokio::test]
async fn ship_in_free_mode_emits_the_stages() {
    let s = setup(FREE, Some(GH_OK));
    std::fs::write(s.worktree.join("n.txt"), "n\n").unwrap();
    git(&s.worktree, &["add", "n.txt"]);

    let out =
        s.gf.run(
            &caller("S1"),
            "ship.run",
            json!({"message": "m", "pr_title": "t", "pr_body": "b"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let stages: Vec<String> =
        s.gf.host()
            .emitted("ship:progress")
            .iter()
            .map(|event| event["stage"].as_str().unwrap_or_default().to_string())
            .collect();
    assert_eq!(stages, ["commit", "push", "pr"]);
}

#[tokio::test]
async fn ship_asks_while_free_mode_is_off() {
    let s = setup(ON, Some(GH_OK));
    std::fs::write(s.worktree.join("n.txt"), "n\n").unwrap();
    s.gf.deny();

    let out =
        s.gf.run(
            &caller("S1"),
            "ship.run",
            json!({"message": "m", "pr_title": "t", "pr_body": "b"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(git(&s.worktree, &["log", "-1", "--format=%s"]), "init");
    assert_eq!(gh_calls(&s), "");
}

#[tokio::test]
async fn merge_with_an_unknown_strategy() {
    let s = setup(FREE, Some(GH_OK));

    let out =
        s.gf.run(
            &caller("S1"),
            "pr.merge",
            json!({"workspace_id": "W1", "pr_number": 7, "strategy": "fast"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(!gh_calls(&s).contains("pr merge"));
}

#[tokio::test]
async fn merge_blocked_by_a_conflict() {
    let body = r#"if [ "$1 $2" = "pr view" ]; then echo '{"number":7,"title":"t","state":"OPEN","url":"u","mergeable":"CONFLICTING","headRefName":"nergal/x","baseRefName":"main","headRefOid":"abc123def"}'; exit 0; fi
echo "$@" >> "$0.log""#;
    let s = setup(FREE, Some(body));

    let out =
        s.gf.run(
            &caller("S1"),
            "pr.merge",
            json!({"workspace_id": "W1", "pr_number": 7, "strategy": "squash"}),
        )
        .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert!(out.to_string().contains("mergeable=false"), "{out}");
    assert!(!gh_calls(&s).contains("pr merge"));
}

#[tokio::test]
async fn auto_merge_asks() {
    let s = setup(ON, Some(GH_OK));
    s.gf.deny();

    let out =
        s.gf.run(&caller("S1"), "pr.auto-merge", json!({"pr_number": 7}))
            .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(!gh_calls(&s).contains("--auto"));
}

#[tokio::test]
async fn gh_missing() {
    let s = setup(ON, None);

    let out =
        s.gf.run(&caller("S1"), "pr.list", json!({"workspace_id": "W1"}))
            .await;
    let create =
        s.gf.run(
            &caller("S1"),
            "pr.create",
            json!({"title": "t", "body": "b"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(reason(&create), "gh_unavailable", "{create}");
    assert_eq!(s.gf.prompts(), 0, "a call that cannot succeed does not ask");
}

#[tokio::test]
async fn pr_checks_takes_one_selector_only() {
    let s = setup(ON, Some(GH_OK));

    let both =
        s.gf.run(
            &caller("S1"),
            "pr.checks",
            json!({"session_id": "S1", "workspace_id": "W1", "pr_number": 7}),
        )
        .await;
    let neither = s.gf.run(&external_caller(), "pr.checks", json!({})).await;

    assert_eq!(reason(&both), "invalid_args", "{both}");
    assert_eq!(reason(&neither), "invalid_args", "{neither}");
}

#[tokio::test]
async fn pr_list_times_out_instead_of_hanging() {
    let mut s = setup(ON, Some("sleep 60"));
    s.gf.short_read_limit();

    let started = std::time::Instant::now();
    let out =
        s.gf.run(&caller("S1"), "pr.list", json!({"workspace_id": "W1"}))
            .await;

    assert_eq!(reason(&out), "command_timeout", "{out}");
    assert!(started.elapsed() < std::time::Duration::from_secs(40));
}
