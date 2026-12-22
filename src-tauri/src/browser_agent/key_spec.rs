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

const NAMED_KEYS: [&str; 14] = [
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Space",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Home",
    "End",
    "PageUp",
    "PageDown",
];

fn is_function_key(name: &str) -> bool {
    name.strip_prefix('F').is_some_and(|digits| {
        digits.bytes().all(|b| b.is_ascii_digit())
            && digits.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n))
    })
}

fn is_key(name: &str) -> bool {
    let mut chars = name.chars();
    let single = matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_control());
    single || NAMED_KEYS.contains(&name) || is_function_key(name)
}

pub fn parse_key(spec: &str) -> Result<KeySpec, KeyError> {
    if spec.is_empty() {
        return Err(KeyError::Empty);
    }
    let (modifiers, key) = match spec.strip_suffix('+') {
        Some("") => ("", "+"),
        Some(rest) => (
            rest.strip_suffix('+')
                .ok_or_else(|| KeyError::Invalid(spec.to_string()))?,
            "+",
        ),
        None => spec.rsplit_once('+').unwrap_or(("", spec)),
    };
    let mut parsed = KeySpec {
        key: key.to_string(),
        ..KeySpec::default()
    };
    if !is_key(key) {
        return Err(KeyError::Invalid(format!("unknown key `{key}`")));
    }
    if !modifiers.is_empty() {
        for modifier in modifiers.split('+') {
            match modifier {
                "Control" => parsed.ctrl = true,
                "Alt" => parsed.alt = true,
                "Shift" => parsed.shift = true,
                "Meta" => parsed.meta = true,
                other => {
                    return Err(KeyError::Invalid(format!("unknown modifier `{other}`")));
                }
            }
        }
    }
    Ok(parsed)
}
