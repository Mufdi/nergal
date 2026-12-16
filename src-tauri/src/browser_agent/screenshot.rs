use super::host::SnapshotRegion;

pub const MAX_SIDE: u32 = 1568;
pub const FULL_PAGE_CUT: u32 = 8000;
pub const FULL_PAGE_LIMIT: u32 = 16000;
pub const PNG_LIMIT: usize = 1536 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CssRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropPlan {
    pub region: SnapshotRegion,
    pub crop: PixelRect,
    pub out_w: u32,
    pub out_h: u32,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

pub fn plan_output(
    _viewport_w: u32,
    _viewport_h: u32,
    _dpr: f64,
    _scroll_height_css: f64,
    _full_page: bool,
    _element: Option<CssRect>,
) -> CropPlan {
    CropPlan {
        region: SnapshotRegion::Visible,
        crop: PixelRect::default(),
        out_w: 0,
        out_h: 0,
        truncated: false,
    }
}

pub fn scale_to(_w: u32, _h: u32, _max_side: u32) -> (u32, u32) {
    (0, 0)
}

pub fn pick_format(_png_len: usize) -> ImageFormat {
    ImageFormat::Png
}

pub fn argb32_to_rgba(_bytes: &[u8]) -> Vec<u8> {
    Vec::new()
}
