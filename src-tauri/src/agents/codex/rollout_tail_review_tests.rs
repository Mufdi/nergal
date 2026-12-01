use super::*;
use serde_json::json;

const NOW: u64 = 1_764_000_000;
const RESET: u64 = 1_764_500_000;

fn acc() -> StatusAcc {
    StatusAcc::new("sess-1".into(), 1000)
}

fn rates_of(ev: Option<HookEvent>) -> (Option<f64>, Option<u64>, Option<f64>, Option<u64>) {
    match ev {
        Some(HookEvent::AgentStatus {
            rate_5h_pct,
            rate_5h_resets_at,
            rate_7d_pct,
            rate_7d_resets_at,
            ..
        }) => (
            rate_5h_pct,
            rate_5h_resets_at,
            rate_7d_pct,
            rate_7d_resets_at,
        ),
        other => panic!("expected AgentStatus, got {other:?}"),
    }
}

fn ingest_limits(
    rate_limits: serde_json::Value,
) -> (Option<f64>, Option<u64>, Option<f64>, Option<u64>) {
    let line = json!({"type": "event_msg", "payload": {
        "type": "token_count", "rate_limits": rate_limits,
    }})
    .to_string();
    rates_of(acc().ingest(&line, NOW))
}

fn primary(window: serde_json::Value) -> serde_json::Value {
    json!({"limit_id": "codex", "primary": window, "secondary": null})
}

fn win(pct: f64, minutes: u64) -> serde_json::Value {
    json!({"used_percent": pct, "window_minutes": minutes, "resets_at": RESET})
}

#[test]
fn used_percent_above_100_is_shown_as_100() {
    let r = ingest_limits(json!({
        "limit_id": "codex",
        "primary": win(137.5, 300),
        "secondary": win(250.0, 10_080),
    }));
    assert_eq!((r.0, r.2), (Some(100.0), Some(100.0)));
}

#[test]
fn negative_used_percent_is_shown_as_0() {
    let r = ingest_limits(json!({
        "limit_id": "codex",
        "primary": win(-3.0, 300),
        "secondary": win(-0.5, 10_080),
    }));
    assert_eq!((r.0, r.2), (Some(0.0), Some(0.0)));
}

#[test]
fn an_absent_limit_id_applies() {
    let r = ingest_limits(json!({"primary": win(10.0, 300), "secondary": null}));
    assert_eq!(r.0, Some(10.0));
}

#[test]
fn limit_id_matches_case_insensitively() {
    let r = ingest_limits(json!({"limit_id": "CODEX", "primary": win(10.0, 300)}));
    assert_eq!(r.0, Some(10.0));
}

#[test]
fn five_hour_tolerance_includes_285_and_315() {
    assert_eq!(ingest_limits(primary(win(10.0, 285))).0, Some(10.0));
    assert_eq!(ingest_limits(primary(win(10.0, 315))).0, Some(10.0));
}

#[test]
fn five_hour_tolerance_excludes_284_and_316() {
    assert_eq!(ingest_limits(primary(win(10.0, 284))).0, None);
    assert_eq!(ingest_limits(primary(win(10.0, 316))).0, None);
}

#[test]
fn a_window_without_resets_at_is_kept_with_no_reset_time() {
    let r = ingest_limits(primary(
        json!({"used_percent": 20.0, "window_minutes": 300}),
    ));
    assert_eq!((r.0, r.1), (Some(20.0), None));
}

#[test]
fn a_window_without_used_percent_is_skipped() {
    let r = ingest_limits(primary(json!({"window_minutes": 300, "resets_at": RESET})));
    assert_eq!((r.0, r.1), (None, None));
}

#[test]
fn a_window_without_window_minutes_is_skipped() {
    let r = ingest_limits(primary(json!({"used_percent": 20.0, "resets_at": RESET})));
    assert_eq!((r.0, r.1), (None, None));
}
