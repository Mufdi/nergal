use std::sync::{Arc, Mutex};

use super::commands::{BrowserEnv, OpenOutcome, SetStateRequest, set_state};
use super::fake_host::{Rig, SLOT, rig};
use super::hooks::ChildHooks;
use super::host::PageScript;

struct ScriptHooks {
    scripts: Vec<PageScript>,
    asked: Mutex<Vec<(String, String)>>,
}

impl ChildHooks for ScriptHooks {
    fn on_new_window(&self, _tab_id: &str, _url: &str) -> bool {
        false
    }

    fn on_close_all(&self) {}

    fn user_scripts(&self, tab_id: &str, session_id: &str) -> Vec<PageScript> {
        self.asked
            .lock()
            .unwrap()
            .push((tab_id.to_string(), session_id.to_string()));
        self.scripts.clone()
    }
}

fn runtime_script() -> PageScript {
    PageScript {
        source: "runtime".into(),
        world: Some("nergal-agent".into()),
    }
}

fn console_script() -> PageScript {
    PageScript {
        source: "console".into(),
        world: None,
    }
}

fn scripted(rig: &Rig) -> (BrowserEnv, Arc<ScriptHooks>) {
    let hooks = Arc::new(ScriptHooks {
        scripts: vec![runtime_script(), console_script()],
        asked: Mutex::new(Vec::new()),
    });
    let env = BrowserEnv {
        hooks: hooks.clone(),
        ..rig.env.clone()
    };
    (env, hooks)
}

fn open(rig: &Rig, env: &BrowserEnv, tab: &str) -> Result<OpenOutcome, String> {
    super::commands::open_tab(
        env,
        &rig.db,
        rig.platform_data_dir(),
        rig.request("s1", tab, "https://a.test/"),
    )
}

#[test]
fn a_created_child_carries_the_scripts_of_the_hook() {
    let rig = rig();
    let (env, hooks) = scripted(&rig);

    assert_eq!(open(&rig, &env, "bt-1"), Ok(OpenOutcome::Created));

    let creates = rig.host.creates();
    assert_eq!(creates.len(), 1);
    assert_eq!(
        creates[0].user_scripts,
        vec![runtime_script(), console_script()]
    );
    assert_eq!(
        hooks.asked.lock().unwrap().clone(),
        vec![("bt-1".to_string(), "s1".to_string())]
    );
}

#[test]
fn the_default_hook_adds_no_script() {
    let rig = rig();

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    assert!(rig.host.creates()[0].user_scripts.is_empty());
}

#[test]
fn a_recreated_dormant_child_asks_the_hook_again() {
    let rig = rig();
    let (env, hooks) = scripted(&rig);
    assert_eq!(open(&rig, &env, "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(open(&rig, &env, "bt-2"), Ok(OpenOutcome::Created));
    assert!(rig.registry.mark_dormant("bt-2"));

    set_state(
        &env,
        SetStateRequest {
            tab_id: "bt-2".into(),
            rect: SLOT,
            visible: true,
            overlay: false,
            seq: 5,
        },
    )
    .unwrap();

    let creates = rig.host.creates();
    assert_eq!(creates.len(), 3);
    assert_eq!(
        creates[2].user_scripts,
        vec![runtime_script(), console_script()]
    );
    let asked = hooks.asked.lock().unwrap().clone();
    assert_eq!(asked.iter().filter(|(tab, _)| tab == "bt-2").count(), 2);
}

#[test]
fn the_hook_runs_without_the_registry_lock() {
    let rig = rig();
    let hooks = Arc::new(LockProbeHooks {
        registry: rig.registry.clone(),
        locked: Mutex::new(Vec::new()),
    });
    let env = BrowserEnv {
        hooks: hooks.clone(),
        ..rig.env.clone()
    };

    assert_eq!(open(&rig, &env, "bt-1"), Ok(OpenOutcome::Created));

    assert_eq!(hooks.locked.lock().unwrap().clone(), vec![false]);
}

struct LockProbeHooks {
    registry: Arc<super::registry::BrowserWebviewRegistry>,
    locked: Mutex<Vec<bool>>,
}

impl ChildHooks for LockProbeHooks {
    fn on_new_window(&self, _tab_id: &str, _url: &str) -> bool {
        false
    }

    fn on_close_all(&self) {}

    fn user_scripts(&self, _tab_id: &str, _session_id: &str) -> Vec<PageScript> {
        self.locked
            .lock()
            .unwrap()
            .push(!self.registry.lock_is_free());
        Vec::new()
    }
}
