use super::validate;
use serde_json::json;

fn schema() -> serde_json::Value {
    json!({
        "type": "object",
        "required": ["key", "mode"],
        "additionalProperties": false,
        "properties": {
            "key": { "type": "string" },
            "mode": { "type": "string", "enum": ["focused", "side"] },
            "count": { "type": "integer", "minimum": 1, "maximum": 5 },
            "flag": { "type": "boolean" },
            "ratio": { "type": "number" },
            "tags": { "type": "array" },
            "extra": { "type": "object" }
        }
    })
}

#[test]
fn a_valid_object_passes() {
    let args = json!({
        "key": "panel_glow",
        "mode": "side",
        "count": 3,
        "flag": true,
        "ratio": 0.5,
        "tags": ["a"],
        "extra": {}
    });

    assert_eq!(validate(&schema(), &args), Ok(()));
}

#[test]
fn a_missing_required_argument_fails_and_names_it() {
    let err = validate(&schema(), &json!({ "mode": "side" })).unwrap_err();

    assert!(
        err.contains("key"),
        "message should name the missing key: {err}"
    );
}

#[test]
fn a_wrong_type_fails() {
    assert!(validate(&schema(), &json!({ "key": 5, "mode": "side" })).is_err());
    assert!(
        validate(
            &schema(),
            &json!({ "key": "k", "mode": "side", "flag": "yes" })
        )
        .is_err()
    );
    assert!(
        validate(
            &schema(),
            &json!({ "key": "k", "mode": "side", "count": 1.5 })
        )
        .is_err()
    );
    assert!(
        validate(
            &schema(),
            &json!({ "key": "k", "mode": "side", "tags": "a" })
        )
        .is_err()
    );
}

#[test]
fn an_extra_argument_fails_when_additional_properties_is_false() {
    let err = validate(
        &schema(),
        &json!({ "key": "k", "mode": "side", "color": "red" }),
    )
    .unwrap_err();

    assert!(
        err.contains("color"),
        "message should name the extra key: {err}"
    );
}

#[test]
fn a_value_outside_an_enum_fails() {
    assert!(validate(&schema(), &json!({ "key": "k", "mode": "floating" })).is_err());
}

#[test]
fn numeric_bounds_are_enforced() {
    assert!(
        validate(
            &schema(),
            &json!({ "key": "k", "mode": "side", "count": 0 })
        )
        .is_err()
    );
    assert!(
        validate(
            &schema(),
            &json!({ "key": "k", "mode": "side", "count": 6 })
        )
        .is_err()
    );
    assert!(
        validate(
            &schema(),
            &json!({ "key": "k", "mode": "side", "count": 5 })
        )
        .is_ok()
    );
}

#[test]
fn a_non_object_argument_fails_an_object_schema() {
    assert!(validate(&schema(), &json!("nope")).is_err());
    assert!(validate(&schema(), &json!(null)).is_err());
}

#[test]
fn a_string_over_max_length_is_refused() {
    let schema =
        json!({"type": "object", "properties": {"note": {"type": "string", "maxLength": 4}}});

    assert!(validate(&schema, &json!({"note": "abcd"})).is_ok());
    let error = validate(&schema, &json!({"note": "abcde"})).unwrap_err();
    assert!(error.contains("at most 4 bytes"), "{error}");
}
