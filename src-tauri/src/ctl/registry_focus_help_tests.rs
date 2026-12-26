use super::*;

#[test]
fn help_says_that_focus_stays() {
    let help = help_json(None, false);

    for name in ["palette.set", "quake.set"] {
        let summary = help["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|command| command["name"] == name)
            .and_then(|command| command["summary"].as_str())
            .unwrap_or_else(|| panic!("help lists {name}"));
        assert!(
            summary.contains("does not take keyboard focus"),
            "{name}: {summary}"
        );
    }
}
