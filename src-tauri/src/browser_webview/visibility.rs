use super::focus::FocusEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
    Parked,
}

pub fn effective_visibility(desired_visible: bool, leases: u32) -> Visibility {
    if desired_visible {
        Visibility::Visible
    } else if leases > 0 {
        Visibility::Parked
    } else {
        Visibility::Hidden
    }
}

pub fn focus_event_for_transition(
    from: Visibility,
    to: Visibility,
    overlay: bool,
) -> Option<FocusEvent> {
    match (from, to) {
        (Visibility::Visible, Visibility::Hidden) => Some(FocusEvent::BeginHide { overlay }),
        (Visibility::Hidden, Visibility::Visible) => Some(FocusEvent::Show),
        _ => None,
    }
}
