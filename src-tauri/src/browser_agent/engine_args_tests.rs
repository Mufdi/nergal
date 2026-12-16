use serde_json::json;
use webkit2gtk::glib::VariantDict;

use super::engine_args::prepare;

fn carried(args: &serde_json::Value) -> (String, String) {
    let (body, variant) = prepare("return 1;", args).expect("valid names");
    let variant = variant.expect("a dictionary argument");
    let text = VariantDict::new(Some(&variant))
        .lookup_value("__nergalArgs", None)
        .and_then(|value| value.str().map(str::to_string))
        .expect("the carrier string");
    (body, text)
}

#[test]
fn a_body_without_arguments_travels_alone_and_ends_its_last_line() {
    let (body, variant) = prepare("return 1 + 1 // add", &json!({})).expect("no names");

    assert_eq!(body, "return 1 + 1 // add\n");
    assert!(variant.is_none());
}

#[test]
fn every_value_kind_travels_as_json_in_one_string() {
    let args = json!({
        "text": "\"); alert(1); (\u{2028}",
        "flag": true,
        "level": null,
        "fields": [{"ref": "e1", "value": false}],
    });

    let (body, text) = carried(&args);

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap(),
        args
    );
    assert!(!body.contains("alert(1)"), "{body}");
    assert!(!body.contains('\u{2028}'));
    assert!(body.starts_with("const {"), "{body}");
    assert!(body.ends_with("return 1;\n"), "{body}");
}

#[test]
fn a_name_that_is_not_an_identifier_is_refused() {
    for name in ["a b", "x; alert(1)", "1x", "", "a-b"] {
        assert!(
            prepare("return 1;", &json!({ name: 1 })).is_err(),
            "{name:?} was accepted"
        );
    }
}
