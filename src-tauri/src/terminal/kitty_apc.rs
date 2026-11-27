use std::collections::VecDeque;
use termwiz::escape::Action;
use termwiz::escape::apc::KittyImage;
use vtparse::{CsiParam, VTActor, VTParser};

/// Keys termwiz's `KittyImage` drops. `Default` (both false) is what an unpaired
/// action gets, so a mismatch can never produce a reply.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct KittyKeys {
    pub unicode_placeholder: bool,
    pub reply_allowed: bool,
}

#[derive(Debug, Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct KittyRecord {
    pub image: KittyImage,
    pub keys: KittyKeys,
}

#[derive(Default)]
struct ApcCollector {
    payloads: Vec<Vec<u8>>,
}

impl VTActor for ApcCollector {
    fn print(&mut self, _b: char) {}
    fn execute_c0_or_c1(&mut self, _control: u8) {}
    fn dcs_hook(&mut self, _mode: u8, _params: &[i64], _intermediates: &[u8], _ignored: bool) {}
    fn dcs_put(&mut self, _byte: u8) {}
    fn dcs_unhook(&mut self) {}
    fn esc_dispatch(&mut self, _params: &[i64], _intermediates: &[u8], _ignored: bool, _byte: u8) {}
    fn csi_dispatch(&mut self, _params: &[CsiParam], _truncated: bool, _byte: u8) {}
    fn osc_dispatch(&mut self, _params: &[&[u8]]) {}
    fn apc_dispatch(&mut self, data: Vec<u8>) {
        self.payloads.push(data);
    }
}

/// A second tokenizer over the same bytes termwiz parses, to recover keys
/// termwiz discards. It must be fed exactly the bytes handed to termwiz.
pub struct KittyKeyReader {
    parser: VTParser,
    actor: ApcCollector,
}

impl Default for KittyKeyReader {
    fn default() -> Self {
        Self::new()
    }
}

impl KittyKeyReader {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new() -> Self {
        Self {
            parser: VTParser::new(),
            actor: ApcCollector::default(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn feed(&mut self, bytes: &[u8]) -> VecDeque<KittyRecord> {
        self.parser.parse(bytes, &mut self.actor);
        self.actor
            .payloads
            .drain(..)
            .filter_map(|payload| {
                let image = KittyImage::parse_apc(&payload)?;
                let keys = read_keys(&payload);
                Some(KittyRecord { image, keys })
            })
            .collect()
    }
}

/// Same key-splitting rules as `KittyImage::parse_apc`: keys run up to the
/// first `;`, comma separated, the last duplicate wins.
fn read_keys(payload: &[u8]) -> KittyKeys {
    let Some(rest) = payload.get(1..) else {
        return KittyKeys::default();
    };
    let key_part = rest.split(|&b| b == b';').next().unwrap_or(&[]);
    let Ok(key_string) = std::str::from_utf8(key_part) else {
        return KittyKeys::default();
    };
    let mut unicode = None;
    let mut quiet = None;
    for pair in key_string.split(',') {
        let mut kv = pair.splitn(2, '=');
        match (kv.next(), kv.next()) {
            (Some("U"), Some(v)) => unicode = Some(v),
            (Some("q"), Some(v)) => quiet = Some(v),
            _ => {}
        }
    }
    KittyKeys {
        unicode_placeholder: unicode == Some("1"),
        reply_allowed: matches!(quiet, None | Some("0")),
    }
}

/// Aligns termwiz's actions with the reader's records. After the first
/// mismatch every remaining kitty action gets default keys, since the
/// alignment can no longer be trusted.
#[cfg_attr(not(test), allow(dead_code))]
pub fn pair(actions: Vec<Action>, mut records: VecDeque<KittyRecord>) -> Vec<(Action, KittyKeys)> {
    let mut aligned = true;
    let mut out = Vec::with_capacity(actions.len());
    for action in actions {
        let keys = match &action {
            Action::KittyImage(image) if aligned => match records.pop_front() {
                Some(record) if record.image == **image => record.keys,
                _ => {
                    aligned = false;
                    tracing::warn!("kitty key reader out of step with the parser; keys ignored");
                    KittyKeys::default()
                }
            },
            _ => KittyKeys::default(),
        };
        out.push((action, keys));
    }
    if aligned && !records.is_empty() {
        tracing::warn!(
            leftover = records.len(),
            "kitty key reader produced records the parser did not"
        );
    }
    out
}

#[cfg(test)]
#[path = "kitty_apc_tests.rs"]
mod tests;
