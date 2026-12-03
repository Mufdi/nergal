//! Typed allowlist between the PTY parser and the emulator for kitty graphics.
//!
//! wezterm's own kitty handling reads files, deletes under `/tmp`, trusts sizes and divides by
//! zero, so only the actions below reach it. The gate sees the actions the emulator would have
//! performed, so there is no byte-level parsing difference to exploit.

use std::collections::{HashMap, HashSet};

use base64::Engine;
use base64::engine::{GeneralPurpose, GeneralPurposeConfig};
use termwiz::escape::apc::{
    KittyImage, KittyImageCompression, KittyImageData, KittyImageDelete, KittyImageFormat,
    KittyImagePlacement, KittyImageTransmit, KittyImageVerbosity,
};
use termwiz::escape::{Action, Esc, EscCode};

use super::kitty_apc::KittyKeys;
use super::kitty_virtual::{VirtualOp, VirtualPixels};

// Same decode rules as the emulator, otherwise a payload it accepts could be rejected here.
const EMULATOR_BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true),
);

const MIN_CHARGE: u64 = 4096;
const DISABLE_ENV: &str = "NERGAL_DISABLE_KITTY";
const QUERY_ENV: &str = "NERGAL_KITTY_QUERY";
// A PNG transfer declares no size, so this bounds what it can collect.
const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
const MAX_VIRTUAL_SPAN: u32 = 297;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateLimits {
    pub max_side: u32,
    pub max_bytes: u64,
    pub max_cells: u64,
    pub max_transmissions: u32,
    pub max_placements: u32,
    pub max_deletes: u32,
    pub max_virtual_bytes: u64,
    pub max_virtual_images: u32,
}

impl Default for GateLimits {
    fn default() -> Self {
        Self {
            max_side: 4096,
            max_bytes: 256 * 1024 * 1024,
            max_cells: 131_072,
            max_transmissions: 4096,
            max_placements: 1024,
            max_deletes: 4096,
            max_virtual_bytes: 256 * 1024 * 1024,
            max_virtual_images: 1024,
        }
    }
}

/// Terminal size in cells and the pixel size of one cell, which a placement without `c` and `r`
/// needs to turn an image size into a footprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateGeometry {
    pub cols: usize,
    pub rows: usize,
    pub cell_width: u32,
    pub cell_height: u32,
}

#[derive(Debug)]
pub enum GateItem {
    Emulator(Action),
    Virtual(VirtualOp),
    Reply(Vec<u8>),
}

#[derive(Debug, Default, Clone, Copy)]
struct Totals {
    bytes: u64,
    cells: u64,
    transmissions: u32,
    placements: u32,
    deletes: u32,
}

#[derive(Debug, Default, Clone, Copy)]
struct Charge {
    bytes: u64,
    cells: u64,
    transmissions: u32,
    placements: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceKey {
    pub alt_screen: bool,
    pub stable_row: isize,
    pub col: usize,
    pub columns: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordState {
    Fresh,
    Placed(PlaceKey),
    Unanchored,
}

struct GateRecord {
    charge: Charge,
    state: RecordState,
}

const FIRST_GATE_ID: u32 = u32::MAX - 1;

enum Destination {
    Emulator {
        placement: Option<KittyImagePlacement>,
        expected_len: usize,
    },
    Virtual {
        png: bool,
        expected_len: Option<usize>,
        footprint: Option<(u32, u32)>,
    },
}

struct Transfer {
    transmit: KittyImageTransmit,
    destination: Destination,
    collected: Vec<u8>,
    charge: Charge,
}

impl Transfer {
    fn remaining(&self) -> usize {
        let limit = match &self.destination {
            Destination::Emulator { expected_len, .. } => *expected_len,
            Destination::Virtual { expected_len, .. } => expected_len.unwrap_or(MAX_PNG_BYTES),
        };
        limit.saturating_sub(self.collected.len())
    }
}

struct Header {
    expected_len: usize,
    charge: Charge,
}

struct VirtualHead {
    png: bool,
    expected_len: Option<usize>,
    footprint: Option<(u32, u32)>,
}

/// Image id to charged bytes. It mirrors the session's virtual store, which only this gate feeds.
#[derive(Default)]
struct VirtualLedger {
    charged: HashMap<u32, u64>,
    live_bytes: u64,
    over_budget_logged: bool,
}

impl VirtualLedger {
    fn admit(&mut self, image_id: u32, charge: u64, limits: &GateLimits) -> Option<()> {
        let held = self.charged.get(&image_id).copied();
        let others = self.live_bytes - held.unwrap_or(0);
        let count = self.charged.len() + usize::from(held.is_none());
        if others.saturating_add(charge) > limits.max_virtual_bytes
            || count > limits.max_virtual_images as usize
        {
            if !self.over_budget_logged {
                self.over_budget_logged = true;
                tracing::warn!(
                    live_bytes = self.live_bytes,
                    images = self.charged.len(),
                    "kitty virtual image budget reached; the new image is dropped until older ones are deleted"
                );
            }
            return None;
        }
        self.live_bytes = others + charge;
        self.charged.insert(image_id, charge);
        self.over_budget_logged = false;
        Some(())
    }

    fn remove(&mut self, image_id: u32) -> bool {
        match self.charged.remove(&image_id) {
            Some(charge) => {
                self.live_bytes -= charge;
                true
            }
            None => false,
        }
    }

    fn clear(&mut self) {
        self.charged.clear();
        self.live_bytes = 0;
    }
}

pub struct KittyGate {
    limits: GateLimits,
    disabled: bool,
    answer_queries: bool,
    totals: Totals,
    capped: bool,
    notice_pending: bool,
    transfer: Option<Transfer>,
    swallow_terminator: bool,
    emulator_touched: bool,
    ledger: VirtualLedger,
    records: HashMap<u32, GateRecord>,
    program_ids: HashSet<u32>,
    next_gate_id: u32,
}

impl Default for KittyGate {
    fn default() -> Self {
        Self::with_limits(GateLimits::default())
    }
}

/// The two kitty switches, read with one rule so the gate and the PTY environment agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KittySwitches {
    pub disabled: bool,
    pub answer_queries: bool,
}

impl KittySwitches {
    pub fn from_values(disabled: Option<&str>, query: Option<&str>) -> Self {
        Self {
            disabled: disabled == Some("1"),
            answer_queries: query != Some("0"),
        }
    }

    pub fn from_env() -> Self {
        Self::from_values(
            std::env::var(DISABLE_ENV).ok().as_deref(),
            std::env::var(QUERY_ENV).ok().as_deref(),
        )
    }

    /// Claude Code accepts kitty graphics only from terminals it names itself, so Nergal has to
    /// tell it. `NERGAL_KITTY_QUERY=0` is the user's opt-out from programs choosing kitty, so it
    /// withholds the variable too, even though the gate would still draw.
    pub fn forces_claude_images(self) -> bool {
        !self.disabled && self.answer_queries
    }
}

impl KittyGate {
    pub fn with_limits(limits: GateLimits) -> Self {
        let switches = KittySwitches::from_env();
        Self::with_switches(limits, switches.disabled, switches.answer_queries)
    }

    pub fn with_limits_and_switch(limits: GateLimits, disabled: bool) -> Self {
        Self::with_switches(limits, disabled, true)
    }

    pub fn with_switches(limits: GateLimits, disabled: bool, answer_queries: bool) -> Self {
        Self {
            limits,
            disabled,
            answer_queries,
            totals: Totals::default(),
            capped: false,
            notice_pending: false,
            transfer: None,
            swallow_terminator: false,
            emulator_touched: false,
            ledger: VirtualLedger::default(),
            records: HashMap::new(),
            program_ids: HashSet::new(),
            next_gate_id: FIRST_GATE_ID,
        }
    }

    pub fn set_limits(&mut self, limits: GateLimits) {
        self.limits = limits;
    }

    pub fn set_answer_queries(&mut self, answer: bool) {
        self.answer_queries = answer;
    }

    pub fn take_capped_notice(&mut self) -> bool {
        std::mem::take(&mut self.notice_pending)
    }

    pub fn passes_plain_batches(&self) -> bool {
        !self.swallow_terminator
    }

    #[cfg(test)]
    pub(crate) fn has_open_transfer(&self) -> bool {
        self.transfer.is_some()
    }

    pub fn is_fresh(&self, image_id: u32) -> bool {
        self.records
            .get(&image_id)
            .is_some_and(|record| record.state == RecordState::Fresh)
    }

    pub fn find_anchor(&self, key: &PlaceKey) -> Option<u32> {
        self.records
            .iter()
            .find(|(_, record)| record.state == RecordState::Placed(*key))
            .map(|(id, _)| *id)
    }

    pub fn record_place(&mut self, fresh: u32, key: PlaceKey) {
        if !self.records.contains_key(&fresh) {
            return;
        }
        for record in self.records.values_mut() {
            if record.state == RecordState::Placed(key) {
                record.state = RecordState::Unanchored;
            }
        }
        if let Some(record) = self.records.get_mut(&fresh) {
            record.state = RecordState::Placed(key);
        }
    }

    /// The refund happens at apply time, after the stack check passed, because only then does the
    /// emulator really drop the old image.
    pub fn settle_replacement(&mut self, old: u32, fresh: u32) {
        let Some(fresh_record) = self.records.remove(&fresh) else {
            return;
        };
        let Some(old_record) = self.records.get_mut(&old) else {
            return;
        };
        let refund = std::mem::replace(&mut old_record.charge, fresh_record.charge);
        let totals = &mut self.totals;
        totals.bytes = totals.bytes.saturating_sub(refund.bytes);
        totals.cells = totals.cells.saturating_sub(refund.cells);
        totals.transmissions = totals.transmissions.saturating_sub(refund.transmissions);
        totals.placements = totals.placements.saturating_sub(refund.placements);
    }

    fn assign_gate_id(&mut self) -> Option<u32> {
        while self.next_gate_id != 0 {
            let id = self.next_gate_id;
            self.next_gate_id -= 1;
            if !self.records.contains_key(&id) && !self.program_ids.contains(&id) {
                return Some(id);
            }
        }
        None
    }

    pub fn virtual_live_bytes(&self) -> u64 {
        self.ledger.live_bytes
    }

    /// The FRI-613 entry point: no keys, so no virtual images and no replies, and deletes are
    /// forwarded without the emulator-touched rule that only the keyed path applies.
    pub fn admit(&mut self, actions: Vec<Action>, cols: usize, rows: usize) -> Vec<Action> {
        let keyed = actions
            .into_iter()
            .map(|action| (action, KittyKeys::default()))
            .collect();
        let geometry = GateGeometry {
            cols,
            rows,
            cell_width: 1,
            cell_height: 1,
        };
        self.run(keyed, geometry, DeleteRule::Always)
            .into_iter()
            .filter_map(|item| match item {
                GateItem::Emulator(action) => Some(action),
                GateItem::Virtual(_) | GateItem::Reply(_) => None,
            })
            .collect()
    }

    pub fn admit_keyed(
        &mut self,
        actions: Vec<(Action, KittyKeys)>,
        geometry: GateGeometry,
    ) -> Vec<GateItem> {
        self.run(actions, geometry, DeleteRule::OnlyWhenEmulatorHoldsImages)
    }

    fn run(
        &mut self,
        actions: Vec<(Action, KittyKeys)>,
        geometry: GateGeometry,
        rule: DeleteRule,
    ) -> Vec<GateItem> {
        let mut items = Vec::with_capacity(actions.len());
        for (action, keys) in actions {
            match action {
                Action::KittyImage(image) => {
                    let before = items.len();
                    self.admit_kitty(*image, keys, geometry, rule, &mut items);
                    self.swallow_terminator = !items[before..]
                        .iter()
                        .any(|item| matches!(item, GateItem::Emulator(_)));
                }
                // The parser emits the `ESC \` that ends an APC as a separate action. When the
                // kitty action before it produced nothing for the emulator, it would be a stray
                // terminator.
                Action::Esc(Esc::Code(EscCode::StringTerminator)) if self.swallow_terminator => {
                    self.swallow_terminator = false;
                }
                other => {
                    self.swallow_terminator = false;
                    items.push(GateItem::Emulator(other));
                }
            }
        }
        items
    }

    fn admit_kitty(
        &mut self,
        image: KittyImage,
        keys: KittyKeys,
        geometry: GateGeometry,
        rule: DeleteRule,
        out: &mut Vec<GateItem>,
    ) {
        if self.disabled {
            return;
        }
        if let Some(transfer) = self.transfer.take()
            && let Some((chunk, more)) = continuation(&image)
        {
            self.continue_transfer(transfer, chunk, more, geometry, out);
            return;
        }
        self.judge(image, keys, geometry, rule, out);
    }

    fn judge(
        &mut self,
        image: KittyImage,
        keys: KittyKeys,
        geometry: GateGeometry,
        rule: DeleteRule,
        out: &mut Vec<GateItem>,
    ) {
        if let Some(named) = named_image_id(&image) {
            self.records.remove(&named);
        }
        match image {
            KittyImage::Delete { what, .. } => self.judge_delete(what, rule, out),
            KittyImage::Display {
                image_id,
                image_number,
                placement,
                ..
            } => {
                if image_id.is_none_or(|id| id < 1) || image_number.is_some() {
                    return;
                }
                if keys.unicode_placeholder {
                    self.judge_virtual_place(image_id, &placement, out);
                    return;
                }
                let Some(cells) = placement_cells(&placement, geometry.cols, geometry.rows) else {
                    return;
                };
                let charge = Charge {
                    cells,
                    placements: 1,
                    ..Charge::default()
                };
                if self.try_charge(charge).is_none() {
                    return;
                }
                self.emulator_touched = true;
                if let Some(id) = image_id {
                    self.program_ids.insert(id);
                }
                out.push(emulator_item(KittyImage::Display {
                    image_id,
                    image_number,
                    placement: without_placement_id(placement),
                    verbosity: KittyImageVerbosity::Quiet,
                }));
            }
            KittyImage::TransmitData { transmit, .. } => {
                if let Some(image) = self.judge_transmit(transmit, None) {
                    out.push(emulator_item(image));
                }
            }
            KittyImage::TransmitDataAndDisplay {
                transmit,
                placement,
                ..
            } => {
                if keys.unicode_placeholder {
                    self.judge_virtual_transmit(transmit, &placement, geometry, out);
                    return;
                }
                let Some(cells) = placement_cells(&placement, geometry.cols, geometry.rows) else {
                    return;
                };
                if let Some(image) = self.judge_transmit(transmit, Some((placement, cells))) {
                    out.push(emulator_item(image));
                }
            }
            KittyImage::Query { transmit } => {
                if let Some(reply) = self.judge_query(&transmit, keys) {
                    out.push(GateItem::Reply(reply));
                }
            }
            KittyImage::TransmitFrame { .. } | KittyImage::ComposeFrame { .. } => {}
        }
    }

    fn judge_query(&self, transmit: &KittyImageTransmit, keys: KittyKeys) -> Option<Vec<u8>> {
        if !self.answer_queries || !keys.reply_allowed || transmit.more_data_follows {
            return None;
        }
        let image_id = transmit.image_id.filter(|id| *id >= 1)?;
        let header = self.check_transmit(transmit)?;
        let len = match &transmit.data {
            KittyImageData::Direct(encoded) => decode_chunk(encoded, header.expected_len)?.len(),
            KittyImageData::DirectBin(bytes) => bytes.len(),
            _ => return None,
        };
        (len == header.expected_len).then(|| format!("\x1b_Gi={image_id};OK\x1b\\").into_bytes())
    }

    fn judge_delete(&mut self, what: KittyImageDelete, rule: DeleteRule, out: &mut Vec<GateItem>) {
        if !matches!(
            what,
            KittyImageDelete::All { .. } | KittyImageDelete::ByImageId { .. }
        ) {
            return;
        }
        if rule == DeleteRule::OnlyWhenEmulatorHoldsImages {
            match &what {
                KittyImageDelete::ByImageId { image_id, .. } => {
                    if self.ledger.remove(*image_id) {
                        out.push(GateItem::Virtual(VirtualOp::Remove(*image_id)));
                    }
                }
                _ => {
                    self.ledger.clear();
                    out.push(GateItem::Virtual(VirtualOp::Clear));
                }
            }
        }
        // wezterm's kitty deletes only touch kitty placements, so a delete it has nothing to
        // remove would only spend the lifetime delete cap.
        let reaches_emulator = rule == DeleteRule::Always
            || match what {
                KittyImageDelete::ByImageId { .. } => self.totals.transmissions > 0,
                _ => self.emulator_touched,
            };
        if !reaches_emulator {
            return;
        }
        if self.totals.deletes >= self.limits.max_deletes {
            self.trip();
            return;
        }
        self.totals.deletes += 1;
        let what = match what {
            KittyImageDelete::ByImageId {
                image_id, delete, ..
            } => KittyImageDelete::ByImageId {
                image_id,
                placement_id: None,
                delete,
            },
            other => {
                self.emulator_touched = false;
                self.records.clear();
                other
            }
        };
        if let KittyImageDelete::ByImageId { image_id, .. } = &what {
            self.program_ids.insert(*image_id);
        }
        out.push(emulator_item(KittyImage::Delete {
            what,
            verbosity: KittyImageVerbosity::Quiet,
        }));
    }

    fn judge_transmit(
        &mut self,
        mut transmit: KittyImageTransmit,
        placement: Option<(KittyImagePlacement, u64)>,
    ) -> Option<KittyImage> {
        let header = self.check_transmit(&transmit)?;
        let (placement, cells) = match placement {
            Some((placement, cells)) => (Some(placement), cells),
            None => (None, 0),
        };
        let charge = Charge {
            cells,
            placements: u32::from(placement.is_some()),
            ..header.charge
        };
        if !self.fits(&charge) {
            self.trip();
            return None;
        }
        let first = take_first_chunk(&mut transmit, header.expected_len)?;
        if transmit.more_data_follows {
            self.transfer = Some(Transfer {
                transmit,
                destination: Destination::Emulator {
                    placement,
                    expected_len: header.expected_len,
                },
                collected: first,
                charge,
            });
            return None;
        }
        self.forward(transmit, placement, first, header.expected_len, charge)
    }

    fn judge_virtual_transmit(
        &mut self,
        mut transmit: KittyImageTransmit,
        placement: &KittyImagePlacement,
        geometry: GateGeometry,
        out: &mut Vec<GateItem>,
    ) {
        let Some(head) = self.check_virtual_transmit(&transmit, placement, geometry) else {
            return;
        };
        let Some(first) =
            take_first_chunk(&mut transmit, head.expected_len.unwrap_or(MAX_PNG_BYTES))
        else {
            return;
        };
        let transfer = Transfer {
            transmit,
            destination: Destination::Virtual {
                png: head.png,
                expected_len: head.expected_len,
                footprint: head.footprint,
            },
            collected: first,
            charge: Charge::default(),
        };
        if transfer.transmit.more_data_follows {
            self.transfer = Some(transfer);
            return;
        }
        self.finish_transfer(transfer, geometry, out);
    }

    fn judge_virtual_place(
        &mut self,
        image_id: Option<u32>,
        placement: &KittyImagePlacement,
        out: &mut Vec<GateItem>,
    ) {
        let Some(image_id) = image_id else { return };
        let Some(Some((columns, rows))) = virtual_footprint(placement) else {
            return;
        };
        if self.ledger.charged.contains_key(&image_id) {
            out.push(GateItem::Virtual(VirtualOp::Place {
                image_id,
                columns,
                rows,
            }));
        }
    }

    fn continue_transfer(
        &mut self,
        mut transfer: Transfer,
        chunk: &str,
        more: bool,
        geometry: GateGeometry,
        out: &mut Vec<GateItem>,
    ) {
        let Some(decoded) = decode_chunk(chunk, transfer.remaining()) else {
            return;
        };
        transfer.collected.extend_from_slice(&decoded);
        if more {
            self.transfer = Some(transfer);
            return;
        }
        self.finish_transfer(transfer, geometry, out);
    }

    fn finish_transfer(
        &mut self,
        transfer: Transfer,
        geometry: GateGeometry,
        out: &mut Vec<GateItem>,
    ) {
        let Transfer {
            transmit,
            destination,
            collected,
            charge,
        } = transfer;
        match destination {
            Destination::Emulator {
                placement,
                expected_len,
            } => {
                if let Some(image) =
                    self.forward(transmit, placement, collected, expected_len, charge)
                {
                    out.push(emulator_item(image));
                }
            }
            Destination::Virtual {
                png,
                expected_len,
                footprint,
            } => {
                if let Some(op) =
                    self.store_virtual(&transmit, png, expected_len, footprint, collected, geometry)
                {
                    out.push(GateItem::Virtual(op));
                }
            }
        }
    }

    fn store_virtual(
        &mut self,
        transmit: &KittyImageTransmit,
        png: bool,
        expected_len: Option<usize>,
        footprint: Option<(u32, u32)>,
        bytes: Vec<u8>,
        geometry: GateGeometry,
    ) -> Option<VirtualOp> {
        let image_id = transmit.image_id?;
        let (width, height, pixels) = if png {
            let (width, height) = png_size(&bytes, self.limits.max_side)?;
            (width, height, VirtualPixels::Png(bytes))
        } else {
            if Some(bytes.len()) != expected_len {
                return None;
            }
            let bytes_per_pixel = match transmit.format {
                Some(KittyImageFormat::Rgb) => 3,
                _ => 4,
            };
            (
                transmit.width?,
                transmit.height?,
                VirtualPixels::Raw {
                    bytes_per_pixel,
                    bytes,
                },
            )
        };
        let (columns, rows) = match footprint {
            Some(footprint) => footprint,
            None => implied_footprint(width, height, geometry)?,
        };
        let stored_len = match &pixels {
            VirtualPixels::Raw { bytes, .. } | VirtualPixels::Png(bytes) => bytes.len() as u64,
        };
        let charge = (u64::from(width) * u64::from(height) * 4)
            .max(stored_len)
            .max(MIN_CHARGE);
        self.ledger.admit(image_id, charge, &self.limits)?;
        Some(VirtualOp::Store {
            image_id,
            width,
            height,
            pixels,
            columns,
            rows,
        })
    }

    fn forward(
        &mut self,
        mut transmit: KittyImageTransmit,
        placement: Option<KittyImagePlacement>,
        bytes: Vec<u8>,
        expected_len: usize,
        charge: Charge,
    ) -> Option<KittyImage> {
        if bytes.len() != expected_len {
            return None;
        }
        self.try_charge(charge)?;
        self.emulator_touched = true;
        if let Some(id) = transmit.image_id {
            self.program_ids.insert(id);
        }
        if placement.is_some()
            && transmit.image_id.is_none()
            && let Some(id) = self.assign_gate_id()
        {
            transmit.image_id = Some(id);
            self.records.insert(
                id,
                GateRecord {
                    charge,
                    state: RecordState::Fresh,
                },
            );
        }
        transmit.data = KittyImageData::DirectBin(bytes);
        transmit.more_data_follows = false;
        let verbosity = KittyImageVerbosity::Quiet;
        Some(match placement {
            Some(placement) => KittyImage::TransmitDataAndDisplay {
                transmit,
                placement: without_placement_id(placement),
                verbosity,
            },
            None => KittyImage::TransmitData {
                transmit,
                verbosity,
            },
        })
    }

    fn check_transmit(&self, transmit: &KittyImageTransmit) -> Option<Header> {
        if transmit.compression != KittyImageCompression::None
            || transmit.image_number.is_some()
            || !matches!(
                transmit.data,
                KittyImageData::Direct(_) | KittyImageData::DirectBin(_)
            )
        {
            return None;
        }
        let bytes_per_pixel: u64 = match transmit.format {
            None | Some(KittyImageFormat::Rgba) => 4,
            Some(KittyImageFormat::Rgb) => 3,
            Some(KittyImageFormat::Png) => return None,
        };
        let side = 1..=self.limits.max_side;
        let (width, height) = (transmit.width?, transmit.height?);
        if !side.contains(&width) || !side.contains(&height) {
            return None;
        }
        let pixels = u64::from(width) * u64::from(height);
        Some(Header {
            expected_len: usize::try_from(pixels * bytes_per_pixel).ok()?,
            charge: Charge {
                bytes: (pixels * 4).max(MIN_CHARGE),
                transmissions: 1,
                ..Charge::default()
            },
        })
    }

    fn check_virtual_transmit(
        &self,
        transmit: &KittyImageTransmit,
        placement: &KittyImagePlacement,
        geometry: GateGeometry,
    ) -> Option<VirtualHead> {
        if transmit.compression != KittyImageCompression::None
            || transmit.image_number.is_some()
            || transmit.image_id.is_none_or(|id| id < 1)
            || !matches!(
                transmit.data,
                KittyImageData::Direct(_) | KittyImageData::DirectBin(_)
            )
        {
            return None;
        }
        let footprint = virtual_footprint(placement)?;
        if transmit.format == Some(KittyImageFormat::Png) {
            return Some(VirtualHead {
                png: true,
                expected_len: None,
                footprint,
            });
        }
        let header = self.check_transmit(transmit)?;
        let footprint = match footprint {
            Some(footprint) => footprint,
            None => implied_footprint(transmit.width?, transmit.height?, geometry)?,
        };
        Some(VirtualHead {
            png: false,
            expected_len: Some(header.expected_len),
            footprint: Some(footprint),
        })
    }

    fn fits(&self, charge: &Charge) -> bool {
        let totals = &self.totals;
        let limits = &self.limits;
        !self.capped
            && totals.bytes.saturating_add(charge.bytes) <= limits.max_bytes
            && totals.cells.saturating_add(charge.cells) <= limits.max_cells
            && totals.transmissions.saturating_add(charge.transmissions) <= limits.max_transmissions
            && totals.placements.saturating_add(charge.placements) <= limits.max_placements
    }

    fn try_charge(&mut self, charge: Charge) -> Option<()> {
        if !self.fits(&charge) {
            self.trip();
            return None;
        }
        self.totals.bytes += charge.bytes;
        self.totals.cells += charge.cells;
        self.totals.transmissions += charge.transmissions;
        self.totals.placements += charge.placements;
        Some(())
    }

    pub fn mark_capped(&mut self) {
        self.trip();
    }

    fn trip(&mut self) {
        if self.capped {
            return;
        }
        self.capped = true;
        self.notice_pending = true;
        // Virtual images follow their own budget, so a cap on emulator images must not cancel one.
        if matches!(
            self.transfer,
            Some(Transfer {
                destination: Destination::Emulator { .. },
                ..
            })
        ) {
            self.transfer = None;
        }
        tracing::warn!(
            bytes = self.totals.bytes,
            cells = self.totals.cells,
            transmissions = self.totals.transmissions,
            placements = self.totals.placements,
            deletes = self.totals.deletes,
            "kitty graphics cap reached; later images in this terminal are dropped"
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeleteRule {
    Always,
    OnlyWhenEmulatorHoldsImages,
}

fn emulator_item(image: KittyImage) -> GateItem {
    GateItem::Emulator(Action::KittyImage(Box::new(image)))
}

fn take_first_chunk(transmit: &mut KittyImageTransmit, max_len: usize) -> Option<Vec<u8>> {
    match std::mem::replace(&mut transmit.data, KittyImageData::DirectBin(Vec::new())) {
        KittyImageData::Direct(encoded) => decode_chunk(&encoded, max_len),
        KittyImageData::DirectBin(bytes) if bytes.len() <= max_len => Some(bytes),
        _ => None,
    }
}

fn named_image_id(image: &KittyImage) -> Option<u32> {
    match image {
        KittyImage::Display { image_id, .. } => *image_id,
        KittyImage::Delete {
            what: KittyImageDelete::ByImageId { image_id, .. },
            ..
        } => Some(*image_id),
        KittyImage::TransmitData { transmit, .. }
        | KittyImage::TransmitDataAndDisplay { transmit, .. }
        | KittyImage::Query { transmit } => transmit.image_id,
        _ => None,
    }
}

/// A chunk after the first carries only direct data and the more-data flag; any other key makes
/// it a different action that is judged on its own.
fn continuation(image: &KittyImage) -> Option<(&str, bool)> {
    let KittyImage::TransmitData { transmit, .. } = image else {
        return None;
    };
    let KittyImageData::Direct(data) = &transmit.data else {
        return None;
    };
    let bare = transmit.format.is_none()
        && transmit.width.is_none()
        && transmit.height.is_none()
        && transmit.image_id.is_none()
        && transmit.image_number.is_none()
        && transmit.compression == KittyImageCompression::None;
    bare.then_some((data.as_str(), transmit.more_data_follows))
}

/// wezterm re-attaches placement-id images on every overlapping placement, doubling them, so a
/// placement keeps no id and each image id has at most one placement.
fn without_placement_id(mut placement: KittyImagePlacement) -> KittyImagePlacement {
    placement.placement_id = None;
    placement
}

fn placement_cells(placement: &KittyImagePlacement, cols: usize, rows: usize) -> Option<u64> {
    let columns = u64::from(placement.columns?);
    let placed_rows = u64::from(placement.rows?);
    if !(1..=cols as u64).contains(&columns) || !(1..=rows as u64).contains(&placed_rows) {
        return None;
    }
    if placement.x.unwrap_or(0) != 0 || placement.y.unwrap_or(0) != 0 {
        return None;
    }
    if placement.w == Some(0) || placement.h == Some(0) {
        return None;
    }
    Some(columns * placed_rows)
}

/// `None` rejects the placement; `Some(None)` is a virtual placement with no `c` and `r`, which
/// follows the image size.
fn virtual_footprint(placement: &KittyImagePlacement) -> Option<Option<(u32, u32)>> {
    if placement.x.unwrap_or(0) != 0
        || placement.y.unwrap_or(0) != 0
        || placement.w.is_some()
        || placement.h.is_some()
    {
        return None;
    }
    let span = 1..=MAX_VIRTUAL_SPAN;
    match (placement.columns, placement.rows) {
        (Some(columns), Some(rows)) if span.contains(&columns) && span.contains(&rows) => {
            Some(Some((columns, rows)))
        }
        (None, None) => Some(None),
        _ => None,
    }
}

fn implied_footprint(width: u32, height: u32, geometry: GateGeometry) -> Option<(u32, u32)> {
    let columns = width.div_ceil(geometry.cell_width.max(1));
    let rows = height.div_ceil(geometry.cell_height.max(1));
    let span = 1..=MAX_VIRTUAL_SPAN;
    (span.contains(&columns) && span.contains(&rows)).then_some((columns, rows))
}

/// The signature, then an `IHDR` chunk of length 13; the CRC is not checked because WebKit, not
/// Nergal, decodes the file.
fn png_size(bytes: &[u8], max_side: u32) -> Option<(u32, u32)> {
    let be = |range: std::ops::Range<usize>| -> Option<u32> {
        Some(u32::from_be_bytes(bytes.get(range)?.try_into().ok()?))
    };
    if bytes.get(0..8)? != PNG_SIGNATURE || be(8..12)? != 13 || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let (width, height) = (be(16..20)?, be(20..24)?);
    let side = 1..=max_side;
    (side.contains(&width) && side.contains(&height)).then_some((width, height))
}

/// Standard base64 with the emulator's rules, decoded per chunk like it does; `max_len` stops a chunk from
/// allocating more than the transfer may still hold.
fn decode_chunk(chunk: &str, max_len: usize) -> Option<Vec<u8>> {
    if chunk.len() > max_len.div_ceil(3).saturating_mul(4) {
        return None;
    }
    let decoded = EMULATOR_BASE64.decode(chunk).ok()?;
    (decoded.len() <= max_len).then_some(decoded)
}

#[cfg(test)]
#[path = "kitty_gate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "kitty_gate_keyed_tests.rs"]
mod keyed_tests;
