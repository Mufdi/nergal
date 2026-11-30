use std::borrow::Cow;

pub(crate) const APC_BODY_CAP: usize = 96 * 1024 * 1024;

#[derive(Clone, Copy)]
enum State {
    Ground,
    Esc,
    InApc { kept: usize },
    Dropping,
}

pub(crate) struct ApcGuard {
    cap: usize,
    state: State,
}

const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;
const ESC: u8 = 0x1b;

// Bytes vtparse's apc_string state keeps as body data.
fn is_kept(b: u8) -> bool {
    matches!(b, 0x00..=0x17 | 0x19 | 0x1c..=0x7f)
}

impl ApcGuard {
    pub(crate) fn new() -> Self {
        Self::with_cap(APC_BODY_CAP)
    }

    pub(crate) fn with_cap(cap: usize) -> Self {
        Self {
            cap,
            state: State::Ground,
        }
    }

    pub(crate) fn guard<'a>(&mut self, bytes: &'a [u8]) -> Cow<'a, [u8]> {
        let mut out: Option<Vec<u8>> = None;
        let mut i = 0;
        while i < bytes.len() {
            if matches!(self.state, State::Ground) {
                let skip = bytes[i..]
                    .iter()
                    .position(|&b| b == ESC)
                    .unwrap_or(bytes.len() - i);
                if let Some(buf) = out.as_mut() {
                    buf.extend_from_slice(&bytes[i..i + skip]);
                }
                i += skip;
                if i == bytes.len() {
                    break;
                }
            }
            let b = bytes[i];
            let mut emit = Some(b);
            self.state = match self.state {
                State::Ground => {
                    if b == ESC {
                        State::Esc
                    } else {
                        State::Ground
                    }
                }
                State::Esc => match b {
                    b'_' => State::InApc { kept: 0 },
                    ESC | 0x00..=0x17 | 0x19 | 0x1c..=0x1f | 0x7f | 0xa0..=0xff => State::Esc,
                    _ => State::Ground,
                },
                State::InApc { kept } => match b {
                    ESC => State::Esc,
                    CAN | SUB | 0x80..=0x9f => State::Ground,
                    _ if is_kept(b) => {
                        if kept >= self.cap {
                            emit = Some(CAN);
                            State::Dropping
                        } else {
                            State::InApc { kept: kept + 1 }
                        }
                    }
                    _ => State::InApc { kept },
                },
                State::Dropping => match b {
                    ESC => State::Esc,
                    CAN | SUB | 0x80..=0x9f => State::Ground,
                    _ => {
                        emit = None;
                        State::Dropping
                    }
                },
            };
            if emit != Some(b) && out.is_none() {
                out = Some(bytes[..i].to_vec());
            }
            if let (Some(buf), Some(e)) = (out.as_mut(), emit) {
                buf.push(e);
            }
            i += 1;
        }
        match out {
            Some(buf) => Cow::Owned(buf),
            None => Cow::Borrowed(bytes),
        }
    }
}

#[cfg(test)]
#[path = "apc_guard_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "apc_guard_diff_tests.rs"]
mod diff_tests;
