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
    BeginHide {
        overlay: bool,
    },
    Show,
    ChildFocusIn,
    ChildFocusOut,
    HostClick,
    // Tests drive it; the URL bar reaches the machine through `ReleaseFocus` instead.
    #[allow(dead_code)]
    UrlBarFocus,
    ReleaseFocus,
    PageActivated,
    DialogClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEffect {
    None,
    MoveToHost,
    RestoreFocus,
}

/// `HostHoldingPage` remembers that the page had focus before the host took it for an
/// overlay, so closing the overlay can hand it back; every other transition forgets it.
pub fn step(state: Focus, event: FocusEvent) -> (Focus, FocusEffect) {
    use Focus::{Host, HostHoldingPage, Page};
    use FocusEffect::{MoveToHost, RestoreFocus};
    match event {
        FocusEvent::Intercept(ChordKind::Overlay) => match state {
            Page | HostHoldingPage => (HostHoldingPage, MoveToHost),
            Host => (Host, MoveToHost),
        },
        FocusEvent::Intercept(ChordKind::Move) => (Host, MoveToHost),
        FocusEvent::Intercept(ChordKind::Action) => (state, FocusEffect::None),
        FocusEvent::BeginHide { overlay: true } => match state {
            Page => (HostHoldingPage, FocusEffect::None),
            other => (other, FocusEffect::None),
        },
        FocusEvent::BeginHide { overlay: false } => (Host, FocusEffect::None),
        FocusEvent::Show => match state {
            HostHoldingPage => (Page, RestoreFocus),
            other => (other, FocusEffect::None),
        },
        FocusEvent::ChildFocusIn | FocusEvent::PageActivated => (Page, FocusEffect::None),
        FocusEvent::ChildFocusOut => match state {
            HostHoldingPage => (HostHoldingPage, FocusEffect::None),
            _ => (Host, FocusEffect::None),
        },
        FocusEvent::DialogClosed => match state {
            HostHoldingPage => (Page, RestoreFocus),
            other => (other, FocusEffect::None),
        },
        FocusEvent::HostClick | FocusEvent::UrlBarFocus | FocusEvent::ReleaseFocus => {
            (Host, FocusEffect::None)
        }
    }
}
