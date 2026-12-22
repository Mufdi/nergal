use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::git_files_support::*;
use crate::commands::ship_pr::{ShipArgs, create_pr_core, git_ship_core};
use crate::worktree::GhBin;

const PR_URL: &str = "https://github.com/o/r/pull/12";
const OPEN_PR_12: &str = r#"{"number":12,"title":"t","state":"OPEN","url":"https://github.com/o/r/pull/12","headRefName":"nergal/x","baseRefName":"main","headRefOid":"abc123def","author":{"login":"octo"}}"#;

/// Another test thread may fork while the stub is still open for writing, and that makes the
/// first spawn fail with ETXTBSY.
fn wait_until_spawnable(path: &std::path::Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match Command::new(path).arg("probe").output() {
            Ok(_) => return,
            Err(error) => assert!(Instant::now() < deadline, "stub never spawned: {error}"),
        }
        std::thread::yield_now();
    }
}

/// A `gh` whose `$1 $2` cases are given by the test; every call is logged.
fn stub(gf: &Gf, cases: &str) -> PathBuf {
    let path = gf.stub_gh(&format!(
        "[ \"$1\" = probe ] && exit 0\necho \"$@\" >> \"$0.log\"\ncase \"$1 $2\" in\n{cases}\n*) echo \"unexpected: $*\" >&2; exit 9 ;;\nesac"
    ));
    wait_until_spawnable(&path);
    path
}

fn fails(stderr: &str) -> String {
    format!("cat >&2 <<'EOF'\n{stderr}\nEOF\nexit 1")
}

fn prints(stdout: &str) -> String {
    format!("cat <<'EOF'\n{stdout}\nEOF\nexit 0")
}

/// `gh` 2.108.0 has no `conclusion` field on `pr checks` and exits 1 when a check did not pass.
fn checks_case(rows: &str, exit: u8) -> String {
    format!(
        "case \"$*\" in\n*conclusion*) echo 'Unknown JSON field: \"conclusion\"' >&2; exit 1 ;;\n*bucket*) echo '{rows}'; exit {exit} ;;\n*) echo 'bucket was not requested' >&2; exit 1 ;;\nesac"
    )
}

struct GhOnly {
    gf: Gf,
}

impl GhOnly {
    fn new() -> Self {
        Self { gf: Gf::new(ON) }
    }

    fn gh(&self, cases: &str) -> GhBin {
        GhBin::new(stub(&self.gf, cases))
    }
}

fn read_status(cases: &str) -> Result<Option<crate::worktree::PrInfo>, String> {
    let fx = GhOnly::new();
    let gh = fx.gh(cases);
    crate::worktree::pr_status(&gh, fx.gf.root(), "feat-x").map_err(|e| format!("{e:#}"))
}

fn read_checks(cases: &str) -> Result<crate::worktree::PrChecks, String> {
    let fx = GhOnly::new();
    let gh = fx.gh(cases);
    crate::worktree::pr_checks(&gh, fx.gf.root(), 12).map_err(|e| format!("{e:#}"))
}

#[test]
fn a_branch_without_a_pr_answers_has_pr_false() {
    let answer = read_status(&format!(
        "\"pr view\") {} ;;",
        fails(r#"no pull requests found for branch "feat-x""#)
    ));

    assert!(matches!(answer, Ok(None)), "{:?}", answer.err());
}

#[test]
fn a_repository_without_a_github_remote_has_no_pr() {
    for stderr in [
        "no git remotes found",
        "none of the git remotes configured for this repository point to a known GitHub host. To tell gh about a new GitHub host, please use `gh auth login`",
    ] {
        let answer = read_status(&format!("\"pr view\") {} ;;", fails(stderr)));

        assert!(matches!(answer, Ok(None)), "{stderr}: {:?}", answer.err());
    }
}

#[test]
fn a_gh_failure_is_an_error() {
    let answer = read_status(&format!(
        "\"pr view\") {} ;;",
        fails("HTTP 401: Bad credentials")
    ));

    let error = answer.map(|pr| pr.map(|pr| pr.number)).unwrap_err();
    assert!(error.contains("gh pr view"), "{error}");
    assert!(error.contains("HTTP 401: Bad credentials"), "{error}");
}

#[test]
fn a_gh_that_does_not_start_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let gh = GhBin::new(dir.path().join("missing-gh"));

    let answer = crate::worktree::pr_status(&gh, dir.path(), "feat-x");

    let error = answer
        .map(|pr| pr.map(|pr| pr.number))
        .map_err(|e| format!("{e:#}"))
        .unwrap_err();
    assert!(error.contains("gh pr view"), "{error}");
}

#[test]
fn an_unreadable_gh_answer_is_an_error() {
    for stdout in ["not json", "{}"] {
        let answer = read_status(&format!("\"pr view\") {} ;;", prints(stdout)));

        let error = answer
            .map(|pr| pr.map(|pr| pr.number))
            .expect_err(&format!("`{stdout}` was taken as an answer"));
        assert!(error.contains("gh pr view"), "{stdout}: {error}");
    }
}

#[test]
fn checks_are_counted_by_result() {
    let rows = r#"[{"state":"SUCCESS","bucket":"pass"},{"state":"SUCCESS","bucket":"pass"},{"state":"SKIPPED","bucket":"skipping"},{"state":"FAILURE","bucket":"fail"},{"state":"CANCELLED","bucket":"cancel"},{"state":"IN_PROGRESS","bucket":"pending"}]"#;

    let checks = read_checks(&format!("\"pr checks\") {} ;;", checks_case(rows, 1))).unwrap();

    assert_eq!(
        (checks.passing, checks.failing, checks.pending, checks.total),
        (3, 2, 1, 6)
    );
}

#[test]
fn a_pull_request_without_checks_has_a_total_of_0() {
    let checks = read_checks(&format!(
        "\"pr checks\") {} ;;",
        fails("no checks reported on the 'feat-x' branch")
    ))
    .unwrap();

    assert_eq!(
        (checks.passing, checks.failing, checks.pending, checks.total),
        (0, 0, 0, 0)
    );
}

#[test]
fn a_failed_checks_read_is_an_error() {
    let answer = read_checks(&format!(
        "\"pr checks\") {} ;;",
        fails("HTTP 502: Bad Gateway")
    ));

    let error = answer.map(|checks| checks.total).unwrap_err();
    assert!(error.contains("gh pr checks"), "{error}");
    assert!(error.contains("HTTP 502: Bad Gateway"), "{error}");
}

struct Session {
    gf: Gf,
    worktree: PathBuf,
    gh: PathBuf,
}

/// Session S1 of workspace W1 on branch `nergal/x`, with a local bare `origin`.
fn session(cases: &str) -> Session {
    session_on("nergal/x", cases)
}

fn session_on(branch: &str, cases: &str) -> Session {
    let mut gf = Gf::new(FREE);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, branch);
    let remote = gf.root().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(
        &repo,
        &["remote", "add", "origin", &remote.to_string_lossy()],
    );
    git(&repo, &["push", "-q", "origin", "main"]);
    let gh = stub(&gf, &format!("\"auth status\") exit 0 ;;\n{cases}"));
    gf.use_gh(gh.clone());
    Session { gf, worktree, gh }
}

impl Session {
    fn calls(&self) -> String {
        std::fs::read_to_string(format!("{}.log", self.gh.display())).unwrap_or_default()
    }

    async fn run(&self, command: &str, args: Value) -> Value {
        self.gf.run(&caller("S1"), command, args).await
    }
}

fn assert_failed_with_502(out: &Value) {
    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(reason(out), "failed", "{out}");
    let message = out["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("HTTP 502: Bad Gateway"), "{out}");
}

fn create_then_failed_read() -> String {
    format!(
        "\"pr create\") {} ;;\n\"pr view\") {} ;;\n\"pr merge\") exit 0 ;;",
        prints(PR_URL),
        fails("HTTP 502: Bad Gateway")
    )
}

#[test]
fn a_created_pr_survives_a_failed_read() {
    let s = session(&create_then_failed_read());
    let gh = GhBin::new(&s.gh);
    let db = s.gf.env.ctx.db.clone();

    let created =
        create_pr_core(&db, "S1", "title", "body", &gh).map(|pr| (pr.url, pr.number, pr.state));

    assert_eq!(created, Ok((PR_URL.to_string(), 12, "OPEN".to_string())));
}

#[test]
fn auto_merge_runs_after_a_failed_read() {
    let s = session(&create_then_failed_read());
    std::fs::write(s.worktree.join("n.txt"), "n\n").unwrap();
    git(&s.worktree, &["add", "n.txt"]);
    let db = s.gf.env.ctx.db.clone();
    let auto_merge = Mutex::new(Vec::new());

    let shipped = git_ship_core(
        &db,
        "S1",
        &ShipArgs {
            message: Some("ship it"),
            pr_title: "title",
            pr_body: "body",
            auto_merge: true,
            target_branch: None,
        },
        &GhBin::new(&s.gh),
        &|_, _| {},
        &|ok| auto_merge.lock().unwrap().push(ok),
    );

    assert_eq!(shipped.map(|r| r.pr_info.number), Ok(12));
    assert_eq!(*auto_merge.lock().unwrap(), [true]);
    assert!(s.calls().contains("pr merge 12 --auto"), "{}", s.calls());
}

#[test]
fn a_numeric_branch_name_does_not_select_another_pull_request() {
    let other = OPEN_PR_12
        .replace("\"number\":12", "\"number\":123")
        .replace("/pull/12", "/pull/123");
    let s = session_on(
        "123",
        &format!(
            "\"pr create\") {} ;;\n\"pr view\") {} ;;\n\"pr merge\") exit 0 ;;",
            prints(PR_URL),
            prints(&other)
        ),
    );
    std::fs::write(s.worktree.join("n.txt"), "n\n").unwrap();
    git(&s.worktree, &["add", "n.txt"]);
    let db = s.gf.env.ctx.db.clone();

    let shipped = git_ship_core(
        &db,
        "S1",
        &ShipArgs {
            message: Some("ship it"),
            pr_title: "title",
            pr_body: "body",
            auto_merge: true,
            target_branch: None,
        },
        &GhBin::new(&s.gh),
        &|_, _| {},
        &|_| {},
    );

    assert_eq!(
        shipped.map(|r| (r.pr_info.number, r.pr_info.url)),
        Ok((12, PR_URL.to_string()))
    );
    let merges: Vec<String> = s
        .calls()
        .lines()
        .filter(|call| call.starts_with("pr merge"))
        .map(str::to_string)
        .collect();
    assert_eq!(merges.len(), 1, "{merges:?}");
    assert!(merges[0].starts_with("pr merge 12 --auto"), "{merges:?}");
}

#[tokio::test]
async fn pr_status_fails_when_gh_fails() {
    let s = session(&format!(
        "\"pr view\") {} ;;",
        fails("HTTP 502: Bad Gateway")
    ));

    let out = s.run("pr.status", json!({})).await;

    assert_failed_with_502(&out);
}

#[tokio::test]
async fn pr_checks_fails_when_gh_fails() {
    let s = session(&format!(
        "\"pr view\") {} ;;",
        fails("HTTP 502: Bad Gateway")
    ));

    let out = s.run("pr.checks", json!({})).await;

    assert_failed_with_502(&out);
}

#[tokio::test]
async fn pr_checks_for_a_pr_number_fails_when_gh_fails() {
    let s = session(&format!(
        "\"pr checks\") {} ;;",
        fails("HTTP 502: Bad Gateway")
    ));

    let out = s
        .run("pr.checks", json!({"workspace_id": "W1", "pr_number": 12}))
        .await;

    assert_failed_with_502(&out);
}

#[tokio::test]
async fn session_checks_name_their_pr() {
    let rows = r#"[{"state":"SUCCESS","bucket":"pass"},{"state":"SUCCESS","bucket":"pass"}]"#;
    let s = session(&format!(
        "\"pr view\") {} ;;\n\"pr checks\") {} ;;",
        prints(OPEN_PR_12),
        checks_case(rows, 0)
    ));

    let out = s.run("pr.checks", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let checks = &out["result"]["checks"];
    assert_eq!(checks["pr_number"], 12, "{out}");
    assert_eq!(checks["passing"], 2, "{out}");
    assert_eq!(checks["total"], 2, "{out}");
}
