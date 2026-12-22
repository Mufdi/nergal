use serde_json::json;

use super::git_files_support::*;

fn setup() -> Gf {
    let gf = Gf::new(ON);
    gf.workspace("W1");
    gf.session("S1", "W1");
    gf.session("S2", "W1");
    gf
}

async fn add_plan_note(gf: &Gf, who: &str) -> String {
    let out = gf
        .run(
            &caller(who),
            "annotation.add",
            json!({"type": "comment", "target": "[global]", "content": "note"}),
        )
        .await;
    out["result"]["id"].as_str().unwrap_or_default().to_string()
}

#[tokio::test]
async fn a_session_cannot_delete_the_annotation_of_another() {
    let gf = setup();
    let id = add_plan_note(&gf, "S1").await;

    let out = gf
        .run(&caller("S2"), "annotation.delete", json!({"id": id}))
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    let rows = gf.env.ctx.with_db(|db| db.get_annotations("S1")).unwrap();
    assert_eq!(rows.len(), 1);
}

#[tokio::test]
async fn a_delete_names_the_owner_session_and_the_deleted_id() {
    let gf = setup();
    let id = add_plan_note(&gf, "S1").await;

    let out = gf
        .run(
            &external_caller(),
            "annotation.delete",
            json!({"id": id, "session_id": "S1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let events = gf.domain_events();
    let last = events.last().unwrap();
    assert_eq!(last["session_id"], "S1", "{events:?}");
    assert_eq!(last["deleted_id"], json!(id));
}

#[tokio::test]
async fn an_annotation_added_through_ctl_carries_its_origin() {
    let gf = setup();
    add_plan_note(&gf, "S2").await;
    gf.run(
        &external_caller(),
        "spec-annotation.add",
        json!({"spec_key": "c/p.md", "type": "comment", "target": "t", "content": "c"}),
    )
    .await;

    let plan = gf.env.ctx.with_db(|db| db.get_annotations("S2")).unwrap();
    let spec = gf
        .env
        .ctx
        .with_db(|db| db.get_spec_annotations("c/p.md"))
        .unwrap();

    let origin = |meta: &str| {
        serde_json::from_str::<serde_json::Value>(meta).unwrap()["origin"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert!(origin(&plan[0].start_meta).starts_with("agent session"));
    assert!(origin(&spec[0].start_meta).starts_with("external terminal"));
}

#[tokio::test]
async fn spec_events_carry_the_spec_key_and_no_session() {
    let gf = setup();
    let added = gf
        .run(
            &external_caller(),
            "spec-annotation.add",
            json!({"spec_key": "c/p.md", "type": "comment", "target": "t", "content": "c"}),
        )
        .await;
    let id = added["result"]["id"].as_str().unwrap().to_string();

    let deleted = gf
        .run(&caller("S1"), "spec-annotation.delete", json!({"id": id}))
        .await;
    gf.run(
        &caller("S1"),
        "spec-annotation.add",
        json!({"spec_key": "c/p.md", "type": "comment", "target": "t", "content": "d"}),
    )
    .await;
    gf.allow();
    gf.run(
        &caller("S1"),
        "spec-annotation.clear",
        json!({"spec_key": "c/p.md"}),
    )
    .await;

    assert_eq!(deleted["ok"], true, "{deleted}");
    assert_eq!(gf.prompts(), 1, "only the clear asks");
    let events = gf.domain_events();
    assert!(!events.is_empty());
    for event in &events {
        assert_eq!(event["spec_key"], "c/p.md", "{event}");
        assert!(event.get("session_id").is_none(), "{event}");
    }
    assert!(events.iter().any(|e| e["deleted_id"] == json!(id)));
    assert!(events.iter().any(|e| e["cleared"] == true));
    let listed = gf
        .run(
            &caller("S1"),
            "spec-annotation.list",
            json!({"spec_key": "c/p.md"}),
        )
        .await;
    assert_eq!(listed["result"]["annotations"], json!([]));
}

#[tokio::test]
async fn counts_treat_the_prefix_literally() {
    let gf = setup();
    for key in ["a_b/x.md", "axb/y.md", "100%/z.md", "1000/z.md"] {
        gf.run(
            &caller("S1"),
            "spec-annotation.add",
            json!({"spec_key": key, "type": "comment", "target": "t", "content": "c"}),
        )
        .await;
    }

    let underscore = gf
        .run(
            &caller("S1"),
            "spec-annotation.counts",
            json!({"prefix": "a_b/"}),
        )
        .await;
    let percent = gf
        .run(
            &caller("S1"),
            "spec-annotation.counts",
            json!({"prefix": "100%"}),
        )
        .await;

    assert_eq!(underscore["result"]["counts"], json!([["a_b/x.md", 1]]));
    assert_eq!(percent["result"]["counts"], json!([["100%/z.md", 1]]));
}
