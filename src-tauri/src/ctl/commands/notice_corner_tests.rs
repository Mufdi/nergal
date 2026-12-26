use serde_json::{Value, json};

use super::git_files_support::{Gf, ON, caller, reason};
use crate::ctl::fake_host::read_config;

async fn set(gf: &Gf, key: &str, value: &str) -> Value {
    gf.run(
        &caller("S1"),
        "settings.set",
        json!({"key": key, "value": value}),
    )
    .await
}

fn stored(gf: &Gf, key: &str) -> Value {
    serde_json::to_value(read_config(&gf.env.config_path)).unwrap()[key].clone()
}

#[tokio::test]
async fn an_agent_sets_a_corner() {
    for key in ["notice_corner", "notice_corner_browser"] {
        let gf = Gf::new(ON);

        let valid = set(&gf, key, "top-right").await;
        let invalid = set(&gf, key, "middle").await;

        assert_eq!(valid["ok"], true, "{key}: {valid}");
        assert_eq!(reason(&invalid), "invalid_args", "{key}: {invalid}");
        assert_eq!(stored(&gf, key), json!("top-right"), "{key}");
        assert!(gf.host().confirm_prompts().is_empty(), "{key} asked");
    }
}

#[tokio::test]
async fn every_corner_value_is_accepted() {
    let gf = Gf::new(ON);

    for corner in ["top-left", "top-right", "bottom-left", "bottom-right"] {
        let out = set(&gf, "notice_corner", corner).await;

        assert_eq!(out["ok"], true, "{corner}: {out}");
        assert_eq!(stored(&gf, "notice_corner"), json!(corner));
    }
}

#[test]
fn a_fresh_config_holds_the_default_corners() {
    let config = serde_json::to_value(crate::config::Config::default()).unwrap();

    assert_eq!(config["notice_corner"], json!("bottom-right"));
    assert_eq!(config["notice_corner_browser"], json!("bottom-left"));
}
