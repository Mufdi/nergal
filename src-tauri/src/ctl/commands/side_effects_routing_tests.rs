use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::commands::settable::{Route, SETTABLE};
use crate::ctl::commands::settings::SideEffects;
use crate::ctl::fake_host::TestEnv;
use serde_json::Value;

fn handle() -> (TestEnv, ConfigHandle) {
    let env = TestEnv::new(AgentControlConfig::default());
    let handle = env.ctx.ctl.config.clone();
    (env, handle)
}

#[test]
fn every_side_effect_key_of_the_registry_has_dedicated_logic() {
    let (_env, handle) = handle();
    let effects = AppSideEffects::headless();

    for key in SETTABLE.iter().filter(|key| key.route == Route::SideEffect) {
        let outcome = effects.apply(key.path, &handle, &Value::Null);

        let message = outcome.expect_err("a null value is never accepted");
        assert!(
            !message.contains("has no dedicated logic"),
            "`{}` is not routed: {message}",
            key.path
        );
    }
}

#[test]
fn a_key_outside_the_dedicated_logic_is_refused_not_written() {
    let (env, handle) = handle();
    let before = crate::ctl::fake_host::read_config(&env.config_path);

    let outcome = AppSideEffects::headless().apply("panel_glow", &handle, &Value::Bool(true));

    assert_eq!(
        outcome.unwrap_err(),
        "`panel_glow` has no dedicated logic".to_string()
    );
    assert_eq!(
        crate::ctl::fake_host::read_config(&env.config_path).panel_glow,
        before.panel_glow
    );
}

#[test]
fn a_cross_session_toggle_goes_through_the_config_handle() {
    let (env, handle) = handle();

    AppSideEffects::headless()
        .apply("cross_session.enabled", &handle, &Value::Bool(true))
        .unwrap();

    assert!(
        crate::ctl::fake_host::read_config(&env.config_path)
            .cross_session
            .enabled
    );
}

#[test]
fn the_scratchpad_path_needs_the_running_app() {
    let (_env, handle) = handle();

    let outcome =
        AppSideEffects::headless().apply("scratchpad_path", &handle, &Value::String("x".into()));

    assert_eq!(outcome.unwrap_err(), "the app is not available".to_string());
}
