use super::bounds::Rect;
use super::commands::{ChordArg, ChordKindArg, OpenOutcome, set_key_intercepts};
use super::fake_host::rig;
use super::key_filter::{Chord, ChordKind, Decision};
use super::registry::EntryState;
use super::registry::{BrowserWebviewRegistry, Desired, NewEntry};

fn chord_arg(code: &str) -> ChordArg {
    ChordArg {
        ctrl: true,
        shift: false,
        alt: false,
        meta: false,
        code: code.into(),
        kind: ChordKindArg::Move,
        key: None,
    }
}

#[test]
fn an_unmappable_chord_is_reported_and_the_rest_still_apply() {
    let rig = rig();

    let outcome = set_key_intercepts(&rig.env, vec![chord_arg("PageUp"), chord_arg("Numpad7")]);

    let err = outcome.unwrap_err();
    assert!(err.contains("Numpad7"), "{err}");
    let page_up = Chord {
        ctrl: true,
        shift: false,
        alt: false,
        meta: false,
        code: "PageUp",
    };
    assert_eq!(
        rig.registry.decide_chord_for_key(&page_up, None),
        Decision::Intercept(ChordKind::Move)
    );
}

#[test]
fn a_chord_without_meta_deserializes() {
    let parsed: ChordArg = serde_json::from_value(serde_json::json!({
        "ctrl": true, "shift": false, "alt": false, "code": "KeyT", "kind": "action"
    }))
    .unwrap();

    assert!(!parsed.meta);
}

#[test]
fn open_reports_its_outcome_as_a_snake_case_word() {
    for (outcome, word) in [
        (OpenOutcome::Created, "created"),
        (OpenOutcome::AlreadyExists, "already_exists"),
        (OpenOutcome::Superseded, "superseded"),
    ] {
        assert_eq!(serde_json::to_value(outcome).unwrap(), word);
    }
}

fn live_hidden(registry: &BrowserWebviewRegistry, index: usize) -> String {
    let tab = format!("bt-{index}");
    registry.insert_pending(NewEntry {
        tab_id: tab.clone(),
        label: format!("browser-{tab}"),
        session_id: "s1".into(),
        workspace_id: "ws".into(),
        url: "https://a.test/".into(),
        seq: 1,
        desired: Desired {
            rect: Rect::default(),
            visible: false,
        },
    });
    assert!(registry.mark_live(&tab));
    tab
}

#[test]
fn claim_eviction_rechecks_the_victim_under_one_lock() {
    let registry = BrowserWebviewRegistry::new();
    let tabs: Vec<_> = (1..=12).map(|i| live_hidden(&registry, i)).collect();
    let victim = registry.evict_candidate().unwrap();

    assert!(registry.apply_state_if_newer(&victim, 5, Rect::default(), true));
    assert_eq!(registry.claim_eviction(&victim), None);
    assert_eq!(registry.state(&victim), Some(EntryState::Live));

    let next = tabs.iter().find(|t| **t != victim).unwrap();
    registry.set_agent_leases(next, 1);
    assert_eq!(registry.claim_eviction(next), None);
    registry.set_agent_leases(next, 0);
    registry.set_agent_pin(next, true);
    assert_eq!(registry.claim_eviction(next), None);
    registry.set_agent_pin(next, false);

    let label = registry.claim_eviction(next).unwrap();
    assert_eq!(label, format!("browser-{next}"));
    assert_eq!(registry.state(next), Some(EntryState::Dormant));
    registry.restore_evicted(next);
    assert_eq!(registry.state(next), Some(EntryState::Live));
}
