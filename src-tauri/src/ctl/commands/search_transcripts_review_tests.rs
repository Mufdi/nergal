use serde_json::{Value, json};

use super::transcript_support::*;

/// Lower case and digits only, so that no rule for mixed runs can stand in for a prefix rule.
const BODY: &str = "abc123def456ghi789jkl012mno345pqr678";

fn secret() -> String {
    ["hunter", "Zebra9"].concat()
}

async fn everything(world: &World, query: &str) -> Value {
    world.search_with(query, json!({"max_results": 50})).await
}

fn in_folder(text: &str, cwd: &str) -> Value {
    let mut line = line_assistant(text);
    line["cwd"] = json!(cwd);
    line
}

fn add_workspace(world: &World, id: &str, repo: &str, archived: bool) {
    world
        .gf
        .env
        .ctx
        .with_db(|db| {
            db.create_workspace(id, id, repo)?;
            db.set_workspace_archived(id, archived)
        })
        .unwrap();
}

fn sorted(mut fragments: Vec<String>) -> Vec<String> {
    fragments.sort();
    fragments
}

#[tokio::test]
async fn markdown_and_code_forms_of_a_named_value_are_masked() {
    let forms = [
        "**Password:** V then deploy",
        "- **Password:** `V` then deploy",
        "**Password**: V then deploy",
        "`DB_PASSWORD`: `V` then deploy",
        "`API_TOKEN`=V then deploy",
        r#"os.environ["DB_PASSWORD"] = "V" then deploy"#,
        "config['password'] = 'V' then deploy",
        "__Password:__ V then deploy",
        "`password:` `V` then deploy",
        "**Authorization:** Bearer V then deploy",
    ];
    let world = World::new();
    let messages: Vec<String> = forms
        .iter()
        .map(|form| form.replace('V', &secret()))
        .collect();
    world.messages(&messages);

    let shown = fragments(&everything(&world, "then deploy").await);

    assert_eq!(shown.len(), forms.len(), "{shown:?}");
    for fragment in &shown {
        assert!(!fragment.contains("hunter"), "{fragment}");
    }
    world.assert_nothing(&secret()).await;
    world.assert_nothing("hunter").await;
}

#[tokio::test]
async fn a_markdown_label_in_prose_loses_one_word() {
    let world = World::new();
    world.messages(&["**Key:** the main idea".to_string()]);

    let found = world.fragments("main idea").await;

    assert_eq!(found.len(), 1);
    assert!(found[0].contains("main idea"), "{}", found[0]);
    world.assert_nothing("the").await;
}

#[tokio::test]
async fn three_asterisks_already_in_a_text_cause_no_error() {
    let world = World::new();
    world.messages(&["*** token: *** end of note".to_string()]);

    assert_eq!(world.fragments("of note").await.len(), 1);
}

#[tokio::test]
async fn keys_of_more_providers_are_masked() {
    let prefixes = [
        "dop_v1_",
        "doo_v1_",
        "dor_v1_",
        "shpat_",
        "shpca_",
        "shppa_",
        "shpss_",
        "hvs.",
        "SG.",
        "rk_live_",
        "rk_test_",
        "sk_live_",
        "AGE-SECRET-KEY-",
        "pk_1234_",
        "hf_",
        "pypi-",
    ];
    let mut messages: Vec<String> = prefixes
        .iter()
        .map(|prefix| format!("deploy {prefix}{BODY} end"))
        .collect();
    let mut expected = vec!["deploy *** end".to_string(); prefixes.len()];
    messages.push("deploy https://hooks.slack.com/services/T0/B0/abcdefgh end".into());
    expected.push("deploy https://hooks.slack.com/services/*** end".into());
    messages.push("call hf_hub_download then deploy".into());
    expected.push("call hf_hub_download then deploy".into());
    let world = World::new();
    world.messages(&messages);

    let found = everything(&world, "deploy").await;

    assert_eq!(fragments(&found), expected);
}

#[tokio::test]
async fn a_flag_that_ends_in_u_after_a_digit_is_masked() {
    let world = World::new();
    world.messages(&[format!("curl -4u bob:{} then deploy", secret())]);

    assert_eq!(
        world.fragments("deploy").await,
        ["curl -4u *** then deploy"]
    );
}

#[tokio::test]
async fn invisible_characters_do_not_split_a_name_from_its_value() {
    let world = World::new();
    world.messages(&[format!("password\u{200B}={} then de\u{202E}ploy", secret())]);

    assert_eq!(
        world.fragments("dep\u{200B}loy").await,
        ["password=*** then deploy"]
    );
}

#[tokio::test]
async fn white_space_in_the_query_is_collapsed() {
    let world = World::new();
    world.messages(&["git commit now".to_string()]);

    assert_eq!(world.fragments("git  commit").await, ["git commit now"]);
    assert_eq!(world.fragments("commit\nnow").await, ["git commit now"]);
}

#[tokio::test]
async fn a_folder_inside_an_archived_workspace_stays_out() {
    let world = World::new();
    add_workspace(&world, "old", "/r/old", true);
    world.conversation("C1", vec![in_folder("deploy web", "/r/old/packages/web")]);
    world.conversation(
        "C2",
        vec![in_folder("deploy gone", "/r/old/.worktrees/gone")],
    );

    let found = world
        .search_with("deploy", json!({"all_projects": true}))
        .await;

    assert_eq!(results(&found), Vec::<Value>::new(), "{found}");
    assert_eq!(found["total"], json!(0));
}

#[tokio::test]
async fn a_visible_workspace_inside_an_archived_one_is_searched() {
    let world = World::new();
    add_workspace(&world, "old", "/r/old", true);
    add_workspace(&world, "live", "/r/old/apps/live", false);
    world.conversation("C1", vec![in_folder("deploy live", "/r/old/apps/live/src")]);
    world.conversation("C2", vec![in_folder("deploy apps", "/r/old/apps")]);

    let found = world
        .search_with("deploy", json!({"all_projects": true}))
        .await;

    assert_eq!(fragments(&found), ["deploy live"]);
}

#[tokio::test]
async fn an_archived_workspace_below_the_project_stays_out() {
    let world = World::new();
    add_workspace(&world, "legacy", "/r/app/legacy", true);
    world.conversation("C1", vec![in_folder("deploy src", "/r/app/src")]);
    world.conversation("C2", vec![in_folder("deploy legacy", "/r/app/legacy/src")]);

    assert_eq!(sorted(world.fragments("deploy").await), ["deploy src"]);
}
