use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::get_pr_description_with;
use crate::db::{Database, SharedDb};
use crate::worktree::GhBin;

const PR: u32 = 12;
const LIMIT: usize = 65_536;

/// A workspace whose `gh` is a shell script that answers from files of a temporary directory.
struct World {
    dir: tempfile::TempDir,
    db: SharedDb,
    repo: PathBuf,
    gh: GhBin,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        let gh = dir.path().join("gh");
        std::fs::write(
            &gh,
            format!(
                r#"#!/bin/sh
d='{}'
echo "$*" >> "$d/calls"
pwd -P > "$d/cwd"
if [ -f "$d/hang" ]; then exec sleep 30; fi
if [ -f "$d/refuse" ]; then cat "$d/view"; cat "$d/refuse" >&2; exit 1; fi
cat "$d/view"
"#,
                dir.path().display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        db.lock()
            .unwrap()
            .create_workspace("W1", "W1", &repo.to_string_lossy())
            .unwrap();
        World {
            gh: GhBin::new(gh),
            dir,
            db,
            repo,
        }
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.dir.path().join(name), text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    fn body(&self, body: Value) {
        let view = json!({"title": "Guide", "body": body, "headRefOid": "aaa111"});
        self.write("view", &view.to_string());
    }

    /// The result and the error as the webview receives them.
    async fn description(&self) -> Result<Value, Value> {
        let run = get_pr_description_with(&self.db, &self.gh, "W1", PR);
        tokio::time::timeout(Duration::from_secs(20), run)
            .await
            .expect("the read never ended")
            .map(|answer| serde_json::to_value(answer).unwrap())
            .map_err(|error| serde_json::to_value(error).unwrap())
    }
}

#[tokio::test]
async fn the_description_is_read_from_the_pull_request_of_the_workspace() {
    let world = World::new();
    let body = "**Why**: faster\n\n- one\r\n- two\n";
    world.body(json!(body));

    let answer = world.description().await.unwrap();

    assert_eq!(answer, json!({"body": body, "cut": false}));
    let calls = world.read("calls");
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].starts_with("pr view 12 "), "{}", calls[0]);
    assert!(calls[0].contains("body"), "{}", calls[0]);
    assert_eq!(
        PathBuf::from(world.read("cwd").trim()),
        world.repo.canonicalize().unwrap()
    );
}

#[tokio::test]
async fn an_empty_or_null_description_is_not_an_error() {
    for body in [json!(""), Value::Null] {
        let world = World::new();
        world.body(body.clone());

        let answer = world.description().await;

        assert_eq!(answer, Ok(json!({"body": "", "cut": false})), "{body}");
    }
}

#[tokio::test]
async fn a_long_description_is_cut_on_a_character_boundary() {
    let a = |n: usize| "a".repeat(n);
    let cases = [
        ("at the limit", a(LIMIT), a(LIMIT), false),
        ("one byte over", a(LIMIT + 1), a(LIMIT), true),
        ("far over", a(200_000), a(LIMIT), true),
        (
            "two bytes that end at the limit",
            a(LIMIT - 2) + "é",
            a(LIMIT - 2) + "é",
            false,
        ),
        (
            "two bytes across the limit",
            a(LIMIT - 1) + "é",
            a(LIMIT - 1),
            true,
        ),
        (
            "four bytes across the limit",
            a(LIMIT - 3) + "🦀tail",
            a(LIMIT - 3),
            true,
        ),
        (
            "bytes count, not characters",
            "é".repeat(LIMIT / 2 + 1),
            "é".repeat(LIMIT / 2),
            true,
        ),
    ];
    for (name, body, kept, cut) in cases {
        let world = World::new();
        world.body(json!(body));

        let answer = world.description().await.unwrap();

        let got = answer["body"].as_str().unwrap();
        assert_eq!(got.len(), kept.len(), "{name}");
        assert!(got == kept, "{name}");
        assert_eq!(answer["cut"], json!(cut), "{name}");
    }
}

#[tokio::test]
async fn a_refusal_of_github_is_reported_as_github() {
    let world = World::new();
    world.body(json!("x"));
    world.write("refuse", "no pull requests found\nmore detail\n");

    let error = world.description().await.unwrap_err();

    assert_eq!(error["code"], "github");
    assert_eq!(error["message"], "no pull requests found");
}

#[tokio::test]
async fn a_description_read_past_its_deadline_is_reported_as_github() {
    let mut world = World::new();
    world.write("hang", "");
    // The command reads with 60 seconds; an earlier deadline of the caller stays.
    world.gh = world
        .gh
        .clone()
        .with_deadline(Instant::now() + Duration::from_secs(1));

    let error = world.description().await.unwrap_err();

    assert_eq!(error["code"], "github");
    assert_eq!(error["message"], "GitHub did not answer in 60 seconds.");
}

const CANARY: &str = "description-log-canary";
const SECRET: &str = "secret_description_name";

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        // The subscriber is global, so it also gets the events of every other test.
        let text = String::from_utf8_lossy(bytes);
        if text.contains(CANARY) || text.contains(SECRET) {
            self.0.lock().unwrap().extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn the_description_never_reaches_the_log() {
    let log = Log::default();
    let writer = log.clone();
    // Global, because the read runs on a blocking thread that a thread-local subscriber misses.
    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .finish(),
    )
    .expect("another test set the global subscriber");
    std::thread::spawn(|| tracing::warn!("{CANARY}"))
        .join()
        .unwrap();
    let world = World::new();

    world.body(json!(format!("{SECRET} {}", "a".repeat(LIMIT))));
    assert!(world.description().await.is_ok());

    world.write("view", &format!(r#"{{"body":"{SECRET}"#));
    assert!(world.description().await.is_err());

    world.write("view", &format!(r#"{{"body":["{SECRET}"#));
    world.write("refuse", SECRET);
    assert!(world.description().await.is_err());

    let logged = String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned();
    assert!(logged.contains(CANARY), "the log is not captured");
    assert!(!logged.contains(SECRET), "{logged}");
}
