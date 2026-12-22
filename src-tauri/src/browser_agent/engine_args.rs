use serde_json::Value;
use webkit2gtk::glib::{ToVariant, Variant, VariantDict};

use super::host::HostError;

const CARRIER: &str = "__nergalArgs";

/// The engine accepts only strings, numbers and dictionaries of them as function arguments (it
/// rejects booleans, null and arrays, measured on WebKitGTK 2.50.4), so every agent value travels
/// in one string argument that a constant prefix parses and destructures into the names the body
/// uses. The names are code constants, never agent text; the body stays a constant.
///
/// The engine pastes the body into a function and puts the closing brace right after it, so a
/// body that ends in a `//` comment loses the brace (measured: "Unexpected end of script"); the
/// final newline ends that comment.
pub fn prepare(body: &str, args: &Value) -> Result<(String, Option<Variant>), HostError> {
    let Value::Object(map) = args else {
        return Ok((format!("{body}\n"), None));
    };
    if map.is_empty() {
        return Ok((format!("{body}\n"), None));
    }
    if let Some(bad) = map.keys().find(|name| !is_identifier(name)) {
        return Err(HostError::Engine(format!(
            "`{bad}` is not a valid argument name"
        )));
    }
    let names: Vec<&str> = map.keys().map(String::as_str).collect();
    let prefix = format!(
        "const {{ {} }} = JSON.parse({CARRIER});\n",
        names.join(", ")
    );
    let dict = VariantDict::new(None);
    dict.insert_value(CARRIER, &args.to_string().to_variant());
    Ok((format!("{prefix}{body}\n"), Some(dict.end())))
}

/// The main world is the page's, so the constant prefix of `prepare` would run the page's `JSON`.
/// Numbers and strings go as themselves, each under the name the body uses.
pub fn prepare_main_world(
    body: &str,
    args: &Value,
) -> Result<(String, Option<Variant>), HostError> {
    let Value::Object(map) = args else {
        return Ok((format!("{body}\n"), None));
    };
    if map.is_empty() {
        return Ok((format!("{body}\n"), None));
    }
    let dict = VariantDict::new(None);
    for (name, value) in map {
        if !is_identifier(name) {
            return Err(HostError::Engine(format!(
                "`{name}` is not a valid argument name"
            )));
        }
        let variant = match value {
            Value::String(text) => text.to_variant(),
            Value::Number(number) => number.as_f64().unwrap_or(0.0).to_variant(),
            _ => {
                return Err(HostError::Engine(format!(
                    "`{name}` must be a string or a number"
                )));
            }
        };
        dict.insert_value(name, &variant);
    }
    Ok((format!("{body}\n"), Some(dict.end())))
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
