use super::commands::{ChordArg, ChordKindArg, set_key_intercepts};
use super::fake_host::rig;
use super::key_filter::{Chord, ChordKind, Decision};

fn backslash(ctrl: bool, alt: bool) -> Chord {
    Chord {
        ctrl,
        shift: false,
        alt,
        meta: false,
        code: "Backslash",
    }
}

fn keyed_arg(key: Option<&str>) -> ChordArg {
    ChordArg {
        ctrl: true,
        shift: false,
        alt: false,
        meta: false,
        code: "Backslash".into(),
        kind: ChordKindArg::Move,
        key: key.map(str::to_string),
    }
}

#[test]
fn a_keyed_alias_intercepts_only_when_the_layout_types_its_glyph() {
    let rig = rig();
    set_key_intercepts(&rig.env, vec![keyed_arg(Some("}"))]).unwrap();

    assert_eq!(
        rig.registry
            .decide_chord_for_key(&backslash(true, false), Some('}')),
        Decision::Intercept(ChordKind::Move)
    );
    assert_eq!(
        rig.registry
            .decide_chord_for_key(&backslash(true, false), Some('\\')),
        Decision::Pass
    );
    assert_eq!(
        rig.registry
            .decide_chord_for_key(&backslash(true, false), None),
        Decision::Pass
    );
}

#[test]
fn a_keyed_alias_does_not_leak_to_other_modifiers() {
    let rig = rig();
    set_key_intercepts(&rig.env, vec![keyed_arg(Some("}"))]).unwrap();

    assert_eq!(
        rig.registry
            .decide_chord_for_key(&backslash(false, true), Some('}')),
        Decision::Pass
    );
}

#[test]
fn a_chord_without_a_key_matches_whatever_the_layout_types() {
    let rig = rig();
    set_key_intercepts(&rig.env, vec![keyed_arg(None)]).unwrap();

    assert_eq!(
        rig.registry
            .decide_chord_for_key(&backslash(true, false), Some('\\')),
        Decision::Intercept(ChordKind::Move)
    );
}

#[test]
fn a_new_push_replaces_the_keyed_chords() {
    let rig = rig();
    set_key_intercepts(&rig.env, vec![keyed_arg(Some("}"))]).unwrap();
    set_key_intercepts(&rig.env, vec![]).unwrap();

    assert_eq!(
        rig.registry
            .decide_chord_for_key(&backslash(true, false), Some('}')),
        Decision::Pass
    );
}

#[test]
fn a_chord_arg_without_key_deserializes() {
    let parsed: ChordArg = serde_json::from_value(serde_json::json!({
        "ctrl": true, "shift": false, "alt": false, "code": "Backslash", "kind": "move"
    }))
    .unwrap();

    assert_eq!(parsed.key, None);
}

#[test]
fn a_chord_arg_with_key_keeps_the_glyph() {
    let parsed: ChordArg = serde_json::from_value(serde_json::json!({
        "ctrl": true, "shift": false, "alt": false, "code": "Backslash", "kind": "move",
        "key": "}"
    }))
    .unwrap();

    assert_eq!(parsed.key.as_deref(), Some("}"));
}
