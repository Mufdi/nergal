#[derive(Debug, Clone)]
pub struct LaunchRename {
    pub pty_id: String,
    pub turn_completed: bool,
}

impl LaunchRename {
    pub fn arm(pty_id: &str) -> Self {
        Self {
            pty_id: pty_id.to_string(),
            turn_completed: false,
        }
    }

    pub fn note_stop(&mut self, _live_pty: Option<&str>) {}

    pub fn eligible(&self, _live_pty: Option<&str>) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Submit,
    Edit,
    Ignore,
}

pub fn classify_key(_code: &str, _shift: bool, _ctrl: bool, _alt: bool, _meta: bool) -> InputKind {
    InputKind::Ignore
}

pub fn classify_bytes(_bytes: &[u8]) -> InputKind {
    InputKind::Ignore
}

pub fn rename_text(_name: Option<&str>) -> Option<String> {
    None
}
