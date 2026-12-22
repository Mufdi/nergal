use super::commands::{focus_tab, hold_page_focus};
use super::fake_host::{HostCall, rig};
use super::focus::{Focus, FocusEvent};

fn host_calls(rig: &super::fake_host::Rig) -> usize {
    rig.host
        .focus_calls()
        .iter()
        .filter(|call| matches!(call, HostCall::FocusHost))
        .count()
}

#[test]
fn a_confirmation_dialog_takes_the_keyboard_from_the_page_and_gives_it_back() {
    let rig = rig();
    rig.open("s1", "bt-1").unwrap();
    rig.registry.apply_focus("bt-1", FocusEvent::ChildFocusIn);
    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Page));

    assert_eq!(hold_page_focus(&rig.env, "bt-1"), Ok(true));

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::HostHoldingPage));
    assert_eq!(host_calls(&rig), 1);

    focus_tab(&rig.env, "bt-1").unwrap();

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Page));
    assert!(
        rig.host
            .focus_calls()
            .iter()
            .any(|call| matches!(call, HostCall::Focus(label) if label == "browser-bt-1"))
    );
}

#[test]
fn a_dialog_opened_from_the_url_bar_leaves_the_page_unfocused() {
    let rig = rig();
    rig.open("s1", "bt-1").unwrap();
    rig.registry.apply_focus("bt-1", FocusEvent::ChildFocusIn);
    rig.registry.apply_focus("bt-1", FocusEvent::ReleaseFocus);
    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Host));

    assert_eq!(hold_page_focus(&rig.env, "bt-1"), Ok(false));

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Host));
    assert_eq!(host_calls(&rig), 0);
}

#[test]
fn holding_an_unknown_tab_reports_false_without_touching_the_host() {
    let rig = rig();

    assert_eq!(hold_page_focus(&rig.env, "missing"), Ok(false));

    assert_eq!(host_calls(&rig), 0);
}
