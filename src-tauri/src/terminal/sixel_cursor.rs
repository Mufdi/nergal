use termwiz::escape::csi::{CSI, DecPrivateMode, DecPrivateModeCode, Mode};
use termwiz::escape::{Action, Esc, EscCode, Sixel, SixelData};

const MAX_IMAGE_BYTES: u64 = 100_000_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SixelModes {
    pub display_mode: bool,
    pub scrolls_right: bool,
}

impl SixelModes {
    pub(crate) fn observe(&mut self, action: &Action) {
        match action {
            Action::CSI(CSI::Mode(Mode::SetDecPrivateMode(DecPrivateMode::Code(code)))) => {
                self.set(code, true);
            }
            Action::CSI(CSI::Mode(Mode::ResetDecPrivateMode(DecPrivateMode::Code(code)))) => {
                self.set(code, false);
            }
            Action::Esc(Esc::Code(EscCode::FullReset)) => *self = Self::default(),
            _ => {}
        }
    }

    fn set(&mut self, code: &DecPrivateModeCode, on: bool) {
        match *code {
            DecPrivateModeCode::SixelDisplayMode => self.display_mode = on,
            DecPrivateModeCode::SixelScrollsRight => self.scrolls_right = on,
            _ => {}
        }
    }
}

/// wezterm leaves the cursor on the image's last row, but xterm (and chafa 1.8) expect it one row
/// lower. chafa 1.8 cuts the raster to a multiple of 6 and always ends with `-`, so a trailing
/// NewLine is the signal rather than any comparison against the cell grid.
pub(crate) fn needs_extra_row(sixel: &Sixel, _cell_height: u32, modes: SixelModes) -> bool {
    if modes.display_mode || modes.scrolls_right {
        return false;
    }
    let (width, height) = sixel.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) * 4 > MAX_IMAGE_BYTES {
        return false;
    }
    let last_drawing = sixel.data.iter().rev().find(|item| {
        matches!(
            item,
            SixelData::Data(_) | SixelData::Repeat { .. } | SixelData::NewLine
        )
    });
    matches!(last_drawing, Some(SixelData::NewLine))
}

#[cfg(test)]
#[path = "sixel_cursor_tests.rs"]
mod tests;
