use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use wezterm_term::color::ColorPalette;
use wezterm_term::{Clipboard, ClipboardSelection, TerminalConfiguration};
use wezterm_term::{Terminal, TerminalSize};

use super::alerts::{AlertIdentity, AlertRelay};
use super::apc_guard::ApcGuard;
use super::config::NergalTerminalConfig;
use super::image_fetch::{ImageRegistry, hash_to_hex};
use super::input::map_event;
use super::kitty_apc::{KittyKeyReader, pair};
use super::kitty_gate::{GateGeometry, GateItem, GateLimits, KittyGate, PlaceKey};
use super::kitty_keyboard::{Route, encode, kitty_keys_active, route, text_bytes};
use super::kitty_placeholder::{PlaceholderCell, parse_cell, resolve_line};
use super::kitty_virtual::VirtualImages;
use super::program_status::{Osc7501, ProgramStatusScanner};
use super::sixel_cursor::{SixelModes, needs_extra_row};
use super::types::{
    CellSnapshot, CursorSnapshot, CursorStyle, GridSnapshot, ImageRun, ScrollOutcome, SearchMatch,
    SearchResult, SearchSegment, TerminalKeyEvent, UnderlineStyle,
};

const OSC52_MAX_BYTES: usize = 1_048_576;
pub(crate) const SEARCH_MAX_QUERY_CHARS: usize = 256;
const SEARCH_MAX_MATCHES: usize = 10_000;

#[derive(Default)]
struct ClipboardInbox {
    text: Option<String>,
    dropped: bool,
}

struct OscClipboard(Arc<Mutex<ClipboardInbox>>);

impl Clipboard for OscClipboard {
    fn set_contents(
        &self,
        selection: ClipboardSelection,
        data: Option<String>,
    ) -> anyhow::Result<()> {
        let Some(text) = data else {
            return Ok(());
        };
        if selection == ClipboardSelection::PrimarySelection || text.is_empty() {
            return Ok(());
        }
        let Ok(mut inbox) = self.0.lock() else {
            return Ok(());
        };
        if text.len() > OSC52_MAX_BYTES {
            inbox.dropped = true;
        } else {
            inbox.text = Some(text);
        }
        Ok(())
    }
}

pub type SyncState = Arc<Mutex<Option<Instant>>>;

const SYNC_ON: &[u8] = b"\x1b[?2026h";
const SYNC_OFF: &[u8] = b"\x1b[?2026l";
pub(crate) const KITTY_MAX_STACK_DEPTH: usize = 8;

const FULL_RESET: &[u8] = b"\x1bc";

enum SyncEvent {
    On,
    Off,
    Reset,
}

fn placement_footprint(action: &termwiz::escape::Action) -> Option<(u32, u32)> {
    use termwiz::escape::Action;
    use termwiz::escape::apc::KittyImage;
    let Action::KittyImage(image) = action else {
        return None;
    };
    match image.as_ref() {
        KittyImage::Display { placement, .. }
        | KittyImage::TransmitDataAndDisplay { placement, .. } => {
            Some((placement.columns?, placement.rows?))
        }
        _ => None,
    }
}

fn transmit_image_id(action: &termwiz::escape::Action) -> Option<u32> {
    use termwiz::escape::Action;
    use termwiz::escape::apc::KittyImage;
    let Action::KittyImage(image) = action else {
        return None;
    };
    match image.as_ref() {
        KittyImage::TransmitDataAndDisplay { transmit, .. } => transmit.image_id,
        _ => None,
    }
}

fn set_transmit_image_id(action: &mut termwiz::escape::Action, id: u32) {
    use termwiz::escape::Action;
    use termwiz::escape::apc::KittyImage;
    if let Action::KittyImage(image) = action
        && let KittyImage::TransmitDataAndDisplay { transmit, .. } = image.as_mut()
    {
        transmit.image_id = Some(id);
    }
}

fn match_sync(window: &[u8]) -> Option<SyncEvent> {
    if window.ends_with(SYNC_ON) {
        Some(SyncEvent::On)
    } else if window.ends_with(SYNC_OFF) {
        Some(SyncEvent::Off)
    } else if window.ends_with(FULL_RESET) {
        Some(SyncEvent::Reset)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PrimaryButton {
    Left,
    Middle,
    Right,
    None,
}

#[derive(Debug, Clone, Copy)]
pub enum PrimaryKind {
    Press,
    Release,
    Move,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MouseMods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

const FALLBACK_CELL_WIDTH: usize = 8;
const FALLBACK_CELL_HEIGHT: usize = 16;

/// wezterm-term divides by `pixel / cols` while placing inline images, so an axis below one
/// pixel per cell must never reach it.
pub fn clamp_pixel_geometry(
    cols: u16,
    rows: u16,
    pixel_width: Option<u16>,
    pixel_height: Option<u16>,
) -> (u16, u16) {
    fn axis(count: u16, pixels: Option<u16>, fallback_cell: usize) -> u16 {
        let count = usize::from(count);
        let value = match pixels {
            Some(p) if usize::from(p) >= count => usize::from(p),
            _ => count * fallback_cell,
        };
        value.min(usize::from(u16::MAX)) as u16
    }
    (
        axis(cols, pixel_width, FALLBACK_CELL_WIDTH),
        axis(rows, pixel_height, FALLBACK_CELL_HEIGHT),
    )
}

/// A single terminal emulator instance owned by the backend.
///
/// Phase 1 only: no IPC coupling, no coalescing, no grid differ. Those land
/// in Phase 2. What this gives us is the ability to feed PTY bytes in, read
/// the resulting screen state out, and cover it with unit tests.
pub struct TerminalSession {
    terminal: Terminal,
    cols: u16,
    rows: u16,
    pixel_width: u16,
    pixel_height: u16,
    /// How many lines above the live bottom the visible window is currently
    /// scrolled. `0` means pinned to the bottom; positive values reveal
    /// scrollback history.
    scroll_offset: usize,
    /// `screen.scrollback_rows()` observed during the previous
    /// `grid_snapshot` call. Used to keep the user's view anchored on the
    /// same content when new PTY output pushes lines into scrollback while
    /// the user is scrolled up.
    last_scrollback_rows: usize,
    /// Bumped when the column count changes: a column change rewraps the scrollback, so a
    /// stable row index then names different content.
    reflow_epoch: u64,
    clipboard_inbox: Arc<Mutex<ClipboardInbox>>,
    sync_since: SyncState,
    sync_tail: Vec<u8>,
    image_registry: ImageRegistry,
    status_scanner: ProgramStatusScanner,
    status_reply: Option<Box<dyn Write + Send>>,
    query_seen: bool,
    title_set: bool,
    parser: termwiz::escape::parser::Parser,
    kitty_gate: KittyGate,
    sixel_modes: SixelModes,
    kitty_keys: KittyKeyReader,
    virtual_images: VirtualImages,
    apc_guard: ApcGuard,
    alerts: AlertRelay,
    key_sink: SharedSink,
    #[cfg(test)]
    guarded_tap: Option<Vec<u8>>,
    #[cfg(test)]
    bypass_apc_guard: bool,
}

/// The writer is shared with wezterm-term so keys the session encodes itself and the replies
/// wezterm writes reach the PTY through one handle; the mutex is held for one write and flush.
#[derive(Clone)]
struct SharedSink(Arc<Mutex<Box<dyn Write + Send>>>);

impl SharedSink {
    fn send(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut inner = self
            .0
            .lock()
            .map_err(|_| std::io::Error::other("key sink poisoned"))?;
        inner.write_all(bytes)?;
        inner.flush()
    }
}

impl Write for SharedSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut inner = self
            .0
            .lock()
            .map_err(|_| std::io::Error::other("key sink poisoned"))?;
        inner.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let mut inner = self
            .0
            .lock()
            .map_err(|_| std::io::Error::other("key sink poisoned"))?;
        inner.flush()
    }
}

fn changes_kitty_flags(action: &termwiz::escape::Action) -> bool {
    use termwiz::escape::Action;
    use termwiz::escape::csi::{CSI, Keyboard};
    use termwiz::escape::esc::{Esc, EscCode};
    matches!(
        action,
        Action::CSI(CSI::Keyboard(
            Keyboard::PushKittyState { .. }
                | Keyboard::PopKittyState(_)
                | Keyboard::SetKittyState { .. }
        )) | Action::Esc(Esc::Code(EscCode::FullReset))
    )
}

fn alt_screen_toggle(action: &termwiz::escape::Action) -> Option<bool> {
    use termwiz::escape::Action;
    use termwiz::escape::csi::{CSI, DecPrivateMode, DecPrivateModeCode, Mode};
    let Action::CSI(CSI::Mode(Mode::SetDecPrivateMode(mode) | Mode::ResetDecPrivateMode(mode))) =
        action
    else {
        return None;
    };
    let DecPrivateMode::Code(
        DecPrivateModeCode::EnableAlternateScreen
        | DecPrivateModeCode::OptEnableAlternateScreen
        | DecPrivateModeCode::ClearAndEnableAlternateScreen,
    ) = mode
    else {
        return None;
    };
    Some(matches!(
        action,
        Action::CSI(CSI::Mode(Mode::SetDecPrivateMode(_)))
    ))
}

fn is_title_osc(action: &termwiz::escape::Action) -> bool {
    use termwiz::escape::osc::OperatingSystemCommand as Osc;
    matches!(
        action,
        termwiz::escape::Action::OperatingSystemCommand(osc)
            if matches!(
                **osc,
                Osc::SetIconNameAndWindowTitle(_)
                    | Osc::SetWindowTitle(_)
                    | Osc::SetWindowTitleSun(_)
                    | Osc::SetIconName(_)
                    | Osc::SetIconNameSun(_)
            )
    )
}

fn clear_kitty_stack() -> termwiz::escape::Action {
    use termwiz::escape::Action;
    use termwiz::escape::csi::{CSI, Keyboard};
    Action::CSI(CSI::Keyboard(Keyboard::PopKittyState(128)))
}

fn clear_modify_other_keys() -> termwiz::escape::Action {
    use termwiz::escape::Action;
    use termwiz::escape::csi::{CSI, Mode, XtermKeyModifierResource};
    Action::CSI(CSI::Mode(Mode::XtermKeyMode {
        resource: XtermKeyModifierResource::OtherKeys,
        value: None,
    }))
}

impl TerminalSession {
    /// Build a session. `writer` is whatever the terminal should use to talk
    /// back to the PTY (answerbacks, mouse reports, encoded keyboard input).
    /// In tests pass a `Vec<u8>` or `std::io::sink()`; in production this
    /// will be wired to the `portable-pty` master writer.
    pub fn new(cols: u16, rows: u16, writer: Box<dyn Write + Send>) -> Self {
        Self::with_config(cols, rows, writer, NergalTerminalConfig::new())
    }

    pub fn new_with_pixels(
        cols: u16,
        rows: u16,
        pixel_width: Option<u16>,
        pixel_height: Option<u16>,
        writer: Box<dyn Write + Send>,
    ) -> Self {
        Self::with_config_and_pixels(
            cols,
            rows,
            pixel_width,
            pixel_height,
            writer,
            NergalTerminalConfig::new(),
        )
    }

    pub fn with_config(
        cols: u16,
        rows: u16,
        writer: Box<dyn Write + Send>,
        config: NergalTerminalConfig,
    ) -> Self {
        Self::with_config_and_pixels(cols, rows, None, None, writer, config)
    }

    pub fn with_config_and_pixels(
        cols: u16,
        rows: u16,
        pixel_width: Option<u16>,
        pixel_height: Option<u16>,
        writer: Box<dyn Write + Send>,
        config: NergalTerminalConfig,
    ) -> Self {
        let (pixel_width, pixel_height) =
            clamp_pixel_geometry(cols, rows, pixel_width, pixel_height);
        let size = TerminalSize {
            rows: rows as usize,
            cols: cols as usize,
            pixel_width: pixel_width as usize,
            pixel_height: pixel_height as usize,
            dpi: 0,
        };
        let key_sink = SharedSink(Arc::new(Mutex::new(writer)));
        let mut terminal = Terminal::new(
            size,
            Arc::new(config),
            "nergal",
            env!("CARGO_PKG_VERSION"),
            Box::new(key_sink.clone()),
        );
        let clipboard_inbox = Arc::new(Mutex::new(ClipboardInbox::default()));
        let clipboard_handler: Arc<dyn Clipboard> =
            Arc::new(OscClipboard(Arc::clone(&clipboard_inbox)));
        terminal.set_clipboard(&clipboard_handler);
        let alerts = AlertRelay::new();
        terminal.set_notification_handler(alerts.bell_handler());
        Self {
            terminal,
            cols,
            rows,
            pixel_width,
            pixel_height,
            scroll_offset: 0,
            last_scrollback_rows: 0,
            reflow_epoch: 0,
            clipboard_inbox,
            sync_since: Arc::new(Mutex::new(None)),
            sync_tail: Vec::new(),
            image_registry: ImageRegistry::default(),
            status_scanner: ProgramStatusScanner::default(),
            status_reply: None,
            query_seen: false,
            title_set: false,
            parser: termwiz::escape::parser::Parser::new(),
            kitty_gate: KittyGate::default(),
            sixel_modes: SixelModes::default(),
            kitty_keys: KittyKeyReader::new(),
            virtual_images: VirtualImages::default(),
            apc_guard: ApcGuard::new(),
            alerts,
            key_sink,
            #[cfg(test)]
            guarded_tap: None,
            #[cfg(test)]
            bypass_apc_guard: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_apc_guard_cap(&mut self, cap: usize) {
        self.apc_guard = ApcGuard::with_cap(cap);
    }

    #[cfg(test)]
    pub(crate) fn tap_guarded_bytes(&mut self) {
        self.guarded_tap = Some(Vec::new());
    }

    #[cfg(test)]
    pub(crate) fn take_guarded_bytes(&mut self) -> Vec<u8> {
        self.guarded_tap
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn bypass_apc_guard(&mut self, bypass: bool) {
        self.bypass_apc_guard = bypass;
    }

    pub fn set_kitty_limits(&mut self, limits: GateLimits) {
        self.kitty_gate.set_limits(limits);
    }

    pub fn set_kitty_query_answers(&mut self, answer: bool) {
        self.kitty_gate.set_answer_queries(answer);
    }

    pub(crate) fn virtual_images(&self) -> &VirtualImages {
        &self.virtual_images
    }

    pub fn take_kitty_capped_notice(&mut self) -> bool {
        self.kitty_gate.take_capped_notice()
    }

    pub fn alerts(&self) -> AlertRelay {
        self.alerts.clone()
    }

    pub fn set_alert_identity(&mut self, identity: AlertIdentity) {
        self.alerts.set_identity(identity);
    }

    pub fn set_status_reply(&mut self, writer: Box<dyn Write + Send>) {
        self.status_reply = Some(writer);
    }

    /// True once after a chunk carried an OSC 7501 query: only Claude Code with the protocol
    /// on sends one, so it is the signal that its reports can be trusted. Codex reports without
    /// querying and is trusted by the foreground check in `pty.rs` instead.
    pub fn take_query_seen(&mut self) -> bool {
        std::mem::take(&mut self.query_seen)
    }

    pub fn image_registry(&self) -> &ImageRegistry {
        &self.image_registry
    }

    pub fn sync_output_since(&self) -> Option<Instant> {
        self.sync_since.lock().ok().and_then(|slot| *slot)
    }

    pub fn sync_state(&self) -> SyncState {
        Arc::clone(&self.sync_since)
    }

    // wezterm-term tracks no 2026 state of its own, and sequences can straddle PTY reads,
    // so the last 7 bytes are carried between calls.
    fn track_sync_mode(&mut self, bytes: &[u8]) {
        let carried = self.sync_tail.len();
        let mut window = std::mem::take(&mut self.sync_tail);
        window.extend_from_slice(bytes);
        for end in 1..=window.len() {
            // Matches that finish inside the carried tail were already handled.
            if end <= carried {
                continue;
            }
            let Some(event) = match_sync(&window[..end]) else {
                continue;
            };
            let Ok(mut slot) = self.sync_since.lock() else {
                continue;
            };
            match event {
                SyncEvent::On => {
                    if slot.is_none() {
                        *slot = Some(Instant::now());
                    }
                }
                SyncEvent::Off | SyncEvent::Reset => *slot = None,
            }
        }
        let keep = window.len().min(SYNC_ON.len() - 1);
        self.sync_tail = window.split_off(window.len() - keep);
    }

    /// Feed bytes from the PTY reader into the VT parser. Returns the OSC 7501 report bodies
    /// found in this chunk. OSC 7501 queries are answered before the chunk is parsed, and a kitty
    /// `a=q` query when its batch is applied; either reply is queued ahead of wezterm's own answer
    /// to a DA1 that follows in the same read.
    pub fn advance_bytes(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        self.track_sync_mode(bytes);
        let mut reports = Vec::new();
        for found in self.status_scanner.feed(bytes) {
            match found {
                Osc7501::Query => {
                    self.query_seen = true;
                    if let Some(reply) = self.status_reply.as_mut()
                        && let Err(e) = reply.write_all(b"\x1b]7501;?\x1b\\")
                    {
                        tracing::warn!("OSC 7501 reply failed: {e}");
                    }
                }
                Osc7501::Report(body) => reports.push(body),
            }
        }
        // Both parsers must see the same bytes in the same call or the records stop lining up.
        #[cfg(test)]
        let guarded = if self.bypass_apc_guard {
            std::borrow::Cow::Borrowed(bytes)
        } else {
            self.apc_guard.guard(bytes)
        };
        #[cfg(not(test))]
        let guarded = self.apc_guard.guard(bytes);
        #[cfg(test)]
        if let Some(tap) = self.guarded_tap.as_mut() {
            tap.extend_from_slice(&guarded);
        }
        let records = self.kitty_keys.feed(&guarded);
        let actions = self.parser.parse_as_vec(&guarded);
        for action in &actions {
            self.alerts.observe(action);
            if is_title_osc(action) {
                self.title_set = true;
            }
        }
        // Without a kitty action there is nothing to pair, judge or stack-check, and a pending
        // terminator swallow is the only gate state a plain batch could change.
        if self.kitty_gate.passes_plain_batches()
            && !actions
                .iter()
                .any(|action| matches!(action, termwiz::escape::Action::KittyImage(_)))
        {
            self.perform_with_sixel_rows(actions);
            return reports;
        }
        let items = self
            .kitty_gate
            .admit_keyed(pair(actions, records), self.gate_geometry());
        self.apply_items(items);
        reports
    }

    fn perform_with_sixel_rows(&mut self, actions: Vec<termwiz::escape::Action>) {
        use termwiz::escape::Action;
        if !actions
            .iter()
            .any(|action| matches!(action, Action::Sixel(_)))
        {
            for action in &actions {
                self.sixel_modes.observe(action);
            }
            self.perform_tracked(actions);
            return;
        }
        let cell_height = self.cell_pixels().1;
        let mut batch = Vec::with_capacity(actions.len());
        for action in actions {
            self.sixel_modes.observe(&action);
            let extra_row = match &action {
                Action::Sixel(sixel) => needs_extra_row(sixel, cell_height, self.sixel_modes),
                _ => false,
            };
            batch.push(action);
            if extra_row {
                batch.push(Action::Control(termwiz::escape::ControlCode::LineFeed));
            }
        }
        self.perform_tracked(batch);
    }

    /// An agent that leaves its kitty flags can leave modifyOtherKeys on, and RIS does not clear
    /// that level, so the shell would keep getting `ESC[27;5;99~` for Ctrl+C. Each action that can
    /// end the active flags runs alone so the decision never depends on how a read was cut.
    fn perform_tracked(&mut self, actions: Vec<termwiz::escape::Action>) {
        if !actions
            .iter()
            .any(|a| changes_kitty_flags(a) || alt_screen_toggle(a).is_some())
        {
            self.terminal.perform_actions(actions);
            return;
        }
        let mut run = Vec::new();
        for action in actions {
            if let Some(enter) = alt_screen_toggle(&action) {
                if !run.is_empty() {
                    self.terminal.perform_actions(std::mem::take(&mut run));
                }
                self.perform_alt_screen_toggle(action, enter);
                continue;
            }
            if !changes_kitty_flags(&action) {
                run.push(action);
                continue;
            }
            if !run.is_empty() {
                self.terminal.perform_actions(std::mem::take(&mut run));
            }
            let was_active = kitty_keys_active(self.kitty_flags());
            self.terminal.perform_actions(vec![action]);
            if was_active && !kitty_keys_active(self.kitty_flags()) {
                self.terminal
                    .perform_actions(vec![clear_modify_other_keys()]);
            }
        }
        if !run.is_empty() {
            self.terminal.perform_actions(run);
        }
    }

    /// wezterm clears the kitty stack only on RIS, so flags a program left on the alternate screen
    /// would reach the next program that enters it. Kitty keeps one stack per screen and a screen
    /// starts empty; entering or leaving drops whatever the alternate stack still holds. The
    /// modifyOtherKeys level is not touched here: it follows D8, which reads the current screen.
    fn perform_alt_screen_toggle(&mut self, action: termwiz::escape::Action, enter: bool) {
        if !enter && self.terminal.is_alt_screen_active() {
            self.terminal.perform_actions(vec![clear_kitty_stack()]);
        }
        self.terminal.perform_actions(vec![action]);
        if enter && self.terminal.is_alt_screen_active() {
            self.terminal.perform_actions(vec![clear_kitty_stack()]);
        }
    }

    pub fn kitty_flags(&self) -> u16 {
        match self.terminal.get_keyboard_encoding() {
            termwiz::input::KeyboardEncoding::Kitty(flags) => flags.bits(),
            _ => 0,
        }
    }

    fn cell_pixels(&self) -> (u32, u32) {
        (
            u32::from(self.pixel_width) / u32::from(self.cols.max(1)),
            u32::from(self.pixel_height) / u32::from(self.rows.max(1)),
        )
    }

    fn gate_geometry(&self) -> GateGeometry {
        let (cell_width, cell_height) = self.cell_pixels();
        GateGeometry {
            cols: usize::from(self.cols),
            rows: usize::from(self.rows),
            cell_width,
            cell_height,
        }
    }

    /// wezterm clones a cell's whole image list on every placement over it, so deep stacks cost
    /// O(depth^2) and grow every frame; a placement over a full stack is dropped and pauses kitty.
    ///
    /// A reply closes the batch before it is written, so it reaches the PTY ahead of the answers
    /// wezterm produces for sequences that follow it in the same read.
    fn apply_items(&mut self, items: Vec<GateItem>) {
        let mut ready = Vec::with_capacity(items.len());
        for item in items {
            match item {
                GateItem::Emulator(mut action) => {
                    if let Some((columns, rows)) = placement_footprint(&action) {
                        if !ready.is_empty() {
                            self.perform_with_sixel_rows(std::mem::take(&mut ready));
                        }
                        let fresh =
                            transmit_image_id(&action).filter(|id| self.kitty_gate.is_fresh(*id));
                        let key = fresh.map(|_| self.place_key(columns, rows));
                        let old = key.and_then(|key| {
                            let old = self.kitty_gate.find_anchor(&key)?;
                            self.footprint_holds_image(columns, rows, old)
                                .then_some(old)
                        });
                        if self.stack_is_full(columns, rows, old) {
                            self.kitty_gate.mark_capped();
                            continue;
                        }
                        if let (Some(fresh), Some(key)) = (fresh, key) {
                            match old {
                                Some(old) => {
                                    set_transmit_image_id(&mut action, old);
                                    self.kitty_gate.settle_replacement(old, fresh);
                                }
                                None => self.kitty_gate.record_place(fresh, key),
                            }
                        }
                    }
                    ready.push(action);
                }
                GateItem::Virtual(op) => self.virtual_images.apply(op),
                GateItem::Reply(bytes) => {
                    if !ready.is_empty() {
                        self.perform_with_sixel_rows(std::mem::take(&mut ready));
                    }
                    if let Some(reply) = self.status_reply.as_mut()
                        && let Err(e) = reply.write_all(&bytes)
                    {
                        tracing::warn!("kitty query reply failed: {e}");
                    }
                }
            }
        }
        self.perform_with_sixel_rows(ready);
    }

    fn place_key(&self, columns: u32, rows: u32) -> PlaceKey {
        let cursor = self.terminal.cursor_pos();
        PlaceKey {
            alt_screen: self.terminal.is_alt_screen_active(),
            stable_row: self.terminal.screen().visible_row_to_stable_row(cursor.y),
            col: cursor.x,
            columns,
            rows,
        }
    }

    fn footprint_holds_image(&self, columns: u32, rows: u32, image_id: u32) -> bool {
        let cursor = self.terminal.cursor_pos();
        let screen = self.terminal.screen();
        let first_row = cursor.y.max(0) as usize;
        let last_row = first_row.saturating_add(rows as usize);
        if last_row > screen.physical_rows {
            return false;
        }
        let last_col = cursor.x.saturating_add(columns as usize);
        (first_row..last_row).all(|row| {
            let phys = screen.phys_row(row as i64);
            screen
                .lines_in_phys_range(phys..phys + 1)
                .iter()
                .all(|line| {
                    (cursor.x..last_col).all(|col| {
                        line.get_cell(col).is_some_and(|cell| {
                            cell.attrs().images().is_some_and(|images| {
                                images
                                    .iter()
                                    .any(|image| image.image_id() == Some(image_id))
                            })
                        })
                    })
                })
        })
    }

    fn stack_is_full(&self, columns: u32, rows: u32, skip: Option<u32>) -> bool {
        let cursor = self.terminal.cursor_pos();
        let screen = self.terminal.screen();
        let first_row = cursor.y.max(0) as usize;
        let last_row = first_row
            .saturating_add(rows as usize)
            .min(screen.physical_rows);
        if first_row >= last_row {
            return false;
        }
        // wezterm keeps `cursor.x == physical_cols` after an out-of-range CUP and still writes
        // image cells there, so the covered columns are not clipped to the visible width.
        let first_col = cursor.x;
        let last_col = first_col.saturating_add(columns as usize);
        // `with_phys_lines` slices a wrapped ring buffer out of range, so lines are read one by one.
        (first_row..last_row).any(|row| {
            let phys = screen.phys_row(row as i64);
            screen
                .lines_in_phys_range(phys..phys + 1)
                .iter()
                .any(|line| {
                    (first_col..last_col).any(|col| {
                        line.get_cell(col).is_some_and(|cell| {
                            cell.attrs().images().is_some_and(|images| {
                                images
                                    .iter()
                                    .filter(|image| {
                                        skip.is_none_or(|old| image.image_id() != Some(old))
                                    })
                                    .count()
                                    >= KITTY_MAX_STACK_DEPTH
                            })
                        })
                    })
                })
        })
    }

    /// The PTY resize (ioctl TIOCSWINSZ) stays on the `pty.rs` side; this only updates the
    /// emulator's internal model.
    ///
    /// Returns `false` without touching the emulator when the clamped size is unchanged:
    /// wezterm's resize always resets the scroll margins and cursor, so it is not idempotent.
    pub fn resize_with_pixels(
        &mut self,
        cols: u16,
        rows: u16,
        pixel_width: Option<u16>,
        pixel_height: Option<u16>,
    ) -> bool {
        if !self.size_changed(cols, rows, pixel_width, pixel_height) {
            return false;
        }
        self.apply_resize(cols, rows, pixel_width, pixel_height);
        true
    }

    pub fn size_changed(
        &self,
        cols: u16,
        rows: u16,
        pixel_width: Option<u16>,
        pixel_height: Option<u16>,
    ) -> bool {
        let (pw, ph) = clamp_pixel_geometry(cols, rows, pixel_width, pixel_height);
        (cols, rows, pw, ph) != (self.cols, self.rows, self.pixel_width, self.pixel_height)
    }

    fn apply_resize(
        &mut self,
        cols: u16,
        rows: u16,
        pixel_width: Option<u16>,
        pixel_height: Option<u16>,
    ) {
        let (pixel_width, pixel_height) =
            clamp_pixel_geometry(cols, rows, pixel_width, pixel_height);
        let size = TerminalSize {
            rows: rows as usize,
            cols: cols as usize,
            pixel_width: pixel_width as usize,
            pixel_height: pixel_height as usize,
            dpi: 0,
        };
        self.terminal.resize(size);
        if cols != self.cols {
            self.reflow_epoch += 1;
        }
        self.cols = cols;
        self.rows = rows;
        self.pixel_width = pixel_width;
        self.pixel_height = pixel_height;
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    /// Translate and encode a frontend key event into the writer registered at construction
    /// time. While the app's kitty flags are active the session encodes through `kitty_keyboard`;
    /// otherwise wezterm-term does.
    ///
    /// Returns `Ok(false)` when the event carries no mappable key (e.g. a
    /// dead key stroke or a browser-only synthetic event); callers can
    /// treat that as a silent no-op.
    pub fn key_down(&mut self, event: &TerminalKeyEvent) -> Result<bool> {
        let flags = self.kitty_flags();
        if !kitty_keys_active(flags) {
            return self.legacy_key_down(event);
        }
        let bytes = match route(event, flags) {
            Route::Legacy => return self.legacy_key_down(event),
            Route::Text => text_bytes(event),
            Route::Direct(bytes) => Some(bytes.to_vec()),
            Route::Escape => Some(b"\x1b[27u".to_vec()),
            Route::Kitty => encode(event, flags),
        };
        let Some(bytes) = bytes else {
            return Ok(false);
        };
        self.key_sink.send(&bytes)?;
        Ok(true)
    }

    fn legacy_key_down(&mut self, event: &TerminalKeyEvent) -> Result<bool> {
        let Some((key, mods)) = map_event(event) else {
            return Ok(false);
        };
        self.terminal.key_down(key, mods)?;
        Ok(true)
    }

    /// Safe to call on every DOM focus/blur: wezterm emits `CSI I` / `CSI O`
    /// only when the app enabled DECSET 1004, and drops repeats.
    pub fn focus_changed(&mut self, focused: bool) {
        self.terminal.focus_changed(focused);
    }

    /// Read-only access to the underlying wezterm terminal. Useful for tests
    /// and for Phase 2 grid-diffing logic that needs richer access than
    /// [`Self::grid_snapshot`] exposes.
    pub fn terminal(&self) -> &Terminal {
        &self.terminal
    }

    /// Cursor column on the live screen.
    pub fn cursor_col(&self) -> usize {
        self.terminal.cursor_pos().x
    }

    /// Plain text of the live-screen row the cursor sits on. Used by the
    /// aux-shell command tracker at Enter: the displayed line carries what
    /// keystroke mirroring can't see (history recall, tab completion).
    pub fn cursor_line_text(&self) -> String {
        let y = self.terminal.cursor_pos().y.max(0) as usize;
        let screen = self.terminal.screen();
        let start = screen
            .scrollback_rows()
            .saturating_sub(screen.physical_rows);
        let row = start + y;
        let lines = screen.lines_in_phys_range(row..row + 1);
        let Some(line) = lines.first() else {
            return String::new();
        };
        let mut text = String::new();
        for cell in line.visible_cells() {
            text.push_str(cell.str());
        }
        text.trim_end().to_string()
    }

    /// Current scroll position, in lines above the live bottom. `0` means the
    /// viewport is pinned to the live PTY output.
    pub fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    /// Maximum offset reachable right now: how many full extra screens of
    /// history are available above the visible window.
    pub fn max_scroll_offset(&self) -> usize {
        let screen = self.terminal.screen();
        screen
            .scrollback_rows()
            .saturating_sub(screen.physical_rows)
    }

    /// Set the scroll offset directly, clamped to `[0, max_scroll_offset]`.
    pub fn set_scroll_offset(&mut self, offset: usize) {
        let max = self.max_scroll_offset();
        self.scroll_offset = offset.min(max);
    }

    /// Adjust the scroll offset by `delta` lines. Positive = up (more
    /// history); negative = down (toward live bottom). Returns the new
    /// offset after clamping.
    pub fn scroll_by(&mut self, delta: i32) -> usize {
        let max = self.max_scroll_offset();
        let current = self.scroll_offset as i64;
        let next = (current + delta as i64).clamp(0, max as i64);
        self.scroll_offset = next as usize;
        self.scroll_offset
    }

    /// Snap the viewport back to the live bottom.
    pub fn scroll_to_bottom(&mut self) {
        self.scroll_offset = 0;
    }

    pub fn bracketed_paste_enabled(&self) -> bool {
        self.terminal.bracketed_paste_enabled()
    }

    /// True when the underlying terminal is rendering on the alternate
    /// screen (TUI apps like vim, less, claude in fullscreen). Local
    /// scrollback is unavailable there, so wheel events should be
    /// forwarded to the app via [`Self::mouse_wheel`] instead.
    pub fn is_alt_screen_active(&self) -> bool {
        self.terminal.is_alt_screen_active()
    }

    pub fn is_mouse_grabbed(&self) -> bool {
        self.terminal.is_mouse_grabbed()
    }

    /// Forward a mouse button event to wezterm-term. wezterm emits the
    /// encoded mouse report when the running app has enabled a mouse mode
    /// (`?1000h`, `?1002h`, `?1003h`; `?1006h` only selects the SGR
    /// encoding); without an enabled mode this is a no-op. CC's TUI relies
    /// on this to detect clicks on interactive menus / lists; without
    /// forwarding the panel stays inert.
    pub fn mouse_button(
        &mut self,
        button: PrimaryButton,
        kind: PrimaryKind,
        col: u16,
        row: u16,
        mods: MouseMods,
    ) -> Result<()> {
        use wezterm_term::input::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        // The viewport shows history rows, so the app would receive a click on
        // a row it never drew there. Releases still go out: a button pressed at
        // the live bottom must not stay held in the app after a scroll.
        if matches!(kind, PrimaryKind::Press)
            && !self.terminal.is_alt_screen_active()
            && self.scroll_offset > 0
        {
            return Ok(());
        }
        let mut modifiers = KeyModifiers::default();
        if mods.shift {
            modifiers |= KeyModifiers::SHIFT;
        }
        if mods.ctrl {
            modifiers |= KeyModifiers::CTRL;
        }
        if mods.alt {
            modifiers |= KeyModifiers::ALT;
        }
        let wez_button = match button {
            PrimaryButton::Left => MouseButton::Left,
            PrimaryButton::Middle => MouseButton::Middle,
            PrimaryButton::Right => MouseButton::Right,
            PrimaryButton::None => MouseButton::None,
        };
        let wez_kind = match kind {
            PrimaryKind::Press => MouseEventKind::Press,
            PrimaryKind::Release => MouseEventKind::Release,
            PrimaryKind::Move => MouseEventKind::Move,
        };
        self.terminal.mouse_event(MouseEvent {
            kind: wez_kind,
            button: wez_button,
            x: col as usize,
            y: row as i64,
            x_pixel_offset: 0,
            y_pixel_offset: 0,
            modifiers,
        })
    }

    /// Hand a wheel tick to wezterm-term's mouse pipeline. wezterm picks
    /// the encoding based on what the running app requested:
    /// SGR mouse report, X10/UTF-8 mouse report, or — when no mouse mode
    /// is enabled but the alt screen is active — synthetic arrow-key
    /// presses (xterm's "alternateScroll" emulation). When neither
    /// applies it's a no-op.
    ///
    /// `delta_lines` follows the rest of the scroll API: positive = up,
    /// negative = down. `col`/`row` are cell coordinates of the cursor
    /// at the time of the wheel event; many apps ignore them but mouse
    /// reports need them for correctness.
    pub fn mouse_wheel(&mut self, delta_lines: i32, col: u16, row: u16) -> Result<()> {
        use wezterm_term::input::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let count = delta_lines.unsigned_abs() as usize;
        if count == 0 {
            return Ok(());
        }
        let button = if delta_lines > 0 {
            MouseButton::WheelUp(count)
        } else {
            MouseButton::WheelDown(count)
        };
        self.terminal.mouse_event(MouseEvent {
            kind: MouseEventKind::Press,
            button,
            x: col as usize,
            y: row as i64,
            x_pixel_offset: 0,
            y_pixel_offset: 0,
            modifiers: KeyModifiers::default(),
        })
    }

    /// Extract a renderable snapshot of the visible screen. Phase 2 replaces
    /// the ad-hoc "only changed rows" diffing on top of this. For Phase 1
    /// tests, the caller can compare two snapshots directly.
    pub fn grid_snapshot(&mut self) -> GridSnapshot {
        let (cols, total_rows, physical_rows) = {
            let screen = self.terminal.screen();
            (
                screen.physical_cols,
                screen.scrollback_rows(),
                screen.physical_rows,
            )
        };

        // Anchor: when the user is scrolled up and new content pushed
        // additional lines into scrollback, advance the offset by the same
        // amount so the visible content stays put under their eyes.
        if self.scroll_offset > 0 && total_rows > self.last_scrollback_rows {
            let growth = total_rows - self.last_scrollback_rows;
            let max = total_rows.saturating_sub(physical_rows);
            self.scroll_offset = (self.scroll_offset + growth).min(max);
        } else {
            let max = total_rows.saturating_sub(physical_rows);
            if self.scroll_offset > max {
                self.scroll_offset = max;
            }
        }
        self.last_scrollback_rows = total_rows;

        let end = total_rows.saturating_sub(self.scroll_offset);
        let start = end.saturating_sub(physical_rows);
        let screen = self.terminal.screen();
        let viewport_top = screen.phys_to_stable_row_index(start) as i64;
        let visible = screen.lines_in_phys_range(start..end);
        let mut rows: Vec<Vec<CellSnapshot>> = Vec::with_capacity(visible.len());
        let mut images: Vec<Vec<ImageRun>> = Vec::with_capacity(visible.len());
        let mut wrapped: Vec<bool> = Vec::with_capacity(visible.len());
        self.image_registry.prune();
        let mut hex_by_image: HashMap<*const termwiz::image::ImageData, String> = HashMap::new();
        let (cell_w, cell_h) = self.cell_pixels();
        let palette = self.terminal.palette();

        for line in &visible {
            let mut row_cells: Vec<CellSnapshot> = Vec::with_capacity(cols);
            let mut runs: Vec<ImageRun> = Vec::new();
            let mut open_runs = OpenRuns::new();
            let mut placeholders: Vec<PlaceholderCell> = Vec::new();
            for cell in line.visible_cells() {
                let attrs = cell.attrs();
                if let Some(cell_images) = attrs.images() {
                    for image in &cell_images {
                        let data = image.image_data();
                        let hex = hex_by_image.entry(Arc::as_ptr(data)).or_insert_with(|| {
                            self.image_registry.insert(data);
                            hash_to_hex(&data.hash())
                        });
                        push_image_cell_hashed(
                            &mut runs,
                            &mut open_runs,
                            cell.cell_index(),
                            image,
                            hex,
                        );
                    }
                }
                let parsed = parse_cell(cell.str());
                if let Some(parsed) = parsed {
                    placeholders.push(PlaceholderCell {
                        col: cell.cell_index(),
                        parsed,
                        fg: attrs.foreground(),
                        underline: attrs.underline_color(),
                    });
                }
                let is_placeholder = parsed.is_some();
                let snap = CellSnapshot {
                    ch: if is_placeholder {
                        " ".to_owned()
                    } else {
                        cell.str().to_owned()
                    },
                    fg: color_to_rgba(attrs.foreground(), &palette),
                    bg: color_to_rgba(attrs.background(), &palette),
                    bold: attrs.intensity() == termwiz::cell::Intensity::Bold,
                    italic: attrs.italic(),
                    underline: !is_placeholder
                        && attrs.underline() != termwiz::cell::Underline::None,
                    reverse: attrs.reverse(),
                    hyperlink: attrs.hyperlink().map(|h| h.uri().to_owned()),
                    dim: !is_placeholder && attrs.intensity() == termwiz::cell::Intensity::Half,
                    strike: !is_placeholder && attrs.strikethrough(),
                    hidden: !is_placeholder && attrs.invisible(),
                    underline_style: if is_placeholder {
                        None
                    } else {
                        underline_style(attrs.underline())
                    },
                    underline_color: if is_placeholder {
                        None
                    } else {
                        color_to_rgba(attrs.underline_color(), &palette)
                    },
                };
                let screen_end = cell.cell_index() + cell.width().max(1);
                let continuation = (screen_end > row_cells.len() + 1).then(|| CellSnapshot {
                    ch: String::new(),
                    ..snap.clone()
                });
                row_cells.push(snap);
                if let Some(continuation) = continuation {
                    while row_cells.len() < screen_end {
                        row_cells.push(continuation.clone());
                    }
                }
            }
            let virtual_images = &self.virtual_images;
            let tiles = resolve_line(
                &placeholders,
                |id| {
                    virtual_images.get(id).map(|image| {
                        (
                            Arc::clone(&image.data),
                            image.width,
                            image.height,
                            image.columns,
                            image.rows,
                        )
                    })
                },
                cell_w,
                cell_h,
            );
            for tile in tiles {
                let hex = hex_by_image
                    .entry(Arc::as_ptr(&tile.image))
                    .or_insert_with(|| {
                        self.image_registry.insert(&tile.image);
                        hash_to_hex(&tile.image.hash())
                    })
                    .clone();
                runs.push(ImageRun {
                    hash: hex,
                    col: tile.col,
                    span: tile.span,
                    u0: tile.u0,
                    v0: tile.v0,
                    u1: tile.u1,
                    v1: tile.v1,
                    pad_left: tile.pad_left,
                    pad_top: tile.pad_top,
                    pad_right: tile.pad_right,
                    pad_bottom: tile.pad_bottom,
                    z: 0,
                });
            }
            while row_cells.len() < cols {
                row_cells.push(CellSnapshot::default());
            }
            rows.push(row_cells);
            images.push(runs);
            wrapped.push(line.last_cell_was_wrapped());
        }

        let cursor_pos = self.terminal.cursor_pos();
        // The cursor lives at the bottom of the live screen; when the user
        // scrolls back through history its physical row falls outside the
        // window. Hide it instead of rendering a phantom caret on the wrong
        // line.
        let cursor_visible = self.scroll_offset == 0
            && cursor_pos.visibility == termwiz::surface::CursorVisibility::Visible;
        let (shape, blink) = cursor_style(cursor_pos.shape);
        let cursor = CursorSnapshot {
            x: cursor_pos.x,
            y: cursor_pos.y.max(0) as usize,
            visible: cursor_visible,
            shape,
            blink,
        };

        // wezterm seeds its title with "wezterm"; only a title the program set is the program's.
        let raw_title = self.terminal.get_title();
        let title = if raw_title.is_empty() || !self.title_set {
            None
        } else {
            Some(raw_title.to_owned())
        };

        let is_alt_screen = self.terminal.is_alt_screen_active();

        GridSnapshot {
            cols,
            rows,
            cursor,
            title,
            scroll_offset: self.scroll_offset,
            is_alt_screen,
            mouse_tracking: self.terminal.is_mouse_grabbed(),
            wrapped,
            images,
            viewport_top,
            reflow_epoch: self.reflow_epoch,
        }
    }

    pub fn take_clipboard_writes(&mut self) -> ClipboardWrite {
        let Ok(mut inbox) = self.clipboard_inbox.lock() else {
            return ClipboardWrite::default();
        };
        let taken = std::mem::take(&mut *inbox);
        ClipboardWrite {
            text: taken.text,
            dropped: taken.dropped,
        }
    }

    /// The only part of a search that runs under the session lock, so it copies raw text and
    /// leaves case folding and matching to `find_matches`.
    pub fn collect_logical_lines(&self) -> LogicalLines {
        let screen = self.terminal.screen();
        let mut builder = LineBuilder::default();
        screen.for_each_phys_line(|phys, line| {
            builder.push_row(screen.phys_to_stable_row_index(phys) as i64, line);
        });
        LogicalLines {
            lines: builder.finish(),
            alt_screen: self.terminal.is_alt_screen_active(),
            epoch: self.reflow_epoch,
        }
    }

    fn collect_chunk(&self, state: &mut ChunkState, chunk_rows: usize) -> ChunkStep {
        if self.reflow_epoch != state.epoch
            || self.terminal.is_alt_screen_active() != state.alt_screen
        {
            return ChunkStep::EpochChanged;
        }
        let screen = self.terminal.screen();
        let total = screen.scrollback_rows();
        if total == 0 {
            return ChunkStep::Done;
        }
        let oldest = screen.phys_to_stable_row_index(0) as i64;
        let newest = (screen.phys_to_stable_row_index(total - 1) as i64).min(state.last_stable);
        let start_stable = state.next_stable.max(oldest);
        if start_stable > newest {
            return ChunkStep::Done;
        }
        let Some(start) = screen.stable_row_to_phys(start_stable as isize) else {
            return ChunkStep::Done;
        };
        let last = (newest - oldest) as usize;
        let mut end = (start + chunk_rows.max(1)).min(last + 1);
        let mut rows = screen.lines_in_phys_range(start..end);
        while end <= last && rows.last().is_some_and(|row| row.last_cell_was_wrapped()) {
            rows.extend(screen.lines_in_phys_range(end..end + 1));
            end += 1;
        }
        for (offset, line) in rows.iter().enumerate() {
            state
                .builder
                .push_row(screen.phys_to_stable_row_index(start + offset) as i64, line);
        }
        state.next_stable = screen.phys_to_stable_row_index(end) as i64;
        if end > last {
            ChunkStep::Done
        } else {
            ChunkStep::More
        }
    }

    pub fn scroll_to_stable_row(&mut self, stable: i64, epoch: u64) -> ScrollOutcome {
        if self.terminal.is_alt_screen_active() {
            return ScrollOutcome::Unavailable;
        }
        if epoch != self.reflow_epoch {
            return ScrollOutcome::Stale;
        }
        let screen = self.terminal.screen();
        let total = screen.scrollback_rows();
        let physical_rows = screen.physical_rows;
        if total == 0 {
            return ScrollOutcome::Stale;
        }
        let oldest = screen.phys_to_stable_row_index(0) as i64;
        let newest = screen.phys_to_stable_row_index(total - 1) as i64;
        if stable < oldest || stable > newest {
            return ScrollOutcome::Stale;
        }
        let Some(phys) = screen.stable_row_to_phys(stable as isize) else {
            return ScrollOutcome::Stale;
        };
        let end = (phys + physical_rows - physical_rows / 2)
            .max(physical_rows)
            .min(total);
        self.scroll_offset = total - end;
        self.last_scrollback_rows = total;
        ScrollOutcome::Scrolled
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardWrite {
    pub text: Option<String>,
    pub dropped: bool,
}

#[derive(Default)]
struct LogicalLine {
    text: String,
    /// A multi-char cell maps every one of its chars to the cell's column.
    cols: Vec<u16>,
    row_starts: Vec<(i64, usize)>,
    chars: usize,
}

impl LogicalLine {
    fn trim_trailing_blanks(&mut self) {
        let trimmed = self.text.trim_end_matches(' ');
        let kept = trimmed.chars().count();
        self.text.truncate(trimmed.len());
        self.cols.truncate(kept);
        self.chars = kept;
    }
}

#[derive(Default)]
struct LineBuilder {
    lines: Vec<LogicalLine>,
    open: Option<LogicalLine>,
}

impl LineBuilder {
    fn push_row(&mut self, stable_row: i64, line: &termwiz::surface::line::Line) {
        let current = self.open.get_or_insert_with(LogicalLine::default);
        current.row_starts.push((stable_row, current.chars));
        for cell in line.visible_cells() {
            let col = cell.cell_index().min(u16::MAX as usize) as u16;
            for ch in cell.str().chars() {
                current.text.push(ch);
                current.cols.push(col);
            }
        }
        current.chars = current.cols.len();
        if !line.last_cell_was_wrapped() {
            self.close_open();
        }
    }

    fn close_open(&mut self) {
        let Some(mut done) = self.open.take() else {
            return;
        };
        done.trim_trailing_blanks();
        if !done.text.is_empty() {
            self.lines.push(done);
        }
    }

    fn finish(mut self) -> Vec<LogicalLine> {
        self.close_open();
        self.lines
    }
}

struct ChunkState {
    epoch: u64,
    alt_screen: bool,
    next_stable: i64,
    last_stable: i64,
    builder: LineBuilder,
}

enum ChunkStep {
    More,
    Done,
    EpochChanged,
}

const SEARCH_CHUNK_ROWS: usize = 500;
const SEARCH_MAX_RESTARTS: usize = 2;

/// Copies the scrollback in chunks of rows, locking the session once per chunk, so a search
/// over a full ring never holds the lock long enough to stall the PTY reader. `between` runs
/// with the lock released after each chunk.
pub fn collect_logical_lines_chunked(
    session: &Mutex<TerminalSession>,
    chunk_rows: usize,
    between: &mut dyn FnMut(usize),
) -> Result<LogicalLines, String> {
    for _ in 0..=SEARCH_MAX_RESTARTS {
        let (epoch, alt_screen, first, last) = {
            let guard = session.lock().map_err(|e| e.to_string())?;
            let screen = guard.terminal.screen();
            let total = screen.scrollback_rows();
            if total == 0 {
                return Ok(guard.collect_logical_lines());
            }
            (
                guard.reflow_epoch,
                guard.terminal.is_alt_screen_active(),
                screen.phys_to_stable_row_index(0) as i64,
                screen.phys_to_stable_row_index(total - 1) as i64,
            )
        };
        let mut state = ChunkState {
            epoch,
            alt_screen,
            next_stable: first,
            last_stable: last,
            builder: LineBuilder::default(),
        };
        let mut chunks = 0;
        let step = loop {
            let step = session
                .lock()
                .map_err(|e| e.to_string())?
                .collect_chunk(&mut state, chunk_rows);
            chunks += 1;
            match step {
                ChunkStep::More => between(chunks),
                other => break other,
            }
        };
        if matches!(step, ChunkStep::Done) {
            return Ok(LogicalLines {
                lines: state.builder.finish(),
                alt_screen,
                epoch,
            });
        }
    }
    Ok(session
        .lock()
        .map_err(|e| e.to_string())?
        .collect_logical_lines())
}

pub fn collect_logical_lines_in_chunks(
    session: &Mutex<TerminalSession>,
) -> Result<LogicalLines, String> {
    collect_logical_lines_chunked(session, SEARCH_CHUNK_ROWS, &mut |_| {})
}

pub struct LogicalLines {
    lines: Vec<LogicalLine>,
    pub alt_screen: bool,
    pub epoch: u64,
}

impl LogicalLines {
    pub fn texts(&self) -> Vec<String> {
        self.lines.iter().map(|line| line.text.clone()).collect()
    }

    /// One entry per logical line that contains the query, however many times: the stable row
    /// the line starts on and its whole text.
    pub fn lines_containing(&self, query: &str, case_sensitive: bool) -> Vec<(i64, &str)> {
        let needle: String = if case_sensitive {
            query.to_owned()
        } else {
            query.chars().map(fold_char).collect()
        };
        self.lines
            .iter()
            .filter(|line| {
                if case_sensitive {
                    line.text.contains(&needle)
                } else {
                    line.text
                        .chars()
                        .map(fold_char)
                        .collect::<String>()
                        .contains(&needle)
                }
            })
            .map(|line| {
                let row = line.row_starts.first().map_or(0, |(row, _)| *row);
                (row, line.text.as_str())
            })
            .collect()
    }
}

fn fold_char(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(single), None) => single,
        _ => c,
    }
}

/// Takes no session so the session lock is never held while matching.
pub fn find_matches(lines: &LogicalLines, query: &str, case_sensitive: bool) -> SearchResult {
    let mut result = SearchResult {
        matches: Vec::new(),
        truncated: false,
        alt_screen: lines.alt_screen,
        epoch: lines.epoch,
    };
    let query_chars = query.chars().count();
    if query_chars == 0 || query_chars > SEARCH_MAX_QUERY_CHARS {
        return result;
    }
    let needle: String = if case_sensitive {
        query.to_owned()
    } else {
        query.chars().map(fold_char).collect()
    };

    for line in &lines.lines {
        let folded: Option<String> =
            (!case_sensitive).then(|| line.text.chars().map(fold_char).collect());
        let haystack = folded.as_deref().unwrap_or(&line.text);
        let mut search_from = 0;
        let mut cursor_byte = 0;
        let mut cursor_char = 0;
        while let Some(offset) = haystack[search_from..].find(&needle) {
            let byte = search_from + offset;
            cursor_char += haystack[cursor_byte..byte].chars().count();
            cursor_byte = byte;
            if result.matches.len() >= SEARCH_MAX_MATCHES {
                result.truncated = true;
                return result;
            }
            result.matches.push(SearchMatch {
                segments: segments_for(line, cursor_char, cursor_char + query_chars),
            });
            search_from = byte + needle.len();
        }
    }
    result
}

fn segments_for(line: &LogicalLine, start: usize, end: usize) -> Vec<SearchSegment> {
    let mut segments = Vec::new();
    for (i, &(stable_row, row_start)) in line.row_starts.iter().enumerate() {
        let row_end = line
            .row_starts
            .get(i + 1)
            .map_or(line.chars, |next| next.1)
            .min(line.chars);
        let from = start.max(row_start);
        let to = end.min(row_end);
        if from >= to {
            continue;
        }
        segments.push(SearchSegment {
            stable_row,
            start_col: line.cols[from] as usize,
            end_col: line.cols[to - 1] as usize,
        });
    }
    segments
}

fn push_image_cell(runs: &mut Vec<ImageRun>, col: usize, image: &termwiz::image::ImageCell) {
    let mut open_runs = OpenRuns::new();
    for (index, run) in runs.iter().enumerate() {
        open_runs
            .entry(MergeKey::ending(run))
            .or_default()
            .push(index);
    }
    push_image_cell_hashed(
        runs,
        &mut open_runs,
        col,
        image,
        &hash_to_hex(&image.image_data().hash()),
    );
}

/// What a run needs to match for the next cell's slice to extend it. Floats compare by bits:
/// wezterm hands out slices of one placement with `x` fractions that chain exactly.
#[derive(Hash, PartialEq, Eq)]
struct MergeKey {
    hash: String,
    z: i32,
    end_col: usize,
    u1: u32,
    v0: u32,
    v1: u32,
    pad_left: u16,
    pad_top: u16,
}

// Adding zero turns -0.0 into 0.0 so the key agrees with `==`.
fn bits(value: f32) -> u32 {
    (value + 0.0).to_bits()
}

impl MergeKey {
    fn ending(run: &ImageRun) -> Self {
        Self {
            hash: run.hash.clone(),
            z: run.z,
            end_col: run.col + run.span,
            u1: bits(run.u1),
            v0: bits(run.v0),
            v1: bits(run.v1),
            pad_left: run.pad_left,
            pad_top: run.pad_top,
        }
    }
}

/// Open runs of one row by merge key. A key maps to several runs when images are stacked on the
/// same cells, and each image of a cell takes one of them, so a stack of k images stays O(k).
type OpenRuns = HashMap<MergeKey, Vec<usize>>;

fn push_image_cell_hashed(
    runs: &mut Vec<ImageRun>,
    open_runs: &mut OpenRuns,
    col: usize,
    image: &termwiz::image::ImageCell,
    hash: &str,
) {
    let top_left = image.top_left();
    let bottom_right = image.bottom_right();
    let (u0, v0) = (top_left.x.into_inner(), top_left.y.into_inner());
    let (u1, v1) = (bottom_right.x.into_inner(), bottom_right.y.into_inner());
    let (pad_left, pad_top, pad_right, pad_bottom) = image.padding();
    let z = image.z_index();

    let wanted = MergeKey {
        hash: hash.to_owned(),
        z,
        end_col: col,
        u1: bits(u0),
        v0: bits(v0),
        v1: bits(v1),
        pad_left,
        pad_top,
    };
    let extendable = open_runs.get_mut(&wanted).and_then(Vec::pop);
    let index = match extendable {
        Some(index) => {
            let run = &mut runs[index];
            run.span += 1;
            run.u1 = u1;
            run.pad_right = pad_right;
            run.pad_bottom = pad_bottom;
            index
        }
        None => {
            runs.push(ImageRun {
                hash: hash.to_owned(),
                col,
                span: 1,
                u0,
                v0,
                u1,
                v1,
                pad_left,
                pad_top,
                pad_right,
                pad_bottom,
                z,
            });
            runs.len() - 1
        }
    };
    open_runs
        .entry(MergeKey::ending(&runs[index]))
        .or_default()
        .push(index);
}

fn underline_style(underline: termwiz::cell::Underline) -> Option<UnderlineStyle> {
    use termwiz::cell::Underline;
    match underline {
        Underline::None | Underline::Single => None,
        Underline::Double => Some(UnderlineStyle::Double),
        Underline::Curly => Some(UnderlineStyle::Curly),
        Underline::Dotted => Some(UnderlineStyle::Dotted),
        Underline::Dashed => Some(UnderlineStyle::Dashed),
    }
}

fn cursor_style(shape: termwiz::surface::CursorShape) -> (CursorStyle, bool) {
    use termwiz::surface::CursorShape;
    match shape {
        CursorShape::Default | CursorShape::SteadyBlock => (CursorStyle::Block, false),
        CursorShape::BlinkingBlock => (CursorStyle::Block, true),
        CursorShape::SteadyUnderline => (CursorStyle::Underline, false),
        CursorShape::BlinkingUnderline => (CursorStyle::Underline, true),
        CursorShape::SteadyBar => (CursorStyle::Bar, false),
        CursorShape::BlinkingBar => (CursorStyle::Bar, true),
    }
}

fn color_to_rgba(color: termwiz::color::ColorAttribute, palette: &ColorPalette) -> Option<[u8; 4]> {
    use termwiz::color::ColorAttribute;
    match color {
        ColorAttribute::Default => None,
        ColorAttribute::TrueColorWithDefaultFallback(srgb)
        | ColorAttribute::TrueColorWithPaletteFallback(srgb, _) => Some(srgb_to_u8(srgb)),
        ColorAttribute::PaletteIndex(idx) => {
            let srgb = palette.colors.0[idx as usize];
            Some(srgb_to_u8(srgb))
        }
    }
}

fn srgb_to_u8(srgb: termwiz::color::SrgbaTuple) -> [u8; 4] {
    let (r, g, b, a) = srgb.to_tuple_rgba();
    [scale(r), scale(g), scale(b), scale(a)]
}

fn scale(f: f32) -> u8 {
    (f.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::types::UnderlineStyle;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    #[derive(Clone, Default)]
    struct CapturedWriter(Arc<Mutex<Vec<u8>>>);

    impl CapturedWriter {
        fn new() -> Self {
            Self::default()
        }
        fn bytes(&self) -> Vec<u8> {
            self.0.lock().unwrap().clone()
        }
        fn clear(&self) {
            self.0.lock().unwrap().clear();
        }
        /// wezterm wraps our writer behind a channel + background thread, so
        /// bytes do not arrive synchronously. Poll for at least one byte with
        /// a generous timeout; return whatever we have when time is up.
        fn drain(&self) -> Vec<u8> {
            let deadline = Instant::now() + Duration::from_millis(500);
            loop {
                let bytes = self.bytes();
                if !bytes.is_empty() {
                    return bytes;
                }
                if Instant::now() >= deadline {
                    return bytes;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    impl Write for CapturedWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn session(cols: u16, rows: u16) -> TerminalSession {
        TerminalSession::new(cols, rows, Box::new(Vec::<u8>::new()))
    }

    fn session_with_writer(cols: u16, rows: u16) -> (TerminalSession, CapturedWriter) {
        let w = CapturedWriter::new();
        let session = TerminalSession::new(cols, rows, Box::new(w.clone()));
        (session, w)
    }

    fn evt(code: &str, key: &str) -> TerminalKeyEvent {
        TerminalKeyEvent {
            code: code.into(),
            key: key.into(),
            text: None,
            ctrl: false,
            shift: false,
            alt: false,
            meta: false,
        }
    }

    fn plain_row(snapshot: &GridSnapshot, row: usize) -> String {
        snapshot.rows[row]
            .iter()
            .map(|c| c.ch.as_str())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn plain_text_lands_on_first_row() {
        let mut s = session(20, 5);
        s.advance_bytes(b"hello world");
        let grid = s.grid_snapshot();
        assert_eq!(plain_row(&grid, 0), "hello world");
        assert_eq!(grid.cursor.x, 11);
        assert_eq!(grid.cursor.y, 0);
    }

    #[test]
    fn newline_moves_cursor_down() {
        let mut s = session(20, 5);
        s.advance_bytes(b"line1\r\nline2");
        let grid = s.grid_snapshot();
        assert_eq!(plain_row(&grid, 0), "line1");
        assert_eq!(plain_row(&grid, 1), "line2");
        assert_eq!(grid.cursor.y, 1);
    }

    #[test]
    fn sgr_red_sets_foreground() {
        let mut s = session(10, 3);
        // ESC[31m = red fg (palette index 1 on default xterm palette = 0xcc5555);
        // "X"; ESC[0m = reset.
        s.advance_bytes(b"\x1b[31mX\x1b[0m");
        let grid = s.grid_snapshot();
        let first = &grid.rows[0][0];
        assert_eq!(first.ch, "X");
        let fg = first.fg.expect("palette index must resolve to an RGBA");
        assert_eq!(&fg[0..3], &[0xcc, 0x55, 0x55], "should be xterm maroon");
    }

    #[test]
    fn truecolor_sgr_is_preserved() {
        let mut s = session(10, 3);
        // 24-bit SGR: ESC[38;2;10;20;30m — fg = #0A141E.
        s.advance_bytes(b"\x1b[38;2;10;20;30mZ\x1b[0m");
        let fg = s.grid_snapshot().rows[0][0]
            .fg
            .expect("truecolor must survive");
        assert_eq!(&fg[0..3], &[10, 20, 30]);
    }

    #[test]
    fn clear_screen_wipes_rows() {
        let mut s = session(10, 3);
        s.advance_bytes(b"dirty line");
        assert_eq!(plain_row(&s.grid_snapshot(), 0), "dirty line");
        // ESC[2J clears entire screen; ESC[H homes cursor.
        s.advance_bytes(b"\x1b[2J\x1b[H");
        let grid = s.grid_snapshot();
        assert_eq!(plain_row(&grid, 0), "");
        assert_eq!(grid.cursor.x, 0);
        assert_eq!(grid.cursor.y, 0);
    }

    #[test]
    fn osc_8_hyperlink_is_captured() {
        let mut s = session(40, 3);
        // OSC 8 ; ; URL ST  "text"  OSC 8 ; ; ST
        s.advance_bytes(b"\x1b]8;;https://example.com\x07link\x1b]8;;\x07");
        let grid = s.grid_snapshot();
        let first = &grid.rows[0][0];
        assert_eq!(first.ch, "l");
        assert_eq!(first.hyperlink.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn resize_updates_dimensions() {
        let mut s = session(80, 24);
        assert_eq!(s.cols(), 80);
        assert_eq!(s.rows(), 24);
        s.resize_with_pixels(120, 40, None, None);
        assert_eq!(s.cols(), 120);
        assert_eq!(s.rows(), 40);
        let grid = s.grid_snapshot();
        assert_eq!(grid.cols, 120);
        assert_eq!(grid.rows.len(), 40);
    }

    #[test]
    fn title_updates_via_osc_sequence() {
        let mut s = session(20, 3);
        // OSC 0 sets icon and window title
        s.advance_bytes(b"\x1b]0;nergal test\x07");
        let grid = s.grid_snapshot();
        assert_eq!(grid.title.as_deref(), Some("nergal test"));
    }

    #[test]
    fn icon_title_wins_until_cleared() {
        let mut s = session(20, 3);
        s.advance_bytes(b"\x1b]1;foo\x07\x1b]2;bar\x07");
        assert_eq!(s.grid_snapshot().title.as_deref(), Some("foo"));

        s.advance_bytes(b"\x1b]0;baz\x07");
        assert_eq!(s.grid_snapshot().title.as_deref(), Some("baz"));

        s.advance_bytes(b"\x1b]1;qux\x07");
        assert_eq!(s.grid_snapshot().title.as_deref(), Some("qux"));
        s.advance_bytes(b"\x1b]1;\x07");
        assert_eq!(s.grid_snapshot().title.as_deref(), Some("baz"));
    }

    #[test]
    fn ctrl_backspace_emits_ctrl_w_for_word_delete() {
        // The map_event layer remaps Ctrl+Backspace to Ctrl+W so it lands
        // on every shell's default `backward-kill-word` binding without
        // requiring user-side shell config. Wezterm's ctrl_mapping('w')
        // yields `\x17` (ETB).
        let (mut s, w) = session_with_writer(80, 24);

        s.key_down(&evt("Backspace", "Backspace")).unwrap();
        let plain = w.drain();
        assert_eq!(plain, b"\x7f", "plain Backspace emits DEL");
        w.clear();

        let mut ctrl_bs = evt("Backspace", "Backspace");
        ctrl_bs.ctrl = true;
        s.key_down(&ctrl_bs).unwrap();
        let with_ctrl = w.drain();
        assert_eq!(with_ctrl, b"\x17", "Ctrl+Backspace remaps to Ctrl+W (ETB)");
    }

    #[test]
    fn shift_enter_matches_plain_enter_by_default() {
        // Default config keeps CSI-u off so shells see standard `\r` for
        // both Enter and Shift+Enter. Applications that want a distinct
        // sequence opt into Kitty (shell-side, via `CSI > 1 u`). This
        // documents the "behave like Ghostty by default" contract.
        let (mut s, w) = session_with_writer(80, 24);

        s.key_down(&evt("Enter", "Enter")).unwrap();
        let plain = w.drain();
        w.clear();

        let mut shift_enter = evt("Enter", "Enter");
        shift_enter.shift = true;
        s.key_down(&shift_enter).unwrap();
        let with_shift = w.drain();

        assert_eq!(plain, with_shift, "default config: Shift+Enter == Enter");
    }

    #[test]
    fn plain_printable_is_written_verbatim() {
        let (mut s, w) = session_with_writer(80, 24);
        s.key_down(&evt("KeyA", "a")).unwrap();
        assert_eq!(w.drain(), b"a");
    }

    #[test]
    fn alt_letter_emits_escape_prefixed_sequence() {
        let (mut s, w) = session_with_writer(80, 24);
        let mut alt_a = evt("KeyA", "a");
        alt_a.alt = true;
        s.key_down(&alt_a).unwrap();
        let bytes = w.drain();
        // Alt+letter must not encode to bare "a" — historically ESC-prefixed
        // in xterm, CSI-u in Kitty mode; either way it is not `b"a"`.
        assert_ne!(bytes, b"a");
        assert!(!bytes.is_empty());
    }

    #[test]
    fn scroll_offset_clamped_when_no_history_available() {
        let mut s = session(20, 5);
        s.advance_bytes(b"hello");
        // Nothing has been pushed into scrollback; max offset should be 0
        // and any scroll request must clamp.
        assert_eq!(s.scroll_by(10), 0);
        assert_eq!(s.scroll_offset(), 0);
        let grid = s.grid_snapshot();
        assert_eq!(grid.scroll_offset, 0);
        assert!(grid.cursor.visible, "no scroll → cursor visible");
    }

    #[test]
    fn scroll_back_reveals_history_pushed_off_top() {
        // Build a session with 3 visible rows, fill it past capacity so the
        // earliest lines move into scrollback, then verify scroll_by exposes
        // them.
        let mut s = session(20, 3);
        for n in 0..6u8 {
            s.advance_bytes(format!("line{n}\r\n").as_bytes());
        }
        // After 6 lines + cursor newline, the 3 latest lines fill the
        // visible area. Bottom-pinned snapshot should not contain "line0".
        let live = s.grid_snapshot();
        let live_text: String = live
            .rows
            .iter()
            .map(|r| plain_text(r))
            .collect::<Vec<_>>()
            .join("|");
        assert!(
            !live_text.contains("line0"),
            "live view excludes scrollback"
        );

        // Now scroll back enough to expose line0.
        s.scroll_by(10);
        assert!(s.scroll_offset() > 0, "scroll up should leave bottom");
        let history = s.grid_snapshot();
        let history_text: String = history
            .rows
            .iter()
            .map(|r| plain_text(r))
            .collect::<Vec<_>>()
            .join("|");
        assert!(
            history_text.contains("line0"),
            "scrolled view should reveal line0; got '{history_text}'"
        );
        assert!(
            !history.cursor.visible,
            "cursor must be hidden while scrolled back"
        );
        assert!(history.scroll_offset > 0);
    }

    #[test]
    fn anchor_keeps_view_stable_when_new_lines_arrive() {
        // While the user is reading history, new PTY output must not yank
        // the visible content out from under them.
        let mut s = session(20, 3);
        for n in 0..6u8 {
            s.advance_bytes(format!("line{n}\r\n").as_bytes());
        }
        s.scroll_by(2);
        let before = s.grid_snapshot();
        let before_text = plain_text(&before.rows[0]);

        // Simulate new output landing while the user is scrolled up.
        s.advance_bytes(b"newone\r\nnewtwo\r\n");
        let after = s.grid_snapshot();
        let after_text = plain_text(&after.rows[0]);

        assert_eq!(
            before_text, after_text,
            "anchor: scrolled view should remain pinned to the same row"
        );
    }

    #[test]
    fn scroll_to_bottom_resets_offset() {
        let mut s = session(20, 3);
        for n in 0..6u8 {
            s.advance_bytes(format!("line{n}\r\n").as_bytes());
        }
        s.scroll_by(5);
        assert!(s.scroll_offset() > 0);
        s.scroll_to_bottom();
        assert_eq!(s.scroll_offset(), 0);
        let grid = s.grid_snapshot();
        assert!(grid.cursor.visible, "back at bottom → cursor visible again");
    }

    fn answer_to(seq: &[u8]) -> Vec<u8> {
        let (mut s, w) = session_with_writer(80, 24);
        s.advance_bytes(seq);
        w.drain()
    }

    #[test]
    fn kitty_keyboard_query_is_answered_by_default() {
        assert_eq!(answer_to(b"\x1b[?u"), b"\x1b[?0u");
    }

    #[test]
    fn kitty_flags_push_makes_ctrl_enter_distinct() {
        let (mut s, w) = session_with_writer(80, 24);
        s.advance_bytes(b"\x1b[>1u");
        let mut ctrl_enter = evt("Enter", "Enter");
        ctrl_enter.ctrl = true;
        s.key_down(&ctrl_enter).unwrap();
        assert_eq!(w.drain(), b"\x1b[13;5u");
    }

    #[test]
    fn modify_other_keys_distinguishes_ctrl_enter() {
        let (mut s, w) = session_with_writer(80, 24);
        s.advance_bytes(b"\x1b[>4;2m");
        let mut ctrl_enter = evt("Enter", "Enter");
        ctrl_enter.ctrl = true;
        s.key_down(&ctrl_enter).unwrap();
        assert_eq!(w.drain(), b"\x1b[27;5;13~");
    }

    #[test]
    fn default_mode_keeps_ctrl_enter_legacy_until_modify_other_keys() {
        let (mut s, w) = session_with_writer(80, 24);
        let mut ctrl_enter = evt("Enter", "Enter");
        ctrl_enter.ctrl = true;
        s.key_down(&ctrl_enter).unwrap();
        assert_eq!(w.drain(), b"\r");
    }

    #[test]
    fn primary_device_attributes_are_answered() {
        assert_eq!(answer_to(b"\x1b[c"), b"\x1b[?65;4;6;18;22c");
    }

    #[test]
    fn xtversion_reports_nergal() {
        let expected = format!("\x1bP>|nergal {}\x1b\\", env!("CARGO_PKG_VERSION"));
        assert_eq!(answer_to(b"\x1b[>q"), expected.as_bytes());
    }

    #[test]
    fn background_color_query_reports_the_backend_palette() {
        let answer = String::from_utf8(answer_to(b"\x1b]11;?\x1b\\")).unwrap();
        assert!(answer.starts_with("\x1b]11;rgb:"), "{answer:?}");
    }

    #[test]
    fn synchronized_output_query_reports_recognized_but_reset() {
        assert_eq!(answer_to(b"\x1b[?2026$p"), b"\x1b[?2026;2$y");
    }

    #[test]
    fn focus_change_is_reported_only_after_decset_1004() {
        let (mut s, w) = session_with_writer(80, 24);
        s.focus_changed(false);
        s.focus_changed(true);
        std::thread::sleep(Duration::from_millis(50));
        assert!(w.bytes().is_empty(), "no report without DECSET 1004");

        s.advance_bytes(b"\x1b[?1004h");
        s.focus_changed(false);
        assert_eq!(w.drain(), b"\x1b[O");
        w.clear();
        s.focus_changed(true);
        assert_eq!(w.drain(), b"\x1b[I");
    }

    #[test]
    fn repeated_focus_state_is_not_reported_twice() {
        let (mut s, w) = session_with_writer(80, 24);
        s.advance_bytes(b"\x1b[?1004h");
        s.focus_changed(false);
        s.focus_changed(false);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(w.drain(), b"\x1b[O");
    }

    #[test]
    fn right_and_middle_buttons_report_press_and_release() {
        for (button, code) in [(PrimaryButton::Right, 2), (PrimaryButton::Middle, 1)] {
            let (mut s, w) = session_with_writer(80, 24);
            s.advance_bytes(b"\x1b[?1000h\x1b[?1006h");
            s.mouse_button(button, PrimaryKind::Press, 4, 2, MouseMods::default())
                .unwrap();
            s.mouse_button(button, PrimaryKind::Release, 4, 2, MouseMods::default())
                .unwrap();
            std::thread::sleep(Duration::from_millis(50));
            let expected = format!("\x1b[<{code};5;3M\x1b[<{code};5;3m");
            assert_eq!(w.drain(), expected.as_bytes(), "{button:?}");
        }
    }

    fn row_cells(s: &mut TerminalSession) -> Vec<CellSnapshot> {
        s.grid_snapshot().rows.remove(0)
    }

    #[test]
    fn a_default_cell_serializes_without_any_attribute_key() {
        let mut s = session(10, 2);
        s.advance_bytes(b"hello");
        let json = serde_json::to_value(&row_cells(&mut s)[0]).unwrap();
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "bg",
                "bold",
                "ch",
                "fg",
                "hyperlink",
                "italic",
                "reverse",
                "underline"
            ]
        );
    }

    #[test]
    fn dim_strike_and_hidden_set_their_flags_and_reset_clears_them() {
        let mut s = session(10, 2);
        s.advance_bytes(b"\x1b[2mA\x1b[0m\x1b[9mB\x1b[0m\x1b[8mC\x1b[0mD");
        let cells = row_cells(&mut s);
        let flags: Vec<(bool, bool, bool)> = cells[..4]
            .iter()
            .map(|c| (c.dim, c.strike, c.hidden))
            .collect();
        assert_eq!(
            flags,
            [
                (true, false, false),
                (false, true, false),
                (false, false, true),
                (false, false, false)
            ]
        );
    }

    #[test]
    fn underline_styles_map_to_the_enum_and_single_has_none() {
        let mut s = session(10, 2);
        s.advance_bytes(
            b"\x1b[4mA\x1b[0m\x1b[4:2mB\x1b[0m\x1b[4:3mC\x1b[0m\x1b[4:4mD\x1b[0m\x1b[4:5mE\x1b[0m\x1b[21mF\x1b[0m",
        );
        let cells = row_cells(&mut s);
        let got: Vec<(bool, Option<UnderlineStyle>)> = cells[..6]
            .iter()
            .map(|c| (c.underline, c.underline_style))
            .collect();
        assert_eq!(
            got,
            [
                (true, None),
                (true, Some(UnderlineStyle::Double)),
                (true, Some(UnderlineStyle::Curly)),
                (true, Some(UnderlineStyle::Dotted)),
                (true, Some(UnderlineStyle::Dashed)),
                (true, Some(UnderlineStyle::Double)),
            ]
        );
    }

    #[test]
    fn sgr_58_sets_the_underline_color_and_sgr_59_clears_it() {
        let mut s = session(10, 2);
        s.advance_bytes(b"\x1b[4;58;2;255;0;0mA\x1b[59mB");
        let cells = row_cells(&mut s);
        assert_eq!(cells[0].underline_color, Some([255, 0, 0, 255]));
        assert_eq!(cells[1].underline_color, None);
    }

    #[test]
    fn a_palette_indexed_underline_color_resolves_through_the_palette() {
        let mut s = session(10, 2);
        s.advance_bytes(b"\x1b[4;58;5;1mA");
        assert_eq!(
            row_cells(&mut s)[0].underline_color,
            Some([204, 85, 85, 255])
        );
    }

    #[test]
    fn bold_and_dim_exclude_each_other_and_the_last_one_wins() {
        let mut s = session(10, 2);
        s.advance_bytes(b"\x1b[1;2mA\x1b[0m\x1b[2;1mB");
        let cells = row_cells(&mut s);
        assert_eq!((cells[0].dim, cells[0].bold), (true, false));
        assert_eq!((cells[1].dim, cells[1].bold), (false, true));
    }

    #[test]
    fn decscusr_maps_all_seven_values_to_a_style_and_a_blink_flag() {
        let mut s = session(10, 2);
        let mut got = Vec::new();
        for n in 0..=6 {
            s.advance_bytes(format!("\x1b[{n} q").as_bytes());
            let cursor = s.grid_snapshot().cursor;
            got.push((cursor.shape, cursor.blink));
        }
        assert_eq!(
            got,
            [
                (CursorStyle::Block, false),
                (CursorStyle::Block, true),
                (CursorStyle::Block, false),
                (CursorStyle::Underline, true),
                (CursorStyle::Underline, false),
                (CursorStyle::Bar, true),
                (CursorStyle::Bar, false),
            ]
        );
    }

    #[test]
    fn a_session_that_never_sent_decscusr_has_a_steady_block() {
        let mut s = session(10, 2);
        let cursor = s.grid_snapshot().cursor;
        assert_eq!((cursor.shape, cursor.blink), (CursorStyle::Block, false));
    }

    fn plain_text(row: &[CellSnapshot]) -> String {
        row.iter()
            .map(|c| c.ch.as_str())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }
}

#[cfg(test)]
#[path = "session_compat_tests.rs"]
mod compat_tests;

#[cfg(test)]
#[path = "mouse_tracking_tests.rs"]
mod mouse_tracking_tests;

#[cfg(test)]
#[path = "mouse_scroll_gate_tests.rs"]
mod mouse_scroll_gate_tests;

#[cfg(test)]
#[path = "image_runs_tests.rs"]
mod image_runs_tests;

#[cfg(test)]
#[path = "session_status_tests.rs"]
mod status_tests;

#[cfg(test)]
#[path = "session_query_seen_tests.rs"]
mod session_query_seen_tests;

#[cfg(test)]
#[path = "session_kitty_tests.rs"]
mod kitty_tests;

#[cfg(test)]
#[path = "session_placeholder_tests.rs"]
mod placeholder_tests;

#[cfg(test)]
#[path = "session_apc_guard_tests.rs"]
mod apc_guard_session_tests;

#[cfg(test)]
#[path = "session_kitty_replace_tests.rs"]
mod kitty_replace_tests;

#[cfg(test)]
#[path = "session_links_tests.rs"]
mod links_tests;

#[cfg(test)]
#[path = "session_clipboard_tests.rs"]
mod clipboard_tests;

#[cfg(test)]
#[path = "session_search_tests.rs"]
mod search_tests;

#[cfg(test)]
#[path = "session_search_spike_tests.rs"]
mod search_spike_tests;

#[cfg(test)]
#[path = "session_search_chunk_tests.rs"]
mod search_chunk_tests;

#[cfg(test)]
#[path = "session_kitty_keyboard_tests.rs"]
mod kitty_keyboard_tests;

#[cfg(test)]
#[path = "session_kitty_push_tests.rs"]
mod kitty_push_tests;

#[cfg(test)]
#[path = "kitty_keyboard_review_tests.rs"]
mod kitty_keyboard_review_tests;

#[cfg(test)]
#[path = "session_search_alt_chunk_tests.rs"]
mod search_alt_chunk_tests;

#[cfg(test)]
#[path = "session_review_tests.rs"]
mod review_tests;
