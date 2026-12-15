use super::key_filter::ChordKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Page,
    Host,
    HostHoldingPage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEvent {
    Intercept(ChordKind),
    BeginHide { overlay: bool },
    Show,
    ChildFocusIn,
    ChildFocusOut,
    HostClick,
    UrlBarFocus,
    ReleaseFocus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEffect {
    None,
    MoveToHost,
    RestoreFocus,
}

pub fn step(_state: Focus, _event: FocusEvent) -> (Focus, FocusEffect) {
    (Focus::Host, FocusEffect::MoveToHost)
}
