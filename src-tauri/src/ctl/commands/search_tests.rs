use std::path::PathBuf;

use serde_json::json;

use super::git_files_support::*;
use crate::ctl::fake_host::session_row;

struct Setup {
    gf: Gf,
    repo: PathBuf,
    projects: PathBuf,
}

fn setup() -> Setup {
    let mut gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    let projects = gf.root().join("claude-projects");
    let transcripts = gf.root().join("transcripts");
    std::fs::create_dir_all(projects.join("proj")).unwrap();
    std::fs::create_dir_all(&transcripts).unwrap();
    let (p, t) = (projects.clone(), transcripts);
    gf.runtime(|ctl| ctl.with_claude_projects_dir(p).with_transcripts_dir(t));
    Setup { gf, repo, projects }
}

fn session_with_transcript(s: &Setup, id: &str, internal: Option<&str>, agent: &str) {
    let mut row = session_row(id, "W1", id);
    row.agent_internal_session_id = internal.map(str::to_string);
    row.agent_id = agent.to_string();
    s.gf.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
}

fn write_transcript(s: &Setup, internal: &str, entries: usize) {
    let lines: Vec<String> = (0..entries)
        .map(|n| {
            json!({"type": if n % 2 == 0 { "user" } else { "assistant" },
                   "message": {"content": format!("entry {n}")}})
            .to_string()
        })
        .collect();
    std::fs::write(
        s.projects.join("proj").join(format!("{internal}.jsonl")),
        lines.join("\n"),
    )
    .unwrap();
}

#[tokio::test]
async fn search_the_workspace_files() {
    let s = setup();
    std::fs::write(s.repo.join("README.md"), "how to deploy\n").unwrap();

    let out =
        s.gf.run(
            &caller("S1"),
            "search.global",
            json!({"text": "deploy", "scopes": [{"kind": "workspaceFiles", "workspaceId": "W1"}]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"].to_string().contains("README.md"), "{out}");
}

#[tokio::test]
async fn search_is_capped() {
    let s = setup();

    let out =
        s.gf.run(
            &caller("S1"),
            "search.global",
            json!({"text": "a", "max_results": 500}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
}

#[tokio::test]
async fn the_db_lock_is_free_while_the_engine_runs() {
    let s = setup();
    std::fs::write(s.repo.join("README.md"), "deploy\n").unwrap();

    let out =
        s.gf.run(
            &caller("S1"),
            "search.global",
            json!({"text": "deploy", "scopes": [{"kind": "workspaceFiles", "workspaceId": "W1"}]}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let db = std::sync::Arc::downgrade(&s.gf.env.ctx.db);
    let seen: Vec<bool> = super::git_files::DB_FREE_AT_ENGINE_START
        .lock()
        .unwrap()
        .iter()
        .filter(|(of, _)| of.ptr_eq(&db))
        .map(|(_, free)| *free)
        .collect();
    assert_eq!(seen, [true]);
}

#[tokio::test]
async fn vault_subdirectory_outside_the_vault() {
    let s = setup();

    for bad in ["/etc/ssh", "~/x", "../x"] {
        let out =
            s.gf.run(
                &caller("S1"),
                "search.global",
                json!({"text": "a", "vault_subdir": bad, "active_workspace_id": "W1"}),
            )
            .await;
        assert_eq!(reason(&out), "invalid_args", "{bad}: {out}");
    }
}

#[tokio::test]
async fn transcript_by_nergal_id() {
    let s = setup();
    session_with_transcript(&s, "N1", Some("C1"), "claude-code");
    write_transcript(&s, "C1", 4);

    let out =
        s.gf.run(
            &caller("S1"),
            "session.transcript",
            json!({"session_id": "N1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let entries = out["result"]["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(entries.len(), 4, "{out}");
    assert!(entries.iter().any(|e| e["role"] == "user"), "{out}");
}

#[tokio::test]
async fn transcript_tail() {
    let s = setup();
    session_with_transcript(&s, "abc", Some("C2"), "claude-code");
    write_transcript(&s, "C2", 120);

    let out =
        s.gf.run(
            &caller("S1"),
            "session.transcript",
            json!({"session_id": "abc", "tail": 10}),
        )
        .await;

    let entries = out["result"]["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(entries.len(), 10, "{out}");
    assert!(
        entries[0]["content"].to_string().contains("entry 110"),
        "{out}"
    );
    assert!(
        entries[9]["content"].to_string().contains("entry 119"),
        "{out}"
    );
}

#[tokio::test]
async fn transcript_of_a_codex_session() {
    let s = setup();
    session_with_transcript(&s, "N2", Some("C3"), "codex");

    let out =
        s.gf.run(
            &caller("S1"),
            "session.transcript",
            json!({"session_id": "N2"}),
        )
        .await;

    assert_eq!(reason(&out), "not_applicable", "{out}");
}

#[tokio::test]
async fn a_session_without_an_internal_id_has_no_transcript() {
    let s = setup();
    session_with_transcript(&s, "N3", None, "claude-code");

    let out =
        s.gf.run(
            &caller("S1"),
            "session.transcript",
            json!({"session_id": "N3"}),
        )
        .await;

    assert_eq!(reason(&out), "no_transcript", "{out}");
}

#[tokio::test]
async fn transcript_id_with_a_separator() {
    let s = setup();
    session_with_transcript(&s, "N4", Some("../x"), "claude-code");
    std::fs::write(s.projects.join("x.jsonl"), "{}").unwrap();

    let out =
        s.gf.run(
            &caller("S1"),
            "session.transcript",
            json!({"session_id": "N4"}),
        )
        .await;
    let direct =
        s.gf.run(
            &caller("S1"),
            "session.transcript",
            json!({"session_id": "../x"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(reason(&direct), "invalid_args", "{direct}");
}
