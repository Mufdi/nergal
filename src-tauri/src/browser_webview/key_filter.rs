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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Intercept(ChordKind),
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserAction {
    NewTab,
    CloseTab,
    NextTab,
    PrevTab,
    Reload,
    HardReload,
    ToggleMode,
}

/// `hardware_keycode` is the GDK value, the evdev code plus 8.
pub fn code_from_evdev(_hardware_keycode: u16) -> Option<&'static str> {
    None
}

pub fn decide(_set: &ChordSet, _chord: &Chord) -> Decision {
    Decision::Pass
}

pub fn browser_chord_action(_chord: &Chord) -> Option<BrowserAction> {
    None
}
