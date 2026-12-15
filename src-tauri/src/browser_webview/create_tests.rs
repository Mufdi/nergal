use super::commands::{OpenOutcome, SetStateRequest, set_state};
use super::create::apply_current;
use super::fake_host::{SLOT, rig};
use super::focus::Focus;
use super::focus::FocusEvent;
use super::registry_tests::live;
use super::visibility::Visibility;

#[test]
fn open_and_dormant_recreation_share_one_path() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(rig.open("s1", "bt-2"), Ok(OpenOutcome::Created));
    assert!(rig.registry.mark_dormant("bt-2"));

    set_state(
        &rig.env,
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
    let labels: Vec<_> = creates.iter().map(|spec| spec.label.as_str()).collect();
    assert_eq!(labels, ["browser-bt-1", "browser-bt-2", "browser-bt-2"]);
    assert!(creates.iter().all(|spec| !spec.focused));
}

#[test]
fn all_entries_protected_lets_the_open_proceed() {
    let rig = rig();
    for index in 1..=12 {
        let tab = format!("bt-{index}");
        live(&rig.registry, &tab, "s1");
        rig.registry.set_agent_leases(&tab, 1);
    }
    assert_eq!(rig.registry.evict_candidate(), None);

    assert_eq!(rig.open("s2", "bt-13"), Ok(OpenOutcome::Created));

    assert_eq!(rig.host.creates().len(), 1);
    assert!(rig.host.closes().is_empty());
    assert_eq!(rig.registry.live_count(), 13);
}

#[test]
fn a_parked_child_is_placed_off_screen_and_sends_no_focus_event() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry.apply_focus("bt-1", FocusEvent::ChildFocusIn);
    assert!(rig.registry.apply_state_if_newer("bt-1", 2, SLOT, false));
    rig.registry.set_agent_leases("bt-1", 1);
    let before = rig.registry.focus("bt-1");
    assert_eq!(before, Some(Focus::Page));

    apply_current(&rig.env, "bt-1").unwrap();

    assert_eq!(
        rig.host.applies().last().cloned(),
        Some(("browser-bt-1".to_string(), Visibility::Parked, SLOT))
    );
    assert_eq!(rig.registry.focus("bt-1"), before);
    assert!(rig.host.focus_calls().is_empty());
}

#[test]
fn window_state() {
    let rig = rig();
    assert!(rig.env.window_active());

    rig.host.set_minimized(true);

    assert!(!rig.env.window_active());
    rig.host.set_minimized(false);
    assert!(rig.env.window_active());
}

#[test]
fn the_host_commit_callback_bumps_the_commit_sequence() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    rig.host.fire_commit("bt-1");
    rig.host.fire_commit("bt-1");

    let load = rig.registry.load_state("bt-1").expect("tab has load state");
    assert_eq!(load.commit_seq, 2);
    assert_eq!(load.url_seq, 0);
}
