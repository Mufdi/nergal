use serde_json::json;

use super::emit_domain;
use crate::ctl::commands::git_files_support::*;
use crate::ctl::fake_host::FakeHost;

#[test]
fn emit_domain_sends_the_domain_with_its_scope() {
    let host = FakeHost::new();

    emit_domain(&*host, "git", Some("S1"), None, None);
    emit_domain(&*host, "branches", None, Some("W1"), None);
    emit_domain(
        &*host,
        "annotations",
        Some("S1"),
        None,
        Some(json!({"cleared": true})),
    );

    let events = host.emitted("ctl:domain-changed");
    assert_eq!(events[0], json!({"domain": "git", "session_id": "S1"}));
    assert_eq!(
        events[1],
        json!({"domain": "branches", "workspace_id": "W1"})
    );
    assert_eq!(events[2]["cleared"], true);
    assert_eq!(events.len(), 3);
}

struct Case {
    command: &'static str,
    args: serde_json::Value,
    domain: &'static str,
    succeeds: bool,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            command: "git.stage",
            args: json!({"path": "a.txt"}),
            domain: "git",
            succeeds: true,
        },
        Case {
            command: "git.stage",
            args: json!({"path": "missing.txt"}),
            domain: "git",
            succeeds: false,
        },
        Case {
            command: "git.commit",
            args: json!({"message": "m"}),
            domain: "git",
            succeeds: false,
        },
        Case {
            command: "annotation.add",
            args: json!({"type": "comment", "target": "t", "content": "c"}),
            domain: "annotations",
            succeeds: true,
        },
        Case {
            command: "annotation.add",
            args: json!({"type": "shout", "target": "t", "content": "c"}),
            domain: "annotations",
            succeeds: false,
        },
        Case {
            command: "task.clear-completed",
            args: json!({}),
            domain: "tasks",
            succeeds: true,
        },
    ]
}

#[tokio::test]
async fn every_effect_command_emits_its_domain_once_on_success_and_never_on_failure() {
    for case in cases() {
        let gf = Gf::new(FREE);
        let repo = gf.workspace("W1");
        let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
        std::fs::write(worktree.join("a.txt"), "a\n").unwrap();

        let out = gf.run(&caller("S1"), case.command, case.args.clone()).await;

        let events: Vec<_> = gf
            .domain_events()
            .into_iter()
            .filter(|event| event["domain"] == case.domain)
            .collect();
        assert_eq!(out["ok"], case.succeeds, "{}: {out}", case.command);
        assert_eq!(
            events.len(),
            usize::from(case.succeeds),
            "{} emitted {events:?}",
            case.command
        );
    }
}

#[tokio::test]
async fn git_panel_follows_a_ctl_commit() {
    let gf = Gf::new(FREE);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
    std::fs::write(worktree.join("a.txt"), "a\n").unwrap();
    gf.run(&caller("S1"), "git.stage", json!({"path": "a.txt"}))
        .await;
    gf.host().emitted("ctl:domain-changed");

    gf.run(&caller("S1"), "git.commit", json!({"message": "add a"}))
        .await;

    let events = gf.domain_events();
    assert_eq!(
        events.last().cloned(),
        Some(json!({"domain": "git", "session_id": "S1"})),
        "{events:?}"
    );
}

#[tokio::test]
async fn failed_command_emits_nothing() {
    let gf = Gf::new(FREE);
    let repo = gf.workspace("W1");
    gf.worktree_session("S1", "W1", &repo, "nergal/x");

    let out = gf
        .run(
            &caller("S1"),
            "git.commit",
            json!({"message": "nothing staged"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert!(gf.domain_events().is_empty());
}
