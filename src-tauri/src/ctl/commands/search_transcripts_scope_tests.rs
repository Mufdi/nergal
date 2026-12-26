use serde_json::{Value, json};

use super::git_files_support::*;
use super::transcript_support::*;
use crate::ctl::fake_host::{read_config, write_config};

fn in_folder(text: &str, cwd: &str) -> Value {
    let mut line = line_assistant(text);
    line["cwd"] = json!(cwd);
    line
}

fn set_window(world: &World, days: u64) {
    let path = &world.gf.env.config_path;
    let mut config = read_config(path);
    config.summary.history_window_days = days;
    write_config(path, &config);
}

fn sorted(mut fragments: Vec<String>) -> Vec<String> {
    fragments.sort();
    fragments
}

fn four_projects() -> World {
    let world = World::new();
    for (id, text, cwd) in [
        ("C1", "deploy src", "/r/app/src"),
        ("C2", "deploy fix", WORKTREE),
        ("C3", "deploy old", "/r/app-old"),
        ("C4", "deploy other", "/r/other"),
    ] {
        world.conversation(id, vec![in_folder(text, cwd)]);
    }
    world
}

#[tokio::test]
async fn only_the_callers_project_is_searched_by_default() {
    let world = four_projects();

    let own = world.search("deploy").await;
    let all = world
        .search_with("deploy", json!({"all_projects": true}))
        .await;

    assert_eq!(sorted(fragments(&own)), ["deploy fix", "deploy src"]);
    assert_eq!(results(&all).len(), 4, "{all}");
    assert_eq!(world.gf.prompts(), 0, "no dialog opens");
}

#[tokio::test]
async fn a_caller_outside_nergal_must_name_all_projects() {
    let world = four_projects();
    let scopes = json!([{"kind": "sessionTranscripts"}]);

    let unnamed = world
        .run(
            &external_caller(),
            json!({"text": "deploy", "scopes": scopes}),
        )
        .await;
    let named = world
        .run(
            &external_caller(),
            json!({"text": "deploy", "scopes": scopes, "all_projects": true}),
        )
        .await;
    let vault = world
        .run(
            &external_caller(),
            json!({"text": "deploy", "scopes": [{"kind": "vault"}], "all_projects": true}),
        )
        .await;

    assert_eq!(reason(&unnamed), "invalid_args", "{unnamed}");
    assert!(
        unnamed["error"].to_string().contains("all_projects"),
        "{unnamed}"
    );
    assert_eq!(named["ok"], true, "{named}");
    assert_eq!(
        named["result"]["transcripts"]["results"]
            .as_array()
            .map(Vec::len),
        Some(4),
        "{named}"
    );
    assert_eq!(reason(&vault), "invalid_args", "{vault}");
}

#[tokio::test]
async fn days_back_widens_the_transcript_search() {
    let world = World::new();
    let path = world.conversation("C1", vec![line_assistant("deploy")]);
    set_age(&path, 30 * DAY);

    let narrow = world.search("deploy").await;
    let wide = world.search_with("deploy", json!({"days_back": 60})).await;
    set_window(&world, 0);
    let off = world.search_with("deploy", json!({"days_back": 60})).await;
    let vault = world
        .run(
            &caller("caller"),
            json!({"text": "deploy", "scopes": [{"kind": "vault"}], "days_back": 60}),
        )
        .await;

    assert_eq!(results(&narrow), Vec::<Value>::new(), "{narrow}");
    assert_eq!(fragments(&wide), ["deploy"]);
    assert_eq!(wide["window_days"], json!(60));
    assert_eq!(results(&off), Vec::<Value>::new(), "{off}");
    assert!(off["note"].as_str().is_some_and(|n| !n.is_empty()), "{off}");
    assert_eq!(reason(&vault), "invalid_args", "{vault}");
}

#[tokio::test]
async fn a_window_of_0_keeps_the_conversations_of_live_sessions() {
    let world = World::new();
    world.link("N1", "alpha", "C1");
    world.conversation("C1", vec![line_assistant("deploy live")]);
    world.conversation("C2", vec![line_assistant("deploy ended")]);
    world.gf.env.ctx.agents.mark_live("N1", "pty-window-0");
    set_window(&world, 0);

    let found = world.search("deploy").await;

    assert_eq!(fragments(&found), ["deploy live"]);
}

#[tokio::test]
async fn other_protected_folders_stay_closed() {
    let mut world = World::new();
    world.conversation("C0", vec![line_assistant("omega control")]);
    assert_eq!(world.fragments("omega").await, ["omega control"]);
    let home = world.gf.dirs.home.clone();
    let folders = [
        home.join(".claude"),
        home.join(".claude/other"),
        home.join(".codex/sessions"),
    ];
    for folder in &folders {
        world.write_into(&folder.join("proj"), "C1", vec![line_assistant("deploy")]);
    }

    for folder in folders {
        let dir = folder.clone();
        world.gf.runtime(|ctl| ctl.with_transcripts_dir(dir));
        let found = world.search("deploy").await;
        assert_eq!(
            results(&found),
            Vec::<Value>::new(),
            "{}: {found}",
            folder.display()
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_out_of_the_transcripts_folder_is_not_followed() {
    use std::os::unix::fs::symlink;

    let world = World::new();
    world.conversation("C0", vec![line_assistant("omega control")]);
    let outside = world.gf.dirs.home.join(".codex/sessions");
    let folder = outside.join("folder");
    world.write_into(&folder, "C1", vec![line_assistant("deploy")]);
    let file = world.write_into(&outside, "C2", vec![line_assistant("deploy")]);
    symlink(&folder, world.root.join("linked")).unwrap();
    symlink(&file, world.root.join("-r-app/linked.jsonl")).unwrap();

    assert_eq!(world.fragments("omega").await, ["omega control"]);
    world.assert_nothing("deploy").await;
}
