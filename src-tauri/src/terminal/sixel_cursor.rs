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

/// Mirrors wezterm's image placement: it leaves the cursor on the image's last row, while xterm
/// (and chafa 1.8) expect a trailing `-` to move it one row lower.
pub(crate) fn needs_extra_row(sixel: &Sixel, cell_height: u32, modes: SixelModes) -> bool {
    if modes.display_mode || modes.scrolls_right {
        return false;
    }
    let (width, height) = sixel.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) * 4 > MAX_IMAGE_BYTES {
        return false;
    }
    let cell_height = u64::from(cell_height.max(1));
    let height_in_cells = u64::from(height).div_ceil(cell_height);
    let bands = sixel
        .data
        .iter()
        .filter(|item| matches!(item, SixelData::NewLine))
        .count() as u64;
    (6 * bands) / cell_height > height_in_cells - 1
}

#[cfg(test)]
#[path = "sixel_cursor_tests.rs"]
mod tests;
