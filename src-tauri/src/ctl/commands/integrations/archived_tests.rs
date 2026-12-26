use serde_json::{Value, json};

use super::support::Ig;
use crate::ctl::commands::git_files_support::{FREE, caller, reason};
use crate::db::CrossSessionMessage;

fn message(ig: &Ig, id: &str, thread: &str, from: &str, to: &str) {
    ig.gf
        .env
        .ctx
        .with_db(|db| {
            db.insert_cross_session_message(&CrossSessionMessage {
                id: id.into(),
                thread_id: thread.into(),
                from_session: from.into(),
                to_session: to.into(),
                body: format!("body of {id}"),
                depth: 1,
                dedup_key: id.into(),
                agent_consumed_at: None,
                human_seen_at: None,
                created_at: 1,
            })
        })
        .unwrap();
}

/// `old` is in archived `W1`; `A` and `B` are in visible `W2`.
fn world() -> Ig {
    let ig = Ig::new(FREE);
    ig.gf.workspace("W1");
    ig.gf.workspace("W2");
    ig.gf.session("old", "W1");
    ig.gf.session("A", "W2");
    ig.gf.session("B", "W2");
    ig.seed_thread("hidden", "A", "old");
    ig.seed_thread("shown", "A", "B");
    message(&ig, "m1", "hidden", "old", "A");
    message(&ig, "m2", "shown", "B", "A");
    ig.gf
        .env
        .ctx
        .with_db(|db| db.set_workspace_archived("W1", true))
        .unwrap();
    ig
}

async fn run(ig: &Ig, command: &str, args: Value) -> Value {
    ig.run(&caller("B"), command, args).await
}

fn unseen(ig: &Ig) -> Vec<String> {
    let mut threads: Vec<String> = ig
        .gf
        .env
        .ctx
        .with_db(|db| db.cross_session_unseen_messages())
        .unwrap()
        .into_iter()
        .map(|m| m.thread_id)
        .collect();
    threads.sort();
    threads
}

#[tokio::test]
async fn agent_control_hides_the_messages_of_an_archived_session() {
    let ig = world();

    for command in ["crosssession.threads", "crosssession.conversations"] {
        let out = run(&ig, command, json!({})).await;
        let text = out["result"].to_string();
        assert!(text.contains("shown"), "{command}: {out}");
        assert!(
            !text.contains("hidden") && !text.contains("old"),
            "{command}: {out}"
        );
    }
    let messages = run(
        &ig,
        "crosssession.thread-messages",
        json!({"thread_id": "hidden"}),
    )
    .await;
    assert_eq!(reason(&messages), "thread_not_found", "{messages}");
    for participants in [json!(["A", "old"]), json!(["A|old"])] {
        let conversation = run(
            &ig,
            "crosssession.conversation-messages",
            json!({"participants": participants}),
        )
        .await;
        assert_eq!(
            conversation["result"]["threads"],
            json!([]),
            "{conversation}"
        );
    }
    let counts = run(&ig, "crosssession.unread-counts", json!({})).await;
    assert_eq!(counts["result"]["counts"], json!({"A": 1}), "{counts}");
}

#[tokio::test]
async fn agent_control_cannot_change_the_messages_of_an_archived_session() {
    let ig = world();

    for (command, args) in [
        ("crosssession.mark-seen", json!({"thread_id": "hidden"})),
        (
            "crosssession.mark-seen",
            json!({"participants": ["A", "old"]}),
        ),
        (
            "crosssession.clear",
            json!({"conversations": [["A", "old"]]}),
        ),
        ("crosssession.mark-seen", json!({"participants": ["A|old"]})),
        ("crosssession.clear", json!({"conversations": [["A|old"]]})),
    ] {
        let out = run(&ig, command, args).await;
        assert_eq!(out["ok"], true, "{command}: {out}");
    }

    assert_eq!(unseen(&ig), ["hidden", "shown"]);
}

#[tokio::test]
async fn agent_control_gives_no_vault_of_an_archived_workspace() {
    let ig = world();
    ig.seed_vault("W1");

    let out = run(&ig, "obsidian.pre-bootstrap", json!({"workspace_id": "W2"})).await;

    assert_eq!(out["result"]["pre_bootstrap"], Value::Null, "{out}");
}
