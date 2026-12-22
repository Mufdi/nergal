//! VT emulation backend built on `wezterm-term`.
//!
//! Each [`TerminalSession`] owns a wezterm `Terminal` and a PTY writer;
//! the [`TerminalHandle`] wraps it with a [`GridDiffer`] and an async
//! emitter task that ships grid updates to the frontend over a per-terminal channel.
//! [`NergalTerminalConfig`] is the [`TerminalConfiguration`] impl — it
//! advertises the Kitty keyboard protocol (encoded by `kitty_keyboard`,
//! switchable off with `NERGAL_DISABLE_KITTY_KEYBOARD=1`) and bumps
//! scrollback to 10k rows.

#![allow(dead_code, unused_imports)]

pub(crate) mod alerts;
pub(crate) mod apc_guard;
pub(crate) mod config;
mod differ;
mod emitter;
pub(crate) mod image_fetch;
mod input;
pub(crate) mod kitty_apc;
pub mod kitty_gate;
pub(crate) mod kitty_keyboard;
pub(crate) mod kitty_placeholder;
pub(crate) mod kitty_virtual;
pub mod program_status;
pub(crate) mod session;
mod sixel_cursor;
mod types;
pub mod write_queue;

#[cfg(test)]
mod alerts_security_tests;
#[cfg(test)]
mod alerts_tests;
#[cfg(test)]
mod image_fetch_gif_review_tests;
#[cfg(test)]
mod image_fetch_tests;
#[cfg(test)]
pub(crate) mod kitty_keyboard_tests;
#[cfg(test)]
#[allow(clippy::type_complexity)]
mod pixel_geometry_tests;
#[cfg(test)]
mod session_alerts_tests;
#[cfg(test)]
mod session_sixel_cursor_tests;
#[cfg(test)]
mod sixel_zero_pixel_tests;

pub use config::NergalTerminalConfig;
pub use differ::GridDiffer;
pub use emitter::TerminalHandle;
pub use input::map_event;
pub use session::{MouseMods, PrimaryButton, PrimaryKind, TerminalSession};
pub use types::{
    CellSnapshot, CursorSnapshot, GridRow, GridSnapshot, GridUpdate, ImageRun, ScrollOutcome,
    SearchResult, TerminalKeyEvent,
};
