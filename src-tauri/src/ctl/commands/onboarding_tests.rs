use crate::ctl::sessions_layout_support::*;
use serde_json::json;

#[tokio::test]
async fn settings_opens_on_getting_started() {
    let sl = SlEnv::new(FREE);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl.fake()
        .script_frontend("settings.open", vec![Ok(json!({}))]);

    let out = sl
        .run(
            &session_caller("S1"),
            "settings.open",
            json!({"section": "getting-started"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        sl.fake().calls_to("settings.open")[0].args["section"],
        "getting-started"
    );
}
