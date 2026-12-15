#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeySpec {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyError {
    Empty,
    Invalid(String),
}

pub fn parse_key(_spec: &str) -> Result<KeySpec, KeyError> {
    Ok(KeySpec::default())
}
