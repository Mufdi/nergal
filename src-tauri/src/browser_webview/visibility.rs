use super::focus::FocusEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
    Parked,
}

pub fn effective_visibility(_desired_visible: bool, _leases: u32) -> Visibility {
    Visibility::Hidden
}

pub fn focus_event_for_transition(
    _from: Visibility,
    _to: Visibility,
    _overlay: bool,
) -> Option<FocusEvent> {
    Some(FocusEvent::Show)
}
