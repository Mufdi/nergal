use std::sync::Arc;
use termwiz::color::ColorAttribute;
use termwiz::image::ImageData;

const PLACEHOLDER: char = '\u{10EEEE}';
const MAX_DIACRITICS: usize = 3;

/// kitty's rowcolumn-diacritics table (index = value), sorted for binary search.
#[cfg_attr(not(test), allow(dead_code))]
pub const ROW_COLUMN_DIACRITICS: [char; 297] = [
    '\u{0305}',
    '\u{030D}',
    '\u{030E}',
    '\u{0310}',
    '\u{0312}',
    '\u{033D}',
    '\u{033E}',
    '\u{033F}',
    '\u{0346}',
    '\u{034A}',
    '\u{034B}',
    '\u{034C}',
    '\u{0350}',
    '\u{0351}',
    '\u{0352}',
    '\u{0357}',
    '\u{035B}',
    '\u{0363}',
    '\u{0364}',
    '\u{0365}',
    '\u{0366}',
    '\u{0367}',
    '\u{0368}',
    '\u{0369}',
    '\u{036A}',
    '\u{036B}',
    '\u{036C}',
    '\u{036D}',
    '\u{036E}',
    '\u{036F}',
    '\u{0483}',
    '\u{0484}',
    '\u{0485}',
    '\u{0486}',
    '\u{0487}',
    '\u{0592}',
    '\u{0593}',
    '\u{0594}',
    '\u{0595}',
    '\u{0597}',
    '\u{0598}',
    '\u{0599}',
    '\u{059C}',
    '\u{059D}',
    '\u{059E}',
    '\u{059F}',
    '\u{05A0}',
    '\u{05A1}',
    '\u{05A8}',
    '\u{05A9}',
    '\u{05AB}',
    '\u{05AC}',
    '\u{05AF}',
    '\u{05C4}',
    '\u{0610}',
    '\u{0611}',
    '\u{0612}',
    '\u{0613}',
    '\u{0614}',
    '\u{0615}',
    '\u{0616}',
    '\u{0617}',
    '\u{0657}',
    '\u{0658}',
    '\u{0659}',
    '\u{065A}',
    '\u{065B}',
    '\u{065D}',
    '\u{065E}',
    '\u{06D6}',
    '\u{06D7}',
    '\u{06D8}',
    '\u{06D9}',
    '\u{06DA}',
    '\u{06DB}',
    '\u{06DC}',
    '\u{06DF}',
    '\u{06E0}',
    '\u{06E1}',
    '\u{06E2}',
    '\u{06E4}',
    '\u{06E7}',
    '\u{06E8}',
    '\u{06EB}',
    '\u{06EC}',
    '\u{0730}',
    '\u{0732}',
    '\u{0733}',
    '\u{0735}',
    '\u{0736}',
    '\u{073A}',
    '\u{073D}',
    '\u{073F}',
    '\u{0740}',
    '\u{0741}',
    '\u{0743}',
    '\u{0745}',
    '\u{0747}',
    '\u{0749}',
    '\u{074A}',
    '\u{07EB}',
    '\u{07EC}',
    '\u{07ED}',
    '\u{07EE}',
    '\u{07EF}',
    '\u{07F0}',
    '\u{07F1}',
    '\u{07F3}',
    '\u{0816}',
    '\u{0817}',
    '\u{0818}',
    '\u{0819}',
    '\u{081B}',
    '\u{081C}',
    '\u{081D}',
    '\u{081E}',
    '\u{081F}',
    '\u{0820}',
    '\u{0821}',
    '\u{0822}',
    '\u{0823}',
    '\u{0825}',
    '\u{0826}',
    '\u{0827}',
    '\u{0829}',
    '\u{082A}',
    '\u{082B}',
    '\u{082C}',
    '\u{082D}',
    '\u{0951}',
    '\u{0953}',
    '\u{0954}',
    '\u{0F82}',
    '\u{0F83}',
    '\u{0F86}',
    '\u{0F87}',
    '\u{135D}',
    '\u{135E}',
    '\u{135F}',
    '\u{17DD}',
    '\u{193A}',
    '\u{1A17}',
    '\u{1A75}',
    '\u{1A76}',
    '\u{1A77}',
    '\u{1A78}',
    '\u{1A79}',
    '\u{1A7A}',
    '\u{1A7B}',
    '\u{1A7C}',
    '\u{1B6B}',
    '\u{1B6D}',
    '\u{1B6E}',
    '\u{1B6F}',
    '\u{1B70}',
    '\u{1B71}',
    '\u{1B72}',
    '\u{1B73}',
    '\u{1CD0}',
    '\u{1CD1}',
    '\u{1CD2}',
    '\u{1CDA}',
    '\u{1CDB}',
    '\u{1CE0}',
    '\u{1DC0}',
    '\u{1DC1}',
    '\u{1DC3}',
    '\u{1DC4}',
    '\u{1DC5}',
    '\u{1DC6}',
    '\u{1DC7}',
    '\u{1DC8}',
    '\u{1DC9}',
    '\u{1DCB}',
    '\u{1DCC}',
    '\u{1DD1}',
    '\u{1DD2}',
    '\u{1DD3}',
    '\u{1DD4}',
    '\u{1DD5}',
    '\u{1DD6}',
    '\u{1DD7}',
    '\u{1DD8}',
    '\u{1DD9}',
    '\u{1DDA}',
    '\u{1DDB}',
    '\u{1DDC}',
    '\u{1DDD}',
    '\u{1DDE}',
    '\u{1DDF}',
    '\u{1DE0}',
    '\u{1DE1}',
    '\u{1DE2}',
    '\u{1DE3}',
    '\u{1DE4}',
    '\u{1DE5}',
    '\u{1DE6}',
    '\u{1DFE}',
    '\u{20D0}',
    '\u{20D1}',
    '\u{20D4}',
    '\u{20D5}',
    '\u{20D6}',
    '\u{20D7}',
    '\u{20DB}',
    '\u{20DC}',
    '\u{20E1}',
    '\u{20E7}',
    '\u{20E9}',
    '\u{20F0}',
    '\u{2CEF}',
    '\u{2CF0}',
    '\u{2CF1}',
    '\u{2DE0}',
    '\u{2DE1}',
    '\u{2DE2}',
    '\u{2DE3}',
    '\u{2DE4}',
    '\u{2DE5}',
    '\u{2DE6}',
    '\u{2DE7}',
    '\u{2DE8}',
    '\u{2DE9}',
    '\u{2DEA}',
    '\u{2DEB}',
    '\u{2DEC}',
    '\u{2DED}',
    '\u{2DEE}',
    '\u{2DEF}',
    '\u{2DF0}',
    '\u{2DF1}',
    '\u{2DF2}',
    '\u{2DF3}',
    '\u{2DF4}',
    '\u{2DF5}',
    '\u{2DF6}',
    '\u{2DF7}',
    '\u{2DF8}',
    '\u{2DF9}',
    '\u{2DFA}',
    '\u{2DFB}',
    '\u{2DFC}',
    '\u{2DFD}',
    '\u{2DFE}',
    '\u{2DFF}',
    '\u{A66F}',
    '\u{A67C}',
    '\u{A67D}',
    '\u{A6F0}',
    '\u{A6F1}',
    '\u{A8E0}',
    '\u{A8E1}',
    '\u{A8E2}',
    '\u{A8E3}',
    '\u{A8E4}',
    '\u{A8E5}',
    '\u{A8E6}',
    '\u{A8E7}',
    '\u{A8E8}',
    '\u{A8E9}',
    '\u{A8EA}',
    '\u{A8EB}',
    '\u{A8EC}',
    '\u{A8ED}',
    '\u{A8EE}',
    '\u{A8EF}',
    '\u{A8F0}',
    '\u{A8F1}',
    '\u{AAB0}',
    '\u{AAB2}',
    '\u{AAB3}',
    '\u{AAB7}',
    '\u{AAB8}',
    '\u{AABE}',
    '\u{AABF}',
    '\u{AAC1}',
    '\u{FE20}',
    '\u{FE21}',
    '\u{FE22}',
    '\u{FE23}',
    '\u{FE24}',
    '\u{FE25}',
    '\u{FE26}',
    '\u{10A0F}',
    '\u{10A38}',
    '\u{1D185}',
    '\u{1D186}',
    '\u{1D187}',
    '\u{1D188}',
    '\u{1D189}',
    '\u{1D1AA}',
    '\u{1D1AB}',
    '\u{1D1AC}',
    '\u{1D1AD}',
    '\u{1D242}',
    '\u{1D243}',
    '\u{1D244}',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Parsed {
    Malformed,
    Placeholder {
        row: Option<u16>,
        col: Option<u16>,
        msb: Option<u8>,
    },
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct PlaceholderCell {
    pub col: usize,
    pub parsed: Parsed,
    pub fg: ColorAttribute,
    pub underline: ColorAttribute,
}

#[derive(Debug, Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Tile {
    pub image: Arc<ImageData>,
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
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn parse_cell(text: &str) -> Option<Parsed> {
    let mut chars = text.chars();
    if chars.next() != Some(PLACEHOLDER) {
        return None;
    }
    let mut values = [None; MAX_DIACRITICS];
    for (count, c) in chars.enumerate() {
        let Some(slot) = values.get_mut(count) else {
            return Some(Parsed::Malformed);
        };
        let Ok(index) = ROW_COLUMN_DIACRITICS.binary_search(&c) else {
            return Some(Parsed::Malformed);
        };
        *slot = Some(index);
    }
    let [row, col, msb] = values;
    let Ok(row) = row.map(u16::try_from).transpose() else {
        return Some(Parsed::Malformed);
    };
    let Ok(col) = col.map(u16::try_from).transpose() else {
        return Some(Parsed::Malformed);
    };
    let Ok(msb) = msb.map(u8::try_from).transpose() else {
        return Some(Parsed::Malformed);
    };
    Some(Parsed::Placeholder { row, col, msb })
}

#[derive(Clone, Copy)]
struct Resolved {
    col: usize,
    row: u16,
    column: u16,
    msb: u8,
    fg: ColorAttribute,
    underline: ColorAttribute,
}

fn infer(
    cell: &PlaceholderCell,
    row: Option<u16>,
    col: Option<u16>,
    msb: Option<u8>,
    left: Option<&Resolved>,
) -> (u16, u16, u8) {
    let neighbor = left.filter(|l| {
        cell.col.checked_sub(1) == Some(l.col) && l.fg == cell.fg && l.underline == cell.underline
    });
    let Some(l) = neighbor else {
        return (row.unwrap_or(0), col.unwrap_or(0), msb.unwrap_or(0));
    };
    let next_column = l.column.saturating_add(1);
    match (row, col, msb) {
        (None, None, None) => (l.row, next_column, l.msb),
        (Some(r), None, None) if r == l.row => (r, next_column, l.msb),
        (Some(r), Some(c), None) if r == l.row && c == next_column => (r, c, l.msb),
        _ => (row.unwrap_or(0), col.unwrap_or(0), msb.unwrap_or(0)),
    }
}

fn color_id(fg: ColorAttribute) -> Option<u32> {
    let channel = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    match fg {
        ColorAttribute::PaletteIndex(n) => Some(u32::from(n)),
        ColorAttribute::TrueColorWithPaletteFallback(c, _)
        | ColorAttribute::TrueColorWithDefaultFallback(c) => {
            Some(channel(c.0) << 16 | channel(c.1) << 8 | channel(c.2))
        }
        ColorAttribute::Default => None,
    }
}

struct Geometry {
    cell_w: f32,
    cell_h: f32,
    box_w: f32,
    box_h: f32,
    fitted_w: f32,
    fitted_h: f32,
    offset_x: f32,
    offset_y: f32,
}

impl Geometry {
    fn new(
        cell_w: u32,
        cell_h: u32,
        width: u32,
        height: u32,
        columns: u32,
        rows: u32,
    ) -> Option<Self> {
        if cell_w == 0 || cell_h == 0 || width == 0 || height == 0 || columns == 0 || rows == 0 {
            return None;
        }
        let (cell_w, cell_h) = (cell_w as f32, cell_h as f32);
        let box_w = columns as f32 * cell_w;
        let box_h = rows as f32 * cell_h;
        let scale = (box_w / width as f32).min(box_h / height as f32);
        let fitted_w = width as f32 * scale;
        let fitted_h = height as f32 * scale;
        Some(Self {
            cell_w,
            cell_h,
            box_w,
            box_h,
            fitted_w,
            fitted_h,
            offset_x: (box_w - fitted_w) / 2.0,
            offset_y: (box_h - fitted_h) / 2.0,
        })
    }

    fn tile(
        &self,
        image: Arc<ImageData>,
        terminal_col: usize,
        row: u16,
        column: u16,
    ) -> Option<Tile> {
        let x0 = f32::from(column) * self.cell_w;
        let y0 = f32::from(row) * self.cell_h;
        let (x1, y1) = (x0 + self.cell_w, y0 + self.cell_h);
        if x0 >= self.box_w || y0 >= self.box_h {
            return None;
        }
        let ix0 = x0.max(self.offset_x);
        let ix1 = x1.min(self.offset_x + self.fitted_w);
        let iy0 = y0.max(self.offset_y);
        let iy1 = y1.min(self.offset_y + self.fitted_h);
        if ix1 <= ix0 || iy1 <= iy0 || self.fitted_w <= 0.0 || self.fitted_h <= 0.0 {
            return None;
        }
        let frac = |v: f32, offset: f32, size: f32| ((v - offset) / size).clamp(0.0, 1.0);
        let pad = |v: f32| v.round().clamp(0.0, f32::from(u16::MAX)) as u16;
        Some(Tile {
            image,
            col: terminal_col,
            span: 1,
            u0: frac(ix0, self.offset_x, self.fitted_w),
            v0: frac(iy0, self.offset_y, self.fitted_h),
            u1: frac(ix1, self.offset_x, self.fitted_w),
            v1: frac(iy1, self.offset_y, self.fitted_h),
            pad_left: pad(ix0 - x0),
            pad_top: pad(iy0 - y0),
            pad_right: pad(x1 - ix1),
            pad_bottom: pad(y1 - iy1),
        })
    }
}

fn extends(prev: &Tile, next: &Tile) -> bool {
    Arc::ptr_eq(&prev.image, &next.image)
        && prev.col.saturating_add(prev.span) == next.col
        && prev.v0 == next.v0
        && prev.v1 == next.v1
        && prev.pad_top == next.pad_top
        && prev.pad_bottom == next.pad_bottom
        && prev.u1 == next.u0
        && prev.pad_right == 0
        && next.pad_left == 0
}

/// `cells` are one line's placeholder cells, left to right. `lookup` maps an
/// image id to `(data, width, height, columns, rows)`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn resolve_line(
    cells: &[PlaceholderCell],
    lookup: impl Fn(u32) -> Option<(Arc<ImageData>, u32, u32, u32, u32)>,
    cell_w: u32,
    cell_h: u32,
) -> Vec<Tile> {
    let mut tiles: Vec<Tile> = Vec::new();
    let mut left: Option<Resolved> = None;
    for cell in cells {
        let Parsed::Placeholder { row, col, msb } = cell.parsed else {
            left = None;
            continue;
        };
        let (row, column, msb) = infer(cell, row, col, msb, left.as_ref());
        left = Some(Resolved {
            col: cell.col,
            row,
            column,
            msb,
            fg: cell.fg,
            underline: cell.underline,
        });
        let Some(color) = color_id(cell.fg) else {
            continue;
        };
        let Some((image, width, height, columns, rows)) = lookup(color | u32::from(msb) << 24)
        else {
            continue;
        };
        if u32::from(row) >= rows || u32::from(column) >= columns {
            continue;
        }
        let Some(geometry) = Geometry::new(cell_w, cell_h, width, height, columns, rows) else {
            continue;
        };
        let Some(tile) = geometry.tile(image, cell.col, row, column) else {
            continue;
        };
        match tiles.last_mut() {
            Some(prev) if extends(prev, &tile) => {
                prev.span += 1;
                prev.u1 = tile.u1;
                prev.pad_right = tile.pad_right;
            }
            _ => tiles.push(tile),
        }
    }
    tiles
}

#[cfg(test)]
#[path = "kitty_placeholder_tests.rs"]
mod tests;
