use serde_json::{Value, json};

use super::Config;

fn load(change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Config {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut raw = serde_json::to_value(Config::default()).unwrap();
    raw["default_agent"] = json!("codex");
    change(raw.as_object_mut().unwrap());
    std::fs::write(&path, raw.to_string()).unwrap();
    Config::load_from(&path)
}

#[test]
fn the_guide_writes_itself_on_a_new_config() {
    assert!(Config::default().pr_guide_auto);
}

#[test]
fn an_old_config_file_without_the_field_reads_as_on() {
    let cfg = load(|raw| {
        raw.remove("pr_guide_auto");
    });

    assert!(cfg.pr_guide_auto);
    assert_eq!(cfg.default_agent.as_deref(), Some("codex"));
}

#[test]
fn a_config_file_with_the_setting_off_stays_off() {
    let cfg = load(|raw| {
        raw.insert("pr_guide_auto".into(), json!(false));
    });

    assert!(!cfg.pr_guide_auto);
}
