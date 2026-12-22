use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::registry::BrowserWebviewRegistry;
use super::registry_tests::live;

const THREADS: usize = 8;
const ROUNDS: usize = 500;

fn twelve_hidden(registry: &BrowserWebviewRegistry) {
    let base = Instant::now();
    for index in 1..=12u64 {
        let tab = format!("bt-{index}");
        live(registry, &tab, "s1");
        registry.mark_shown(&tab, base + Duration::from_secs(index));
    }
}

fn hammer(registry: &Arc<BrowserWebviewRegistry>, tab: &str, rounds: usize, add: bool) {
    let workers: Vec<_> = (0..THREADS)
        .map(|_| {
            let registry = registry.clone();
            let tab = tab.to_string();
            thread::spawn(move || {
                for _ in 0..rounds {
                    if add {
                        registry.add_lease(&tab);
                    } else {
                        registry.release_lease(&tab);
                    }
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("lease worker panicked");
    }
}

#[test]
fn leases_count_per_tab_and_report_the_new_count() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    live(&registry, "bt-2", "s1");

    assert_eq!(registry.add_lease("bt-1"), 1);
    assert_eq!(registry.add_lease("bt-1"), 2);
    assert_eq!(registry.add_lease("bt-2"), 1);
    assert_eq!(registry.release_lease("bt-1"), 1);

    assert_eq!(registry.agent_leases("bt-1"), 1);
    assert_eq!(registry.agent_leases("bt-2"), 1);
}

#[test]
fn a_release_never_goes_below_zero() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");

    assert_eq!(registry.release_lease("bt-1"), 0);
    assert_eq!(registry.add_lease("bt-1"), 1);
    assert_eq!(registry.release_lease("bt-1"), 0);
    assert_eq!(registry.release_lease("bt-1"), 0);

    assert_eq!(registry.agent_leases("bt-1"), 0);
}

#[test]
fn a_lease_on_an_unknown_tab_changes_nothing() {
    let registry = BrowserWebviewRegistry::new();

    assert_eq!(registry.add_lease("bt-9"), 0);
    assert_eq!(registry.release_lease("bt-9"), 0);

    assert!(!registry.exists("bt-9"));
}

#[test]
fn leases_are_atomic_across_threads_and_never_below_zero() {
    let registry = Arc::new(BrowserWebviewRegistry::new());
    live(&registry, "bt-1", "s1");

    hammer(&registry, "bt-1", ROUNDS, true);
    assert_eq!(registry.agent_leases("bt-1"), (THREADS * ROUNDS) as u32);

    hammer(&registry, "bt-1", ROUNDS + 10, false);
    assert_eq!(registry.agent_leases("bt-1"), 0);
}

#[test]
fn a_leased_tab_is_skipped_by_eviction_until_the_last_release() {
    let registry = BrowserWebviewRegistry::new();
    twelve_hidden(&registry);
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));

    registry.add_lease("bt-1");
    registry.add_lease("bt-1");
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-2"));

    registry.release_lease("bt-1");
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-2"));

    registry.release_lease("bt-1");
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));
}

#[test]
fn eviction_spares_the_agent_s_tabs() {
    let registry = BrowserWebviewRegistry::new();
    twelve_hidden(&registry);
    registry.set_agent_pin("bt-1", true);
    registry.add_lease("bt-2");

    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-3"));
}

#[test]
fn the_agent_pin_toggles_and_protects_the_tab() {
    let registry = BrowserWebviewRegistry::new();
    twelve_hidden(&registry);

    registry.set_agent_pin("bt-1", true);
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-2"));

    registry.set_agent_pin("bt-1", false);
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));
}
