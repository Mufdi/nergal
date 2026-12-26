use serde_json::{Value, json};

use super::transcript_support::*;

async fn assert_withheld_only(world: &World, query: &str) {
    let found = world.search(query).await;
    let hits = results(&found);
    assert_eq!(hits.len(), 1, "{query}: {found}");
    assert_eq!(hits[0]["fragment"], Value::Null, "{query}");
    assert_eq!(hits[0]["withheld"], json!(true), "{query}");
}

#[tokio::test]
async fn the_detector_withholds_what_the_mask_missed() {
    let world = World::new();
    world.link("N1", "alpha", "C1");
    world.link("N2", "beta", "C2");
    world.conversation(
        "C1",
        vec![line_assistant(&format!(
            "deploy now: the token is {}",
            k1()
        ))],
    );
    world.conversation("C2", vec![line_assistant(&format!("deploy {} end", k2()))]);

    let found = world.search("deploy").await;

    assert_eq!(found["total"], json!(2), "{found}");
    let mut sessions = Vec::new();
    for hit in results(&found) {
        assert_eq!(hit["fragment"], Value::Null, "{hit}");
        assert_eq!(hit["withheld"], json!(true), "{hit}");
        assert_eq!(hit["role"], json!("assistant"), "{hit}");
        assert!(hit["date"].as_str().is_some_and(|d| !d.is_empty()), "{hit}");
        assert!(
            hit["project"]
                .as_str()
                .is_some_and(|p| !p.is_empty() && !p.contains('/')),
            "{hit}"
        );
        sessions.push(hit["session_id"].as_str().unwrap_or_default().to_string());
    }
    sessions.sort();
    assert_eq!(sessions, ["N1", "N2"]);
}

#[tokio::test]
async fn a_match_that_touches_a_reported_credential_gives_no_result() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![line_assistant(&format!("the token is {}", k1()))],
    );

    assert_withheld_only(&world, "the token").await;
    let part: String = k1().chars().take(8).collect();
    for query in [
        part,
        "token is q".to_string(),
        "token is x".to_string(),
        format!("token is {}", k1()),
    ] {
        world.assert_nothing(&query).await;
    }
}

#[tokio::test]
async fn part_of_a_word_near_a_credential_gives_no_result() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![line_assistant(&format!(
            "pin 4821 and the token is {}",
            k1()
        ))],
    );

    assert_withheld_only(&world, "the token").await;
    world.assert_nothing("pin 4").await;
    world.assert_nothing("pin 5").await;
}

#[tokio::test]
async fn a_later_clean_occurrence_gives_the_fragment() {
    let world = World::new();
    let text = format!(
        "the token is {} {}the mLx9 chip",
        k1(),
        "other ".repeat(100)
    );
    world.conversation("C1", vec![line_assistant(&text)]);

    let found = world.search("mLx9").await;

    assert_eq!(found["total"], json!(1), "{found}");
    let hit = &results(&found)[0];
    assert_eq!(hit["withheld"], json!(false), "{hit}");
    assert!(
        hit["fragment"]
            .as_str()
            .is_some_and(|f| f.contains("the mLx9 chip")),
        "{hit}"
    );
}
