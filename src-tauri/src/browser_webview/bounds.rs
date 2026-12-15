use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bounds {
    Show(Rect),
    Hide,
}

pub fn normalize(rect: Rect, _window_w: i32, _window_h: i32) -> Bounds {
    Bounds::Show(rect)
}
