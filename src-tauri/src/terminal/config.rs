use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, RwLock};
use termwiz::color::SrgbaTuple;
use wezterm_term::TerminalConfiguration;
use wezterm_term::color::ColorPalette;

pub fn kitty_keyboard_enabled(disabled: Option<&str>) -> bool {
    disabled != Some("1")
}

pub type DefaultColors = ([u8; 3], [u8; 3]);
pub type ColorCell = Arc<RwLock<Option<DefaultColors>>>;

static SHARED_COLORS: LazyLock<ColorCell> = LazyLock::new(|| Arc::new(RwLock::new(None)));

pub fn shared_colors() -> ColorCell {
    Arc::clone(&SHARED_COLORS)
}

pub type AnsiPalette = [[u8; 3]; 16];
pub type AnsiCell = Arc<RwLock<Option<AnsiPalette>>>;

static SHARED_ANSI: LazyLock<AnsiCell> = LazyLock::new(|| Arc::new(RwLock::new(None)));

pub fn shared_ansi() -> AnsiCell {
    Arc::clone(&SHARED_ANSI)
}

pub fn set_ansi(cell: &AnsiCell, palette: Option<AnsiPalette>) -> bool {
    let Ok(mut slot) = cell.write() else {
        return false;
    };
    if *slot == palette {
        return false;
    }
    *slot = palette;
    true
}

pub fn set_colors(cell: &ColorCell, fg: [u8; 3], bg: [u8; 3]) {
    if let Ok(mut slot) = cell.write() {
        *slot = Some((fg, bg));
    }
}

/// nergal's [`TerminalConfiguration`] implementation.
///
/// Differences from the wezterm-term defaults:
/// - **CSI-u key encoding off** (same as wezterm default). Turning it on
///   wraps Ctrl+Backspace in `\x1b[8;5u`, which breaks the shells' default
///   `^H -> backward-kill-word` binding.
/// - **Kitty keyboard protocol on by default**. termwiz never encodes kitty
///   keys, so `TerminalSession::key_down` routes them through
///   `kitty_keyboard`, which wraps the wezterm encoder. The switch exists
///   so `NERGAL_DISABLE_KITTY_KEYBOARD=1` can restore the unadvertised
///   behavior: no answer to `CSI ? u`, pushes ignored.
/// - Scrollback defaults to 10_000 rows (wezterm default is 3_500; nergal
///   sessions tend to produce longer tool-output transcripts).
#[derive(Debug)]
pub struct NergalTerminalConfig {
    generation: AtomicUsize,
    scrollback_size: usize,
    color_palette: ColorPalette,
    colors: ColorCell,
    ansi: AnsiCell,
    kitty_keyboard: bool,
}

impl NergalTerminalConfig {
    pub fn new() -> Self {
        Self::with_theme(shared_colors(), shared_ansi())
    }

    pub fn with_colors(colors: ColorCell) -> Self {
        Self::with_theme(colors, Arc::new(RwLock::new(None)))
    }

    pub fn with_theme(colors: ColorCell, ansi: AnsiCell) -> Self {
        Self {
            generation: AtomicUsize::new(0),
            scrollback_size: 10_000,
            color_palette: ColorPalette::default(),
            colors,
            ansi,
            kitty_keyboard: true,
        }
    }

    #[cfg(test)]
    pub fn ansi_cell(&self) -> &AnsiCell {
        &self.ansi
    }

    #[cfg(test)]
    pub fn colors_cell(&self) -> &ColorCell {
        &self.colors
    }

    pub fn with_kitty_keyboard(mut self, enabled: bool) -> Self {
        self.kitty_keyboard = enabled;
        self
    }

    pub fn with_scrollback(mut self, rows: usize) -> Self {
        self.scrollback_size = rows;
        self.generation.fetch_add(1, Ordering::Relaxed);
        self
    }
}

impl Default for NergalTerminalConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalConfiguration for NergalTerminalConfig {
    fn generation(&self) -> usize {
        self.generation.load(Ordering::Relaxed)
    }

    fn scrollback_size(&self) -> usize {
        self.scrollback_size
    }

    fn enable_csi_u_key_encoding(&self) -> bool {
        false
    }

    fn enable_kitty_keyboard(&self) -> bool {
        self.kitty_keyboard
    }

    fn enable_kitty_graphics(&self) -> bool {
        true
    }

    fn color_palette(&self) -> ColorPalette {
        let mut palette = self.color_palette.clone();
        if let Some((fg, bg)) = self.colors.read().ok().and_then(|slot| *slot) {
            palette.foreground = SrgbaTuple::from((fg[0], fg[1], fg[2]));
            palette.background = SrgbaTuple::from((bg[0], bg[1], bg[2]));
        }
        if let Some(ansi) = self.ansi.read().ok().and_then(|slot| *slot) {
            for (index, [r, g, b]) in ansi.into_iter().enumerate() {
                palette.colors.0[index] = SrgbaTuple::from((r, g, b));
            }
        }
        palette
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_config_shares_the_process_wide_theme_cells() {
        let config = NergalTerminalConfig::new();
        assert!(Arc::ptr_eq(config.colors_cell(), &shared_colors()));
        assert!(Arc::ptr_eq(config.ansi_cell(), &shared_ansi()));
    }
}
