use termwiz::escape::{Action, Sixel};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SixelModes {
    pub display_mode: bool,
    pub scrolls_right: bool,
}

impl SixelModes {
    pub(crate) fn observe(&mut self, action: &Action) {
        let _ = action;
    }
}

pub(crate) fn needs_extra_row(sixel: &Sixel, cell_height: u32, modes: SixelModes) -> bool {
    let _ = (sixel, cell_height, modes);
    false
}

#[cfg(test)]
#[path = "sixel_cursor_tests.rs"]
mod tests;
