#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub code: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordKind {
    Overlay,
    Move,
    Action,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChordSet {
    pub chords: Vec<(Chord, ChordKind)>,
}

/// A chord that only applies when the layout types `key` for the physical code, so an alias
/// meant for one layout does not take the same physical key from pages on another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyedChord {
    pub chord: Chord,
    pub key: char,
    pub kind: ChordKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Intercept(ChordKind),
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// The frontend maps the eight browser chords to atom actions; only tests call the mapping.
#[allow(dead_code)]
pub enum BrowserAction {
    NewTab,
    CloseTab,
    NextTab,
    PrevTab,
    Reload,
    HardReload,
    ToggleMode,
}

/// Pairs of (evdev code, `KeyboardEvent.code`); GDK reports the evdev code plus 8.
const KEY_TABLE: &[(u16, &str)] = &[
    (1, "Escape"),
    (2, "Digit1"),
    (3, "Digit2"),
    (4, "Digit3"),
    (5, "Digit4"),
    (6, "Digit5"),
    (7, "Digit6"),
    (8, "Digit7"),
    (9, "Digit8"),
    (10, "Digit9"),
    (11, "Digit0"),
    (12, "Minus"),
    (13, "Equal"),
    (14, "Backspace"),
    (15, "Tab"),
    (16, "KeyQ"),
    (17, "KeyW"),
    (18, "KeyE"),
    (19, "KeyR"),
    (20, "KeyT"),
    (21, "KeyY"),
    (22, "KeyU"),
    (23, "KeyI"),
    (24, "KeyO"),
    (25, "KeyP"),
    (26, "BracketLeft"),
    (27, "BracketRight"),
    (28, "Enter"),
    (30, "KeyA"),
    (31, "KeyS"),
    (32, "KeyD"),
    (33, "KeyF"),
    (34, "KeyG"),
    (35, "KeyH"),
    (36, "KeyJ"),
    (37, "KeyK"),
    (38, "KeyL"),
    (39, "Semicolon"),
    (40, "Quote"),
    (41, "Backquote"),
    (43, "Backslash"),
    (44, "KeyZ"),
    (45, "KeyX"),
    (46, "KeyC"),
    (47, "KeyV"),
    (48, "KeyB"),
    (49, "KeyN"),
    (50, "KeyM"),
    (51, "Comma"),
    (52, "Period"),
    (53, "Slash"),
    (57, "Space"),
    (59, "F1"),
    (60, "F2"),
    (61, "F3"),
    (62, "F4"),
    (63, "F5"),
    (64, "F6"),
    (65, "F7"),
    (66, "F8"),
    (67, "F9"),
    (68, "F10"),
    (87, "F11"),
    (88, "F12"),
    (102, "Home"),
    (103, "ArrowUp"),
    (104, "PageUp"),
    (105, "ArrowLeft"),
    (106, "ArrowRight"),
    (107, "End"),
    (108, "ArrowDown"),
    (109, "PageDown"),
];

const GDK_KEYCODE_OFFSET: u16 = 8;

/// `hardware_keycode` is the GDK value, the evdev code plus 8.
pub fn code_from_evdev(hardware_keycode: u16) -> Option<&'static str> {
    let evdev = hardware_keycode.checked_sub(GDK_KEYCODE_OFFSET)?;
    KEY_TABLE
        .iter()
        .find(|(known, _)| *known == evdev)
        .map(|(_, code)| *code)
}

/// Interns a `KeyboardEvent.code` sent by the frontend; only codes the key table can
/// produce are accepted, because a chord on any other code could never match.
pub fn static_code(code: &str) -> Option<&'static str> {
    KEY_TABLE
        .iter()
        .find(|(_, known)| *known == code)
        .map(|(_, known)| *known)
}

pub fn decide(set: &ChordSet, chord: &Chord) -> Decision {
    set.chords
        .iter()
        .find(|(candidate, _)| candidate == chord)
        .map_or(Decision::Pass, |(_, kind)| Decision::Intercept(*kind))
}

pub fn decide_keyed(keyed: &[KeyedChord], chord: &Chord, key: Option<char>) -> Decision {
    let Some(key) = key else {
        return Decision::Pass;
    };
    keyed
        .iter()
        .find(|candidate| candidate.chord == *chord && candidate.key == key)
        .map_or(Decision::Pass, |candidate| {
            Decision::Intercept(candidate.kind)
        })
}

// The frontend maps the eight browser chords to atom actions; only tests call the mapping.
#[allow(dead_code)]
pub fn browser_chord_action(chord: &Chord) -> Option<BrowserAction> {
    if chord.meta || chord.alt {
        return None;
    }
    match (chord.ctrl, chord.shift, chord.code) {
        (true, false, "KeyT") => Some(BrowserAction::NewTab),
        (true, false, "KeyW") => Some(BrowserAction::CloseTab),
        (true, false, "Tab") => Some(BrowserAction::NextTab),
        (true, true, "Tab") => Some(BrowserAction::PrevTab),
        (false, false, "F5") | (true, false, "KeyR") => Some(BrowserAction::Reload),
        (true, true, "KeyR") => Some(BrowserAction::HardReload),
        (true, true, "Digit0") => Some(BrowserAction::ToggleMode),
        _ => None,
    }
}
