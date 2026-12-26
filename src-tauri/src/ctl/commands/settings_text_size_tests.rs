use serde_json::{Value, json};

use super::git_files_support::{Gf, ON, caller, reason};

async fn set(gf: &Gf, key: &str, value: Value) -> Value {
    gf.run(
        &caller("S1"),
        "settings.set",
        json!({"key": key, "value": value}),
    )
    .await
}

fn stored(gf: &Gf, key: &str) -> Option<u64> {
    let raw = std::fs::read_to_string(&gf.env.config_path).unwrap();
    serde_json::from_str::<Value>(&raw).unwrap()[key].as_u64()
}

// Scenario: Agent control sets a size inside the range
#[tokio::test]
async fn agent_control_sets_a_size_inside_the_range() {
    let gf = Gf::new(ON);

    let inside = set(&gf, "terminal_font_size", json!(16)).await;
    let outside = set(&gf, "panel_text_scale", json!(500)).await;

    assert_eq!(inside["ok"], true, "{inside}");
    assert_eq!(gf.prompts(), 0);
    assert_eq!(stored(&gf, "terminal_font_size"), Some(16));
    assert_eq!(reason(&outside), "invalid_args", "{outside}");
    assert_eq!(stored(&gf, "panel_text_scale").unwrap_or(100), 100);
}
