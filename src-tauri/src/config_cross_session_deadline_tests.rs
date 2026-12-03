use super::Config;
use std::path::Path;

fn write_config(dir: &Path, deadline_secs: u64) -> std::path::PathBuf {
    let path = dir.join("config.json");
    let mut v = serde_json::to_value(Config::default()).unwrap();
    v["cross_session"]["deadline_secs"] = deadline_secs.into();
    v["cross_session"]["msg_budget"] = 30.into();
    std::fs::write(&path, serde_json::to_string(&v).unwrap()).unwrap();
    path
}

#[test]
fn the_default_deadline_is_one_hour() {
    assert_eq!(Config::default().cross_session.deadline_secs, 3600);
}

#[test]
fn a_persisted_legacy_1800_loads_as_3600_and_a_custom_900_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let legacy = write_config(dir.path(), 1800);
    assert_eq!(Config::load_from(&legacy).cross_session.deadline_secs, 3600);
    assert_eq!(
        Config::load_read_only_from(&legacy)
            .cross_session
            .deadline_secs,
        3600
    );

    let custom_dir = tempfile::tempdir().unwrap();
    let custom = write_config(custom_dir.path(), 900);
    assert_eq!(Config::load_from(&custom).cross_session.deadline_secs, 900);
    assert_eq!(
        Config::load_read_only_from(&custom)
            .cross_session
            .deadline_secs,
        900
    );
}

#[test]
fn the_read_only_loader_never_rewrites_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_config(dir.path(), 1800);
    let before = std::fs::read(&path).unwrap();

    let loaded = Config::load_read_only_from(&path);

    assert_eq!(loaded.cross_session.deadline_secs, 3600);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_file_that_still_carries_msg_budget_loads_without_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_config(dir.path(), 900);

    let cfg = Config::load_from(&path);

    assert_eq!(cfg.cross_session.max_hops, 4);
    assert!(!path.with_extension("json.corrupt").exists());
}
