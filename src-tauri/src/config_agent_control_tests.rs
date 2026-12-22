use super::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn temp_config() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    (dir, path)
}

fn seed(path: &Path, cfg: &Config) {
    std::fs::write(path, serde_json::to_string(cfg).unwrap()).unwrap();
}

fn on_disk(path: &Path) -> Config {
    Config::load_read_only_from(path)
}

type Seen = Arc<Mutex<Vec<u64>>>;

fn recorder() -> (Seen, impl Fn(&Config, u64) + Send + Sync) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    (seen, move |_: &Config, rev| sink.lock().unwrap().push(rev))
}

#[test]
fn a_config_without_agent_control_loads_with_both_switches_off() {
    let (_dir, path) = temp_config();
    std::fs::write(&path, r#"{"panel_glow":true}"#).unwrap();

    for cfg in [Config::load_from(&path), Config::load_read_only_from(&path)] {
        assert!(cfg.panel_glow);
        assert_eq!(cfg.agent_control, AgentControlConfig::default());
        assert!(!cfg.agent_control.enabled);
        assert!(!cfg.agent_control.free_mode);
    }
}

#[test]
fn a_successful_update_saves_and_notifies_once_with_a_newer_rev() {
    let (_dir, path) = temp_config();
    seed(&path, &Config::default());
    let (seen, notify) = recorder();
    let (rev_before, _) = Config::snapshot_at(&path);

    let result = Config::update_at(&path, &notify, |cfg| {
        cfg.panel_glow = true;
        Ok("done")
    });

    assert_eq!(result, Ok("done"));
    assert!(on_disk(&path).panel_glow);
    let revs = seen.lock().unwrap().clone();
    assert_eq!(revs.len(), 1, "one notification per successful write");
    assert!(revs[0] > rev_before);
}

#[test]
fn a_failing_closure_writes_nothing_and_emits_nothing() {
    let (_dir, path) = temp_config();
    seed(&path, &Config::default());
    let (seen, notify) = recorder();

    let result: Result<(), String> = Config::update_at(&path, &notify, |cfg| {
        cfg.panel_glow = true;
        Err("refused".to_string())
    });

    assert_eq!(result, Err("refused".to_string()));
    assert!(!on_disk(&path).panel_glow);
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_failed_write_emits_nothing() {
    let (dir, _) = temp_config();
    let blocker = dir.path().join("not-a-directory");
    std::fs::write(&blocker, "x").unwrap();
    let path = blocker.join("config.json");
    let (seen, notify) = recorder();

    let result = Config::update_at(&path, &notify, |cfg| {
        cfg.panel_glow = true;
        Ok(())
    });

    assert!(result.is_err());
    assert!(
        seen.lock().unwrap().is_empty(),
        "the local notifier recorded zero calls"
    );
}

#[test]
fn two_updates_give_strictly_increasing_revs() {
    let (_dir, path) = temp_config();
    seed(&path, &Config::default());
    let (seen, notify) = recorder();

    Config::update_at(&path, &notify, |cfg| {
        cfg.panel_glow = true;
        Ok(())
    })
    .unwrap();
    Config::update_at(&path, &notify, |cfg| {
        cfg.panel_glow = false;
        Ok(())
    })
    .unwrap();

    let revs = seen.lock().unwrap().clone();
    assert_eq!(revs.len(), 2);
    assert!(revs[1] > revs[0]);
}

#[test]
fn a_snapshot_after_an_update_carries_a_newer_rev() {
    let (_dir, path) = temp_config();
    seed(&path, &Config::default());
    let (_, notify) = recorder();
    let (before, _) = Config::snapshot_at(&path);

    Config::update_at(&path, &notify, |cfg| {
        cfg.panel_glow = true;
        Ok(())
    })
    .unwrap();
    let (after, cfg) = Config::snapshot_at(&path);

    assert!(after > before);
    assert!(cfg.panel_glow);
}

#[test]
fn a_concurrent_writer_does_not_revert_the_kill_switch() {
    let (_dir, path) = temp_config();
    seed(
        &path,
        &Config {
            agent_control: AgentControlConfig {
                enabled: true,
                free_mode: false,
            },
            ..Config::default()
        },
    );

    std::thread::scope(|scope| {
        let toggler = scope.spawn(|| {
            let (_, notify) = recorder();
            for _ in 0..200 {
                Config::update_at(&path, &notify, |cfg| {
                    cfg.panel_glow = !cfg.panel_glow;
                    Ok(())
                })
                .unwrap();
            }
        });
        let switch_off = scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(2));
            let (_, notify) = recorder();
            Config::update_at(&path, &notify, |cfg| {
                cfg.agent_control.enabled = false;
                Ok(())
            })
            .unwrap();
        });
        toggler.join().unwrap();
        switch_off.join().unwrap();
    });

    assert!(
        !on_disk(&path).agent_control.enabled,
        "the later off is not overwritten"
    );
}

#[test]
fn a_raw_patch_notifies_and_shares_the_update_lock() {
    let (_dir, path) = temp_config();
    seed(&path, &Config::default());
    let order: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let (seen, notify) = recorder();

    std::thread::scope(|scope| {
        let patch_order = order.clone();
        let (patch_path, patch_notify) = (&path, &notify);
        let patcher = scope.spawn(move || {
            Config::patch_raw_at(patch_path, patch_notify, |raw| {
                patch_order.lock().unwrap().push("patch-start");
                std::thread::sleep(Duration::from_millis(150));
                let mut value: Value = serde_json::from_str(raw.unwrap_or("{}")).unwrap();
                value["panel_glow"] = Value::Bool(true);
                patch_order.lock().unwrap().push("patch-end");
                Ok(value.to_string())
            })
            .unwrap();
        });
        let update_order = order.clone();
        let wait_order = order.clone();
        let (path_ref, notify_ref) = (&path, &notify);
        let updater = scope.spawn(move || {
            let _ = notify_ref;
            for _ in 0..2000 {
                if !wait_order.lock().unwrap().is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let (_, notify) = recorder();
            Config::update_at(path_ref, &notify, |_| {
                update_order.lock().unwrap().push("update");
                Ok(())
            })
            .unwrap();
        });
        patcher.join().unwrap();
        updater.join().unwrap();
    });

    assert_eq!(
        *order.lock().unwrap(),
        vec!["patch-start", "patch-end", "update"]
    );
    assert!(on_disk(&path).panel_glow);
    assert_eq!(seen.lock().unwrap().len(), 1, "the raw patch notifies once");
}
