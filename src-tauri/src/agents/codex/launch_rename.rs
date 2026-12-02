use crate::agents::{DEFAULT_SESSION_NAME, clean_session_name};

static NEXT_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct LaunchRename {
    pub pty_id: String,
    pub nonce: u64,
    pub turn_completed: bool,
}

impl LaunchRename {
    pub fn arm(pty_id: &str) -> Self {
        Self {
            pty_id: pty_id.to_string(),
            nonce: NEXT_NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            turn_completed: false,
        }
    }

    pub fn note_stop(&mut self, live_pty: Option<&str>) {
        if live_pty == Some(self.pty_id.as_str()) {
            self.turn_completed = true;
        }
    }

    pub fn eligible(&self, live_pty: Option<&str>) -> bool {
        self.turn_completed && live_pty == Some(self.pty_id.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Submit,
    Edit,
    Ignore,
}

pub fn classify_key(code: &str, shift: bool, ctrl: bool, alt: bool, meta: bool) -> InputKind {
    match code {
        "ShiftLeft" | "ShiftRight" | "ControlLeft" | "ControlRight" | "AltLeft" | "AltRight"
        | "MetaLeft" | "MetaRight" | "CapsLock" => InputKind::Ignore,
        "Enter" | "NumpadEnter" if !(shift || ctrl || alt || meta) => InputKind::Submit,
        _ => InputKind::Edit,
    }
}

pub fn classify_bytes(bytes: &[u8]) -> InputKind {
    match bytes.last() {
        None => InputKind::Ignore,
        Some(b'\r') => InputKind::Submit,
        Some(_) => InputKind::Edit,
    }
}

pub fn rename_text(name: Option<&str>) -> Option<String> {
    let clean = clean_session_name(name)?;
    if clean == DEFAULT_SESSION_NAME {
        return None;
    }
    let text = crate::pty::sanitize_for_pty(&format!("/rename {clean}"));
    Some(text.trim_end().to_string())
}
