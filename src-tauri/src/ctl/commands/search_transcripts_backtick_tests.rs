use serde_json::{Value, json};

use super::transcript_support::*;

fn secret() -> String {
    ["hunter", "Zebra9"].concat()
}

async fn assert_never_shows(forms: &[&str]) {
    let world = World::new();
    let messages: Vec<String> = forms.iter().map(|f| f.replace('V', &secret())).collect();
    world.messages(&messages);

    let shown = world.fragments("then deploy").await;

    assert_eq!(shown.len(), forms.len(), "{shown:?}");
    for fragment in &shown {
        assert!(!fragment.contains("hunter"), "{fragment}");
    }
    world.assert_nothing("hunter").await;
}

#[tokio::test]
async fn text_joined_to_a_backtick_is_part_of_the_value() {
    assert_never_shows(&[
        "curl -u `whoami`:V https://h then deploy",
        "curl --user `whoami`:V https://h then deploy",
        "DB_PASS=`hostname`-V then deploy",
        "tool --password `hostname`-V then deploy",
    ])
    .await;
}

#[tokio::test]
async fn a_scheme_in_backticks_does_not_end_the_header() {
    assert_never_shows(&[
        "Authorization: `Bearer` V then deploy",
        "Authorization: `ApiKey` V then deploy",
        "**Authorization:** `Bearer` V then deploy",
        "- `Authorization`: `Basic` `V` then deploy",
        "curl -H \"Authorization: `echo Bearer` V\" h then deploy",
    ])
    .await;
}

#[tokio::test]
async fn a_lost_folder_written_with_two_dots_stays_out() {
    let world = World::new();
    world
        .gf
        .env
        .ctx
        .with_db(|db| {
            db.create_workspace("old", "old", "/r/old")?;
            db.set_workspace_archived("old", true)
        })
        .unwrap();
    let mut line = line_assistant("deploy");
    line["cwd"] = json!("/r/other/../old/gone");
    world.conversation("C1", vec![line]);

    let found = world
        .search_with("deploy", json!({"all_projects": true}))
        .await;

    assert_eq!(results(&found), Vec::<Value>::new(), "{found}");
    assert_eq!(found["total"], json!(0));
}
