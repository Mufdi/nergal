use std::sync::Arc;

use super::app_host::{LeaseBook, make_live};
use super::hooks::BrowserAgentHooks;
use super::host::HostError;
use super::shared::BrowserAgentShared;
use super::tabs::{Mirror, MirrorTab, Render};
use crate::browser_webview::commands::{BrowserEnv, OpenOutcome, close_all, open_tab};
use crate::browser_webview::fake_host::{Rig, rig};
use crate::browser_webview::hooks::ChildHooks;
use crate::browser_webview::registry::EntryState;
use crate::browser_webview::visibility::Visibility;

const URL: &str = "https://a.test/";

struct Agent {
    rig: Rig,
    env: BrowserEnv,
    shared: Arc<BrowserAgentShared>,
    hooks: Arc<BrowserAgentHooks>,
    leases: LeaseBook,
}

fn agent() -> Agent {
    let rig = rig();
    let shared = Arc::new(BrowserAgentShared::new());
    let hooks = Arc::new(BrowserAgentHooks::new(shared.clone(), rig.emitter.clone()));
    let env = BrowserEnv {
        hooks: hooks.clone(),
        ..rig.env.clone()
    };
    Agent {
        rig,
        env,
        shared,
        hooks,
        leases: LeaseBook::default(),
    }
}

impl Agent {
    fn open_hidden(&self, tab: &str) -> Result<OpenOutcome, String> {
        let mut request = self.rig.request("s1", tab, URL);
        request.visible = false;
        open_tab(
            &self.env,
            &self.rig.db,
            self.rig.platform_data_dir(),
            request,
        )
    }

    fn ensure_live(&self, tab: &str) -> Result<(), HostError> {
        make_live(
            &self.env,
            &self.rig.db,
            &self.leases,
            self.rig.platform_data_dir(),
            "s1",
            tab,
            URL,
        )
    }

    fn twelve_live(&self) {
        for index in 1..=12 {
            assert_eq!(
                self.open_hidden(&format!("bt-{index}")),
                Ok(OpenOutcome::Created)
            );
        }
    }

    fn pin_all_live(&self) {
        for index in 1..=13 {
            self.rig
                .registry
                .set_agent_pin(&format!("bt-{index}"), true);
        }
    }
}

#[test]
fn a_dormant_tab_is_recreated_at_its_current_url_parked() {
    let agent = agent();
    agent.open_hidden("bt-1").expect("the tab opens");
    assert!(agent.rig.registry.mark_dormant("bt-1"));
    let before = agent.rig.host.creates().len();

    agent.ensure_live("bt-1").expect("the tab comes back");

    let creates = agent.rig.host.creates();
    assert_eq!(creates.len(), before + 1);
    assert_eq!(creates[before].url, URL);
    assert_eq!(agent.rig.registry.state("bt-1"), Some(EntryState::Live));
    assert_eq!(agent.rig.registry.agent_leases("bt-1"), 1);
    let label = agent.rig.registry.label_of("bt-1").expect("a label");
    let last = agent
        .rig
        .host
        .applies()
        .into_iter()
        .rfind(|(applied, _, _)| *applied == label)
        .map(|(_, visibility, _)| visibility);
    assert_eq!(last, Some(Visibility::Parked));
    assert_eq!(agent.rig.host.lock_violations(), 0);
}

#[test]
fn ensure_live_of_a_dormant_tab_fails_when_every_live_page_is_protected() {
    let agent = agent();
    agent.twelve_live();
    assert!(agent.rig.registry.mark_dormant("bt-1"));
    agent.open_hidden("bt-13").expect("the 13th tab opens");
    agent.pin_all_live();
    assert_eq!(agent.rig.registry.live_count(), 12);

    let result = agent.ensure_live("bt-1");

    assert!(
        matches!(result, Err(HostError::Unavailable(_))),
        "{result:?}"
    );
    assert_eq!(agent.rig.registry.state("bt-1"), Some(EntryState::Dormant));
    assert_eq!(agent.rig.registry.agent_leases("bt-1"), 0);
    assert_eq!(agent.rig.registry.live_count(), 12);
}

#[test]
fn ensure_live_of_a_never_built_tab_fails_when_every_live_page_is_protected() {
    let agent = agent();
    agent.twelve_live();
    agent.pin_all_live();

    let result = agent.ensure_live("bt-13");

    assert!(
        matches!(result, Err(HostError::Unavailable(_))),
        "{result:?}"
    );
    assert!(!agent.rig.registry.exists("bt-13"));
    assert_eq!(agent.rig.registry.live_count(), 12);
}

#[test]
fn a_user_opens_a_tab_when_every_live_page_is_protected() {
    let agent = agent();
    agent.twelve_live();
    agent.pin_all_live();

    assert_eq!(agent.open_hidden("bt-13"), Ok(OpenOutcome::Created));

    assert_eq!(agent.rig.registry.live_count(), 13);
}

#[test]
fn a_tab_made_live_by_ensure_live_carries_both_scripts_and_a_recorder_name() {
    let agent = agent();

    agent.ensure_live("bt-1").expect("the tab is built");

    let creates = agent.rig.host.creates();
    assert_eq!(creates.len(), 1);
    assert_eq!(creates[0].user_scripts.len(), 2);
    assert!(agent.shared.console_name("bt-1").is_some());
    assert_eq!(agent.rig.registry.agent_leases("bt-1"), 1);
}

#[test]
fn a_recreated_dormant_tab_gets_new_scripts_and_keeps_the_recorder_name() {
    let agent = agent();
    agent.ensure_live("bt-1").expect("the tab is built");
    let first = agent.shared.console_name("bt-1");
    assert!(agent.rig.registry.mark_dormant("bt-1"));

    agent.ensure_live("bt-1").expect("the tab comes back");

    let creates = agent.rig.host.creates();
    assert_eq!(creates.len(), 2);
    assert_eq!(creates[1].user_scripts.len(), 2);
    let second = agent.shared.console_name("bt-1");
    assert!(second.is_some());
    assert_eq!(first, second);
}

#[test]
fn a_reset_during_creation_closes_the_new_child_and_gives_the_lease_back() {
    let agent = agent();
    let registry = agent.rig.registry.clone();
    agent.rig.host.on_create(move |_| {
        registry.drain_all();
    });

    let result = agent.ensure_live("bt-1");

    assert!(
        matches!(result, Err(HostError::Unavailable(_))),
        "{result:?}"
    );
    assert!(!agent.rig.registry.exists("bt-1"));
    assert_eq!(agent.rig.registry.agent_leases("bt-1"), 0);
}

fn tab(id: &str) -> MirrorTab {
    MirrorTab {
        tab_id: id.to_string(),
        url: URL.to_string(),
        title: String::new(),
        render: Render::Webview,
    }
}

#[test]
fn closing_everything_clears_the_agent_state_with_the_epoch_bump() {
    let agent = agent();
    agent.open_hidden("bt-1").expect("the tab opens");
    agent.shared.set_mirror(
        "s1",
        Mirror {
            active_tab_id: Some("bt-1".into()),
            tabs: vec![tab("bt-1")],
        },
    );
    agent.shared.set_target("s1", "bt-1", true);
    agent.hooks.user_scripts("bt-1", "s1");
    assert!(agent.shared.console_name("bt-1").is_some());
    assert_eq!(agent.shared.pinned(), vec!["bt-1".to_string()]);
    let epoch = agent.rig.registry.epoch();

    close_all(&agent.env).expect("close_all runs");

    assert_eq!(agent.rig.registry.epoch(), epoch + 1);
    assert_eq!(agent.shared.mirror("s1"), Mirror::default());
    assert_eq!(agent.shared.agent_tabs("s1").target, None);
    assert!(agent.shared.agent_tabs("s1").opened.is_empty());
    assert!(agent.shared.pinned().is_empty());
    assert_eq!(agent.shared.console_name("bt-1"), None);
}

#[cfg(target_os = "linux")]
#[test]
fn closing_everything_resets_the_crash_counters() {
    let agent = agent();
    agent.shared.record_crash("bt-1");
    assert_eq!(agent.shared.crash_seq("bt-1"), 1);

    close_all(&agent.env).expect("close_all runs");

    assert_eq!(agent.shared.crash_seq("bt-1"), 0);
}
