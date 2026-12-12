use super::types::TerminalKeyEvent;

pub fn kitty_keys_active(_flags: u16) -> bool {
    false
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Legacy,
    Text,
    Direct(&'static [u8]),
    Escape,
    Kitty,
}

pub fn route(_event: &TerminalKeyEvent, _flags: u16) -> Route {
    Route::Legacy
}

pub fn encode(_event: &TerminalKeyEvent, _flags: u16) -> Option<Vec<u8>> {
    None
}
