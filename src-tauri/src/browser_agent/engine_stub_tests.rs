use std::path::PathBuf;
use std::time::Instant;

use serde_json::json;

use super::dialogs::{DialogAnswer, DialogDecision, dialog_decision};
use super::host::{BrowserAgentHost, EngineCall, HostError, NoopBrowserAgentHost, SnapshotRegion};
use super::uploads::{ChooserArms, ChooserDecision, chooser_decision};

#[tokio::test]
async fn a_host_without_an_engine_reports_every_engine_seam_as_unavailable() {
    let host = NoopBrowserAgentHost::default();
    let call = EngineCall {
        body: "return 1".into(),
        args: json!({}),
        world: None,
    };

    assert!(matches!(
        host.call_async("bt-1", call).await,
        Err(HostError::Unavailable(_))
    ));
    assert!(matches!(
        host.snapshot("bt-1", SnapshotRegion::Visible).await,
        Err(HostError::Unavailable(_))
    ));
    assert!(matches!(
        host.dialog_answer("bt-1", 1, DialogAnswer::Dismiss),
        Err(HostError::Unavailable(_))
    ));
}

#[test]
fn the_pure_decision_functions_behave_as_the_handlers_expect() {
    let dialog: fn(bool, bool) -> DialogDecision = dialog_decision;
    let chooser: fn(&ChooserArms, &str, bool, Instant) -> ChooserDecision = chooser_decision;
    let arms = ChooserArms::new();
    let now = Instant::now();
    arms.arm("bt-1", vec![PathBuf::from("/work/report.pdf")], now);

    assert_eq!(dialog(true, true), DialogDecision::Handled);
    assert_eq!(dialog(false, true), DialogDecision::Native);
    assert_eq!(chooser(&arms, "bt-1", false, now), ChooserDecision::Native);
    assert_eq!(
        chooser(&arms, "bt-1", true, now),
        ChooserDecision::Handled(vec![PathBuf::from("/work/report.pdf")])
    );
}
