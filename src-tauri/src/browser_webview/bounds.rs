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

const MIN_SIDE: i64 = 2;

pub fn normalize(rect: Rect, window_w: i32, window_h: i32) -> Bounds {
    let left = i64::from(rect.x).max(0);
    let top = i64::from(rect.y).max(0);
    let right = (i64::from(rect.x) + i64::from(rect.w)).min(i64::from(window_w));
    let bottom = (i64::from(rect.y) + i64::from(rect.h)).min(i64::from(window_h));
    let (w, h) = (right - left, bottom - top);
    if w < MIN_SIDE || h < MIN_SIDE {
        return Bounds::Hide;
    }
    match (
        i32::try_from(left),
        i32::try_from(top),
        i32::try_from(w),
        i32::try_from(h),
    ) {
        (Ok(x), Ok(y), Ok(w), Ok(h)) => Bounds::Show(Rect { x, y, w, h }),
        _ => Bounds::Hide,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub view_origin: (i32, i32),
    pub container: Option<Rect>,
}

/// GDK 3 hit-tests the subwindows of a view inside a pass-through window at a point shifted by
/// the view's offset in that window, so the page's own dialogs lost every click (design
/// Revision 8). The view sits at the origin of a container that gets the slot rectangle.
pub fn placement(rect: Rect) -> Placement {
    Placement {
        view_origin: (0, 0),
        container: Some(rect),
    }
}
