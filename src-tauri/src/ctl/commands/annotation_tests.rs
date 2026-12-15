use serde_json::json;

use super::git_files_support::*;

fn setup(control: crate::config::AgentControlConfig) -> Gf {
    let gf = Gf::new(control);
    gf.workspace("W1");
    gf.session("S1", "W1");
    gf
}

fn rows(gf: &Gf) -> Vec<crate::db::AnnotationRow> {
    gf.env.ctx.with_db(|db| db.get_annotations("S1")).unwrap()
}

async fn add(gf: &Gf, content: &str) -> serde_json::Value {
    gf.run(
        &caller("S1"),
        "annotation.add",
        json!({"type": "comment", "target": "step 2", "content": content}),
    )
    .await
}

#[tokio::test]
async fn add_and_list_a_plan_annotation() {
    let gf = setup(ON);

    let added = add(&gf, "split this").await;
    let listed = gf.run(&caller("S1"), "annotation.list", json!({})).await;

    assert_eq!(added["ok"], true, "{added}");
    let stored = rows(&gf);
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].content, "split this");
    assert_eq!(stored[0].ann_type, "comment");
    assert_eq!(
        listed["result"]["annotations"].as_array().map(Vec::len),
        Some(1)
    );
    let events = gf.domain_events();
    assert!(
        events
            .iter()
            .any(|e| e["domain"] == "annotations" && e["session_id"] == "S1"),
        "{events:?}"
    );
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn annotation_ids_are_unique_across_calls() {
    let gf = setup(ON);

    add(&gf, "one").await;
    add(&gf, "two").await;

    let ids: std::collections::HashSet<_> = rows(&gf).into_iter().map(|row| row.id).collect();
    assert_eq!(ids.len(), 2);
}

#[tokio::test]
async fn unknown_annotation_type() {
    let gf = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "annotation.add",
            json!({"type": "shout", "target": "t", "content": "c"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(rows(&gf).is_empty());
}

#[tokio::test]
async fn clear_asks() {
    let gf = setup(ON);
    for content in ["a", "b", "c"] {
        add(&gf, content).await;
    }
    gf.deny();

    let denied = gf.run(&caller("S1"), "annotation.clear", json!({})).await;
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(rows(&gf).len(), 3);

    let gf = setup(ON);
    for content in ["a", "b", "c"] {
        add(&gf, content).await;
    }
    gf.allow();
    let allowed = gf.run(&caller("S1"), "annotation.clear", json!({})).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert!(rows(&gf).is_empty());
    let events = gf.domain_events();
    assert!(events.iter().any(|e| e["cleared"] == true), "{events:?}");
}

#[tokio::test]
async fn delete_one_annotation() {
    let gf = setup(ON);
    add(&gf, "a").await;
    let id = rows(&gf)[0].id.clone();

    let out = gf
        .run(&caller("S1"), "annotation.delete", json!({"id": id}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(rows(&gf).is_empty());
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn spec_annotation_counts_by_prefix() {
    let gf = setup(ON);
    for (key, content) in [
        ("my-change/proposal.md", "a"),
        ("my-change/proposal.md", "b"),
        ("other/design.md", "c"),
    ] {
        let out = gf
            .run(
                &caller("S1"),
                "spec-annotation.add",
                json!({"spec_key": key, "type": "comment", "target": "t", "content": content}),
            )
            .await;
        assert_eq!(out["ok"], true, "{out}");
    }

    let out = gf
        .run(
            &caller("S1"),
            "spec-annotation.counts",
            json!({"prefix": "my-change/"}),
        )
        .await;

    assert_eq!(
        out["result"]["counts"],
        json!([["my-change/proposal.md", 2]]),
        "{out}"
    );
}

#[tokio::test]
async fn a_spec_key_without_a_slash_is_invalid() {
    let gf = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "spec-annotation.add",
            json!({"spec_key": "standalone", "type": "comment", "target": "t", "content": "c"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn spec_annotation_clear_asks() {
    let gf = setup(ON);
    gf.run(
        &caller("S1"),
        "spec-annotation.add",
        json!({"spec_key": "c/p.md", "type": "comment", "target": "t", "content": "c"}),
    )
    .await;
    gf.deny();

    let out = gf
        .run(
            &caller("S1"),
            "spec-annotation.clear",
            json!({"spec_key": "c/p.md"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let kept = gf
        .env
        .ctx
        .with_db(|db| db.get_spec_annotations("c/p.md"))
        .unwrap();
    assert_eq!(kept.len(), 1);
}
