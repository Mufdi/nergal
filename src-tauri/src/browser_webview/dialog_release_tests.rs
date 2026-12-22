use super::commands::{hold_page_focus, release_page_focus};
use super::fake_host::{HostCall, Rig, rig};
use super::focus::{Focus, FocusEvent};

fn page_focus_calls(rig: &Rig) -> usize {
    rig.host
        .focus_calls()
        .iter()
        .filter(|call| matches!(call, HostCall::Focus(label) if label == "browser-bt-1"))
        .count()
}

fn focused_page() -> Rig {
    let rig = rig();
    rig.open("s1", "bt-1").unwrap();
    rig.registry.apply_focus("bt-1", FocusEvent::ChildFocusIn);
    rig
}

#[test]
fn a_click_in_nergal_during_the_dialog_keeps_focus_there() {
    let rig = focused_page();
    assert_eq!(hold_page_focus(&rig.env, "bt-1"), Ok(true));

    rig.registry.apply_focus("bt-1", FocusEvent::HostClick);
    release_page_focus(&rig.env, "bt-1").unwrap();

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Host));
    assert_eq!(page_focus_calls(&rig), 0);
}

#[test]
fn closing_the_dialog_gives_the_held_page_its_focus_back() {
    let rig = focused_page();
    assert_eq!(hold_page_focus(&rig.env, "bt-1"), Ok(true));

    release_page_focus(&rig.env, "bt-1").unwrap();

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Page));
    assert_eq!(page_focus_calls(&rig), 1);
}

#[test]
fn closing_the_dialog_in_an_inactive_window_moves_no_focus() {
    let rig = focused_page();
    assert_eq!(hold_page_focus(&rig.env, "bt-1"), Ok(true));
    rig.host.set_minimized(true);

    release_page_focus(&rig.env, "bt-1").unwrap();

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Page));
    assert_eq!(page_focus_calls(&rig), 0);
}

#[test]
fn a_dialog_never_takes_a_page_focus_an_overlay_already_holds() {
    let rig = focused_page();
    rig.registry.apply_focus(
        "bt-1",
        FocusEvent::Intercept(super::key_filter::ChordKind::Overlay),
    );
    let before = rig.host.focus_calls().len();

    assert_eq!(hold_page_focus(&rig.env, "bt-1"), Ok(false));

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::HostHoldingPage));
    assert_eq!(rig.host.focus_calls().len(), before);
}
