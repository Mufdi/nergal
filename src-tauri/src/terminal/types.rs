use serde::Serialize;

/// Renderable snapshot of a single cell. Text attributes are separate fields
/// rather than packed bitflags so the frontend reads each one directly and the
/// serialized payload omits the ones at their default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CellSnapshot {
    pub ch: String,
    pub fg: Option<[u8; 4]>,
    pub bg: Option<[u8; 4]>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub reverse: bool,
    pub hyperlink: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub dim: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline_style: Option<UnderlineStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline_color: Option<[u8; 4]>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UnderlineStyle {
    Double,
    Curly,
    Dotted,
    Dashed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorStyle {
    Block,
    Underline,
    Bar,
}

impl Default for CellSnapshot {
    fn default() -> Self {
        Self {
            ch: " ".into(),
            fg: None,
            bg: None,
            bold: false,
            italic: false,
            underline: false,
            reverse: false,
            hyperlink: None,
            dim: false,
            strike: false,
            hidden: false,
            underline_style: None,
            underline_color: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CursorSnapshot {
    pub x: usize,
    pub y: usize,
    pub visible: bool,
    pub shape: CursorStyle,
    pub blink: bool,
}

/// Full grid snapshot used by Phase 1 tests and by the `terminal_attach`
/// command introduced in Phase 2. `rows[0]` is the top visible row.
///
/// `scroll_offset` is the number of lines the visible window is scrolled above
/// the live bottom; `0` means pinned to the bottom (live PTY output).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GridSnapshot {
    pub cols: usize,
    pub rows: Vec<Vec<CellSnapshot>>,
    pub cursor: CursorSnapshot,
    pub title: Option<String>,
    pub scroll_offset: usize,
    pub is_alt_screen: bool,
    pub mouse_tracking: bool,
    pub images: Vec<Vec<ImageRun>>,
    pub wrapped: Vec<bool>,
    pub viewport_top: i64,
    pub reflow_epoch: u64,
}

/// Delta-ish payload sent over each terminal's attached grid-update channel.
///
/// Only rows that changed since the last emission are included, each paired
/// with their visible-row index. `cursor` and `title` always reflect the
/// current state (they are cheap to send and the frontend needs them every
/// tick to render the caret and the tab label).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridUpdate {
    pub session_id: String,
    pub cols: usize,
    pub total_rows: usize,
    pub rows: Vec<GridRow>,
    pub cursor: CursorSnapshot,
    pub title: Option<String>,
    pub scroll_offset: usize,
    pub is_alt_screen: bool,
    pub mouse_tracking: bool,
    pub viewport_top: i64,
    pub reflow_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridRow {
    pub index: usize,
    pub cells: Vec<CellSnapshot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageRun>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wrapped: bool,
}

/// `col` is the terminal column (wezterm's `cell_index()`), which is also the
/// index into the row's `cells`: each wide character is followed by an empty
/// continuation cell.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRun {
    pub hash: String,
    pub col: usize,
    pub span: usize,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub pad_left: u16,
    pub pad_top: u16,
    pub pad_right: u16,
    pub pad_bottom: u16,
    pub z: i32,
}

/// A key event as delivered by the frontend. Phase 2 defines the shape so the
/// emitter event contract and the input contract co-evolve; the backend
/// handler lands in Phase 3 (task 3.x).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalKeyEvent {
    pub code: String,
    pub key: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub meta: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSegment {
    pub stable_row: i64,
    pub start_col: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    pub segments: Vec<SearchSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub matches: Vec<SearchMatch>,
    pub truncated: bool,
    pub alt_screen: bool,
    pub epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollOutcome {
    Scrolled,
    Stale,
    Unavailable,
}
