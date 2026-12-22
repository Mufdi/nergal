use super::merge_config_over;
use crate::config::{AgentControlConfig, Config};

#[test]
fn a_stale_frontend_save_keeps_the_switch() {
    let on_disk = Config {
        agent_control: AgentControlConfig {
            enabled: true,
            free_mode: false,
        },
        ..Config::default()
    };
    let stale_frontend = serde_json::json!({
        "panel_glow": true,
        "agent_control": { "enabled": false, "free_mode": true },
    });

    let merged = merge_config_over(on_disk, &stale_frontend).unwrap();

    assert!(merged.panel_glow, "frontend-owned keys still apply");
    assert!(merged.agent_control.enabled, "the on-disk switch wins");
    assert!(
        !merged.agent_control.free_mode,
        "the stale overlay cannot grant free mode"
    );
}
