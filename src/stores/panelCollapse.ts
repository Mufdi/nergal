import { sessionScopedMapAtom } from "./sessionScope";

/// Missing entry means "no user gesture yet, defer to layout preset" —
/// the layout effect needs this third state to avoid clobbering the
/// preset on first encounter while still respecting a saved gesture.
export const rightPanelCollapsedMapAtom = sessionScopedMapAtom<boolean>();

/// Sentinel map key for panel state when no session is active. Session-less
/// views (ClickUp reads a global mirror) must still open — without this the
/// facade write no-ops and the user gets an expanded-but-empty right panel.
export const NO_SESSION_PANEL_KEY = "__no-session__";

/// Shared collapse slot while 2 or more panes are open, so a pane focus never
/// swaps the physical panel state of the right panel.
export const PANES_PANEL_KEY = "__panes__";
