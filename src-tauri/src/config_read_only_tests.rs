use super::*;

#[test]
fn read_only_load_of_corrupt_file_defaults_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let corrupt = r#"{"default_agent":"codex",,,"#;
    std::fs::write(&path, corrupt).unwrap();

    let cfg = Config::load_read_only_from(&path);

    assert!(cfg.default_agent.is_none());
    assert!(!path.with_extension("json.corrupt").exists());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), corrupt);
}

#[test]
fn read_only_load_matches_load_for_valid_and_missing_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    assert!(Config::load_read_only_from(&path).default_agent.is_none());

    let base = Config {
        default_agent: Some("codex".to_string()),
        claude_keep_sessions_in_terminal: false,
        ..Config::default()
    };
    std::fs::write(&path, serde_json::to_string(&base).unwrap()).unwrap();
    let cfg = Config::load_read_only_from(&path);
    assert_eq!(cfg.default_agent.as_deref(), Some("codex"));
    assert!(!cfg.claude_keep_sessions_in_terminal);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
