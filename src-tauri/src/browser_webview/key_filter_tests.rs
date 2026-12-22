use super::key_filter::{
    BrowserAction, Chord, ChordKind, ChordSet, Decision, browser_chord_action, code_from_evdev,
    decide,
};

fn chord(code: &'static str, ctrl: bool, shift: bool, alt: bool) -> Chord {
    Chord {
        ctrl,
        shift,
        alt,
        meta: false,
        code,
    }
}

fn pushed_set() -> ChordSet {
    ChordSet {
        chords: vec![
            (chord("KeyK", true, false, false), ChordKind::Overlay),
            (chord("KeyG", true, true, false), ChordKind::Overlay),
            (chord("KeyL", true, false, false), ChordKind::Move),
            (chord("ArrowLeft", false, false, true), ChordKind::Move),
            (chord("ArrowRight", false, false, true), ChordKind::Move),
            (chord("Tab", true, false, false), ChordKind::Action),
            (chord("Digit1", true, false, false), ChordKind::Action),
        ],
    }
}

#[test]
fn code_table_maps_the_keys_nergal_intercepts() {
    let cases = [
        (65, "Space"),
        (45, "KeyK"),
        (46, "KeyL"),
        (47, "Semicolon"),
        (48, "Quote"),
        (113, "ArrowLeft"),
        (114, "ArrowRight"),
        (35, "BracketRight"),
    ];

    for (hardware_keycode, code) in cases {
        assert_eq!(
            code_from_evdev(hardware_keycode),
            Some(code),
            "{hardware_keycode}"
        );
    }
    assert_eq!(code_from_evdev(0), None);
    assert_eq!(code_from_evdev(9999), None);
}

#[test]
fn palette_shortcut_from_inside_the_page() {
    let set = pushed_set();

    assert_eq!(
        decide(&set, &chord("KeyK", true, false, false)),
        Decision::Intercept(ChordKind::Overlay)
    );
    assert_eq!(
        decide(&set, &chord("KeyG", true, true, false)),
        Decision::Intercept(ChordKind::Overlay)
    );
}

#[test]
fn alt_arrow_moves_zone_focus_and_never_reaches_the_page() {
    let set = pushed_set();

    assert_eq!(
        decide(&set, &chord("ArrowLeft", false, false, true)),
        Decision::Intercept(ChordKind::Move)
    );
    assert_eq!(
        decide(&set, &chord("ArrowRight", false, false, true)),
        Decision::Intercept(ChordKind::Move)
    );
    assert_eq!(
        decide(&set, &chord("KeyL", true, false, false)),
        Decision::Intercept(ChordKind::Move)
    );
    assert_eq!(
        decide(&set, &chord("Tab", true, false, false)),
        Decision::Intercept(ChordKind::Action)
    );
    assert_eq!(
        decide(&set, &chord("Digit1", true, false, false)),
        Decision::Intercept(ChordKind::Action)
    );
}

#[test]
fn page_editing_and_rich_text_chords_reach_the_page() {
    let set = pushed_set();

    for passed in [
        chord("KeyC", true, false, false),
        chord("KeyB", true, false, false),
        chord("KeyS", true, false, false),
        chord("Enter", true, false, false),
    ] {
        assert_eq!(decide(&set, &passed), Decision::Pass, "{passed:?}");
    }
    assert_eq!(
        decide(&set, &chord("KeyK", true, false, false)),
        Decision::Intercept(ChordKind::Overlay)
    );
}

#[test]
fn keys_outside_the_set_reach_the_page() {
    let set = pushed_set();

    assert_eq!(
        decide(&set, &chord("KeyA", false, false, false)),
        Decision::Pass
    );
    assert_eq!(
        decide(&set, &chord("F13", false, false, false)),
        Decision::Pass
    );
    assert_eq!(
        decide(&set, &chord("KeyK", true, false, false)),
        Decision::Intercept(ChordKind::Overlay)
    );
    assert_eq!(code_from_evdev(9999), None);
}

#[test]
fn browser_chords_map_to_browser_actions() {
    let cases = [
        (
            chord("KeyW", true, false, false),
            Some(BrowserAction::CloseTab),
        ),
        (
            chord("KeyT", true, false, false),
            Some(BrowserAction::NewTab),
        ),
        (
            chord("F5", false, false, false),
            Some(BrowserAction::Reload),
        ),
        (
            chord("KeyR", true, false, false),
            Some(BrowserAction::Reload),
        ),
        (
            chord("Tab", true, false, false),
            Some(BrowserAction::NextTab),
        ),
        (
            chord("Tab", true, true, false),
            Some(BrowserAction::PrevTab),
        ),
        (
            chord("KeyR", true, true, false),
            Some(BrowserAction::HardReload),
        ),
        (
            chord("Digit0", true, true, false),
            Some(BrowserAction::ToggleMode),
        ),
        (chord("KeyK", true, false, false), None),
        (chord("KeyA", false, false, false), None),
    ];

    for (pressed, action) in cases {
        assert_eq!(browser_chord_action(&pressed), action, "{pressed:?}");
    }
}
