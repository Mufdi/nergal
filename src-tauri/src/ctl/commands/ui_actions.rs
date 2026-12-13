#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionClass {
    View,
    Session,
    Zone,
    Dialog,
    Editor,
    Excluded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRule {
    Always,
    Never,
    Depends(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct ActionRow {
    pub id: &'static str,
    pub label: &'static str,
    pub class: ActionClass,
    pub rule: ActionRule,
    pub replaced_by: Option<&'static str>,
}

pub const ACTIONS: &[ActionRow] = &[];

#[cfg(test)]
#[path = "ui_actions_tests.rs"]
mod tests;
