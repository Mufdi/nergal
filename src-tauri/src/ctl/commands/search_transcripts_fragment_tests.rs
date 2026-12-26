use serde_json::json;

use super::git_files_support::*;
use super::transcript_support::*;

#[tokio::test]
async fn a_transcript_match_is_a_short_fragment() {
    let world = World::new();
    world.link("N1", "alpha", "C1");
    let text = format!("{}deploy{}", "word ".repeat(100), " other".repeat(82));
    world.conversation("C1", vec![line_assistant(&text)]);

    let found = world.search("deploy").await;
    let unscoped = world
        .run(&caller("caller"), json!({"text": "deploy"}))
        .await;

    let hits = results(&found);
    assert_eq!(hits.len(), 1, "{found}");
    assert_eq!(hits[0]["session_id"], json!("N1"));
    assert_eq!(hits[0]["name"], json!("alpha"));
    assert_eq!(hits[0]["transcript_id"], json!("C1"));
    assert_eq!(hits[0]["role"], json!("assistant"));
    assert_eq!(hits[0]["withheld"], json!(false));
    let fragment = hits[0]["fragment"].as_str().unwrap();
    assert!(fragment.chars().count() <= 240, "{fragment}");
    assert!(fragment.contains("deploy"), "{fragment}");
    for word in fragment.split(' ') {
        assert!(["word", "deploy", "other"].contains(&word), "{word:?}");
    }
    assert_eq!(unscoped["ok"], true, "{unscoped}");
    assert!(
        unscoped["result"].get("transcripts").is_none(),
        "{unscoped}"
    );
}

#[tokio::test]
async fn fragments_come_newest_first_and_capped() {
    let world = World::new();
    let dated = |text: &str, at: u32| {
        let mut line = line_assistant(text);
        line["timestamp"] = json!(timestamp(at));
        line
    };
    world.conversation(
        "C1",
        (1..=5)
            .map(|n| dated(&format!("deploy one-{n}"), n))
            .collect(),
    );
    world.conversation("C2", vec![dated("deploy two", 100)]);

    let all = world.search("deploy").await;
    let capped = world.search_with("deploy", json!({"max_results": 2})).await;

    assert_eq!(
        fragments(&all),
        ["deploy two", "deploy one-5", "deploy one-4", "deploy one-3"]
    );
    assert_eq!(all["total"], json!(6));
    assert_eq!(fragments(&capped), ["deploy two", "deploy one-5"]);
    assert_eq!(capped["total"], json!(6));
}

#[tokio::test]
async fn a_message_counts_once() {
    let world = World::new();
    let text = format!("deploy first {}deploy second", "other ".repeat(100));
    world.conversation("C1", vec![line_assistant(&text)]);

    let found = world.search("deploy").await;

    assert_eq!(found["total"], json!(1), "{found}");
    let only = fragments(&found);
    assert_eq!(only.len(), 1);
    assert!(only[0].contains("deploy first"), "{}", only[0]);
    assert!(!only[0].contains("second"), "{}", only[0]);
}

#[tokio::test]
async fn a_match_in_a_very_long_word_gives_no_result() {
    let world = World::new();
    let text = format!("deploy now zeta{}", "-long".repeat(60));
    world.conversation("C1", vec![line_assistant(&text)]);

    let long = world.search("zeta").await;
    let short = world.search("deploy").await;

    assert_eq!(results(&long), Vec::<serde_json::Value>::new());
    assert_eq!(long["total"], json!(0));
    assert_eq!(fragments(&short), ["deploy now"]);
    assert_eq!(results(&short)[0]["withheld"], json!(false));
    let command = crate::ctl::registry::find("search.global").unwrap().summary;
    assert!(
        command.contains("A match inside a word longer than 240 characters gives no result."),
        "{command}"
    );
}

#[test]
fn the_command_text_states_the_limit_of_the_credential_filters() {
    let command = crate::ctl::registry::find("search.global").unwrap().summary;

    assert!(
        command.contains(
            "A credential in a form that neither filter knows can still appear in a fragment."
        ),
        "{command}"
    );
}

#[tokio::test]
async fn the_limits_of_the_arguments() {
    let world = World::new();
    for n in 0..60 {
        world.conversation(&format!("c{n}"), vec![line_assistant("deploy")]);
    }

    let many = world
        .search_with("deploy", json!({"max_results": 200}))
        .await;
    let titles = world
        .search_with("deploy", json!({"titles_only": true}))
        .await;

    assert_eq!(results(&many).len(), 50);
    assert_eq!(many["total"], json!(60));
    assert_eq!(results(&titles), Vec::<serde_json::Value>::new());
    assert_eq!(titles["total"], json!(0));
    assert_eq!(titles["searched"], json!(0));
}

#[tokio::test]
async fn a_copied_message_counts_once() {
    let world = World::new();
    let mut line = line_assistant("deploy");
    line["uuid"] = json!("u-1");
    world.conversation("C1", vec![line.clone()]);
    world.conversation("C2", vec![line]);

    let found = world.search("deploy").await;

    assert_eq!(found["total"], json!(1), "{found}");
}

#[tokio::test]
async fn the_callers_own_conversation_is_searched() {
    let world = World::new();
    world
        .gf
        .env
        .ctx
        .with_db(|db| {
            db.conn().execute(
                "UPDATE sessions SET agent_internal_session_id = 'C1' WHERE id = 'caller'",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    world.conversation("C1", vec![line_user("deploy")]);

    let found = world.search("deploy").await;

    assert_eq!(fragments(&found), ["deploy"]);
    assert_eq!(results(&found)[0]["transcript_id"], json!("C1"));
}

#[tokio::test]
async fn typed_user_text_and_assistant_text_are_searched() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![
            json!({"type": "user", "origin": {"kind": "human"}, "promptSource": "typed",
                   "message": {"role": "user", "content": "ship zeta-user today"}}),
            json!({"type": "assistant", "message": {"role": "assistant",
                   "content": [{"type": "text", "text": "ran zeta-reply"}]}}),
        ],
    );

    for (query, role) in [("zeta-user", "user"), ("zeta-reply", "assistant")] {
        let found = world.search(query).await;
        assert_eq!(results(&found).len(), 1, "{query}: {found}");
        assert_eq!(results(&found)[0]["role"], json!(role), "{query}");
    }
}

#[tokio::test]
async fn a_marker_set_to_false_excludes_nothing() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![
            json!({"type": "user", "isSidechain": false, "isMeta": false,
                   "message": {"content": "zeta-user"}}),
            json!({"type": "assistant", "isSidechain": false, "isApiErrorMessage": false,
                   "message": {"content": [{"type": "text", "text": "zeta-reply"}]}}),
        ],
    );

    let found = world.search("zeta").await;

    assert_eq!(found["total"], json!(2), "{found}");
    let mut roles: Vec<_> = results(&found)
        .iter()
        .map(|r| r["role"].as_str().unwrap().to_string())
        .collect();
    roles.sort();
    assert_eq!(roles, ["assistant", "user"]);
}

#[tokio::test]
async fn a_command_that_the_agent_ran_is_found() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![
            json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "t1", "name": "Bash",
             "input": {"command": "ufw allow 22", "description": "zeta-desc"}}]}}),
        ],
    );

    let found = world.search("ufw allow").await;

    assert_eq!(fragments(&found), ["ufw allow 22"]);
    assert_eq!(results(&found)[0]["role"], json!("command"));
    world.assert_nothing("zeta-desc").await;
}

#[tokio::test]
async fn a_search_does_not_find_its_own_command() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![
            line_bash("nergal ctl search.global text=zeta-own"),
            line_bash("echo omega-control"),
        ],
    );

    assert_eq!(
        world.fragments("omega-control").await,
        ["echo omega-control"]
    );
    world.assert_nothing("zeta-own").await;
}
