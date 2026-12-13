#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettableKind {
    Bool,
    String,
    Int,
    Enum(&'static [&'static str]),
    StringOrNull,
    StringList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Plain,
    SideEffect,
}

#[derive(Debug, Clone, Copy)]
pub struct SettableKey {
    pub path: &'static str,
    pub kind: SettableKind,
    pub destructive: bool,
    pub route: Route,
}

pub static SETTABLE: &[SettableKey] = &[];

pub static NOT_SETTABLE: &[(&str, &str)] = &[];

pub fn lookup(path: &str) -> Option<&'static SettableKey> {
    SETTABLE.iter().find(|key| key.path == path)
}
