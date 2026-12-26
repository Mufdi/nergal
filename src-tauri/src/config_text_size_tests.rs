use serde_json::{Value, json};

use super::Config;

fn load(terminal: &Value, panel: &Value) -> (Config, bool) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut raw = serde_json::to_value(Config::default()).unwrap();
    raw["default_agent"] = json!("codex");
    raw["terminal_font_size"] = terminal.clone();
    raw["panel_text_scale"] = panel.clone();
    std::fs::write(&path, raw.to_string()).unwrap();
    let cfg = Config::load_from(&path);
    (cfg, path.with_extension("json.corrupt").exists())
}

#[test]
fn a_hand_edited_size_never_resets_the_rest_of_the_config() {
    let cases = [
        (json!(-1), json!(-1), (8, 80)),
        (json!(13.5), json!(104.4), (14, 104)),
        (json!(70000), json!(70000), (32, 160)),
        (json!("big"), json!(null), (13, 100)),
        (json!([16]), json!(true), (13, 100)),
    ];

    for (terminal, panel, expected) in cases {
        let (cfg, backed_up) = load(&terminal, &panel);
        let label = format!("terminal {terminal}, panel {panel}");

        assert_eq!(cfg.default_agent.as_deref(), Some("codex"), "{label}");
        assert_eq!(
            (cfg.terminal_font_size, cfg.panel_text_scale),
            expected,
            "{label}"
        );
        assert!(!backed_up, "{label}");
    }
}
