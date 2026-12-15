use std::time::{Duration, Instant};

use super::registry::{BrowserWebviewRegistry, EntryState, LoadState};
use super::registry_tests::{live, new_entry};

#[test]
fn commit_and_url_sequences_move_independently() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    assert_eq!(registry.bump_commit("bt-1"), 1);
    assert!(registry.set_current_url("bt-1", "https://example.com/"));
    let before = registry.load_state("bt-1").unwrap();
    assert_eq!((before.commit_seq, before.url_seq), (1, 1));

    assert!(registry.set_current_url("bt-1", "https://example.com/settings"));
    let after_push_state = registry.load_state("bt-1").unwrap();
    assert_eq!(
        (after_push_state.commit_seq, after_push_state.url_seq),
        (1, 2)
    );

    assert_eq!(registry.bump_commit("bt-1"), 2);
    assert!(registry.set_current_url("bt-1", "https://example.com/b"));
    let after_navigation = registry.load_state("bt-1").unwrap();
    assert_eq!(
        (after_navigation.commit_seq, after_navigation.url_seq),
        (2, 3)
    );
}

#[test]
fn an_unchanged_url_leaves_the_url_sequence() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    assert!(registry.set_current_url("bt-1", "https://example.com/"));

    assert!(!registry.set_current_url("bt-1", "https://example.com/"));

    assert_eq!(registry.load_state("bt-1").unwrap().url_seq, 1);
}

#[test]
fn a_crash_page_leaves_the_url_sequence_alone() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    for step in 1..=4 {
        assert!(registry.set_current_url("bt-1", &format!("https://example.com/{step}")));
    }
    assert_eq!(registry.load_state("bt-1").unwrap().url_seq, 4);

    assert!(!registry.set_current_url("bt-1", "data:text/html,crashed"));

    assert_eq!(registry.load_state("bt-1").unwrap().url_seq, 4);
    assert_eq!(
        registry.current_url("bt-1").as_deref(),
        Some("https://example.com/4")
    );
}

#[test]
fn load_state_reads_the_four_counters_from_one_lock() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.mark_load("bt-1", true);
    registry.bump_commit("bt-1");
    registry.set_current_url("bt-1", "https://example.com/");
    registry.mark_load("bt-1", false);

    assert_eq!(
        registry.load_state("bt-1"),
        Some(LoadState {
            loading: false,
            load_seq: 1,
            commit_seq: 1,
            url_seq: 1
        })
    );
    assert_eq!(registry.load_state("unknown"), None);
}

#[test]
fn sequences_survive_dormant_recreation() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    for _ in 0..3 {
        registry.bump_commit("bt-1");
    }
    registry.set_current_url("bt-1", "https://example.com/");
    let before = registry.load_state("bt-1").unwrap();
    assert_eq!(before.commit_seq, 3);

    registry.mark_dormant("bt-1");
    registry.apply_state_if_newer("bt-1", 2, Default::default(), true);
    assert!(registry.begin_recreation("bt-1").is_some());

    let after = registry.load_state("bt-1").unwrap();
    assert_eq!(after, before);
    assert_eq!(registry.bump_commit("bt-1"), 4);
}

#[test]
fn a_closed_tab_no_longer_exists() {
    let registry = BrowserWebviewRegistry::new();
    registry.insert_pending(new_entry("bt-p", "s1"));
    live(&registry, "bt-1", "s1");
    live(&registry, "bt-2", "s1");
    live(&registry, "bt-3", "s2");
    live(&registry, "bt-d", "s2");
    registry.mark_dormant("bt-d");
    registry.upsert_desired("bt-placeholder", 1, Default::default(), true);
    for tab in ["bt-p", "bt-1", "bt-d"] {
        assert!(registry.exists(tab), "{tab} is Pending, Live or Dormant");
    }
    assert!(!registry.exists("bt-placeholder"));
    assert!(!registry.exists("bt-unknown"));
    registry.mark_closing("bt-p");
    assert!(!registry.exists("bt-p"), "a Closing entry no longer exists");

    registry.remove("bt-1");
    assert!(!registry.exists("bt-1"));
    registry.remove_session("s2");
    assert!(!registry.exists("bt-3"));
    assert!(!registry.exists("bt-d"));
    let epoch_before = registry.epoch();
    registry.drain_all();

    assert!(!registry.exists("bt-2"));
    assert!(registry.epoch() > epoch_before);
    assert_eq!(registry.state("bt-2"), None::<EntryState>);
}

fn twelve_hidden(registry: &BrowserWebviewRegistry) -> Vec<String> {
    let base = Instant::now();
    (1..=12u64)
        .map(|index| {
            let tab = format!("bt-{index}");
            live(registry, &tab, "s1");
            registry.mark_shown(&tab, base + Duration::from_secs(index));
            tab
        })
        .collect()
}

#[test]
fn a_leased_entry_is_never_evicted() {
    let registry = BrowserWebviewRegistry::new();
    twelve_hidden(&registry);
    registry.set_agent_leases("bt-1", 1);
    registry.set_agent_pin("bt-2", true);

    assert_eq!(registry.agent_leases("bt-1"), 1);
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-3"));
}

#[test]
fn all_entries_protected_lets_the_open_proceed() {
    let registry = BrowserWebviewRegistry::new();
    let tabs = twelve_hidden(&registry);
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));
    for tab in &tabs {
        registry.set_agent_leases(tab, 1);
    }

    assert_eq!(registry.evict_candidate(), None);
    assert_eq!(registry.live_count(), 12);
}
