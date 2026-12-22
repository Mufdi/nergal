use super::*;
use std::sync::mpsc;
use std::time::Duration;

#[tokio::test(start_paused = true)]
async fn a_slow_effect_still_returns_its_value_after_25_virtual_seconds() {
    let (release, wait) = mpsc::channel::<()>();
    let effect = tokio::spawn(run_blocking_effect(Some(json!(7)), move || {
        let _ = wait.recv();
        json!({"built": true})
    }));
    tokio::time::sleep(Duration::from_secs(25)).await;
    release.send(()).unwrap();

    let response = effect.await.unwrap();

    assert!(response.error.is_none(), "never mapped to a timeout error");
    let text = response.result.unwrap()["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value, json!({"built": true}));
    assert_eq!(response.id, Some(json!(7)));
}
