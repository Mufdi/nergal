use serde_json::json;

use super::support::Ig;
use crate::ctl::commands::git_files_support::{ON, caller, reason};

fn read(ig: &Ig) -> Option<String> {
    std::fs::read_to_string(&ig.fake.paths.claude).ok()
}

#[tokio::test]
async fn setup_asks_and_leaves_the_settings_file_unchanged_until_allow() {
    let ig = Ig::new(ON);
    std::fs::create_dir_all(ig.fake.paths.claude.parent().unwrap()).unwrap();
    std::fs::write(&ig.fake.paths.claude, "{}\n").unwrap();
    ig.gf.deny();

    let denied = ig.run(&caller("S1"), "hooks.setup", json!({})).await;

    assert_eq!(ig.gf.prompts(), 1, "{denied}");
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(read(&ig).as_deref(), Some("{}\n"));

    ig.gf.allow();
    let allowed = ig.run(&caller("S1"), "hooks.setup", json!({})).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    let written = read(&ig).unwrap();
    assert!(written.contains("hooks"), "{written}");
}

#[tokio::test]
async fn status_does_not_ask_and_holds_both_agents() {
    let ig = Ig::new(ON);

    let out = ig.run(&caller("S1"), "hooks.status", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert!(out["result"].get("claude").is_some(), "{out}");
    assert!(out["result"].get("codex").is_some(), "{out}");
}

#[tokio::test]
async fn status_reads_the_injected_settings_path_not_the_real_one() {
    let ig = Ig::new(ON);

    let out = ig.run(&caller("S1"), "hooks.status", json!({})).await;

    let shown = out["result"]["claude"].to_string();
    assert!(
        shown.contains(&ig.fake.paths.claude.to_string_lossy().into_owned()),
        "{shown}"
    );
}

#[tokio::test]
async fn codex_setup_asks_and_writes_only_the_injected_path_after_allow() {
    let ig = Ig::new(ON);
    ig.gf.deny();

    let denied = ig.run(&caller("S1"), "hooks.setup-codex", json!({})).await;

    assert_eq!(ig.gf.prompts(), 1, "{denied}");
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert!(!ig.fake.paths.codex.exists());

    ig.gf.allow();
    let allowed = ig.run(&caller("S1"), "hooks.setup-codex", json!({})).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert!(ig.fake.paths.codex.exists());
}
