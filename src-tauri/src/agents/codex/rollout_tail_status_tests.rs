use super::*;
use serde_json::json;

const NOW: u64 = 1_764_000_000;

#[derive(Debug, PartialEq)]
struct Snap {
    context_used_pct: Option<f64>,
    context_window_size: Option<u64>,
    rate_5h_pct: Option<f64>,
    rate_5h_resets_at: Option<u64>,
    rate_7d_pct: Option<f64>,
    rate_7d_resets_at: Option<u64>,
}

fn acc() -> StatusAcc {
    StatusAcc::new("sess-1".into(), 1000)
}

fn snap(ev: Option<HookEvent>) -> Snap {
    match ev {
        Some(HookEvent::AgentStatus {
            context_used_pct,
            context_window_size,
            rate_5h_pct,
            rate_5h_resets_at,
            rate_7d_pct,
            rate_7d_resets_at,
            ..
        }) => Snap {
            context_used_pct,
            context_window_size,
            rate_5h_pct,
            rate_5h_resets_at,
            rate_7d_pct,
            rate_7d_resets_at,
        },
        other => panic!("expected AgentStatus, got {other:?}"),
    }
}

fn no_rates() -> (Option<f64>, Option<u64>, Option<f64>, Option<u64>) {
    (None, None, None, None)
}

fn rates(s: &Snap) -> (Option<f64>, Option<u64>, Option<f64>, Option<u64>) {
    (
        s.rate_5h_pct,
        s.rate_5h_resets_at,
        s.rate_7d_pct,
        s.rate_7d_resets_at,
    )
}

fn info(last: u64, total: u64, window: u64) -> serde_json::Value {
    json!({
        "total_token_usage": {"total_tokens": total},
        "last_token_usage": {"total_tokens": last},
        "model_context_window": window,
    })
}

fn win(pct: f64, minutes: u64, resets_at: u64) -> serde_json::Value {
    json!({"used_percent": pct, "window_minutes": minutes, "resets_at": resets_at})
}

fn limits(
    limit_id: &str,
    primary: serde_json::Value,
    secondary: serde_json::Value,
) -> serde_json::Value {
    json!({"limit_id": limit_id, "primary": primary, "secondary": secondary})
}

fn token_count(info: Option<serde_json::Value>, rate_limits: Option<serde_json::Value>) -> String {
    let mut payload = json!({"type": "token_count"});
    if let Some(i) = info {
        payload["info"] = i;
    }
    if let Some(r) = rate_limits {
        payload["rate_limits"] = r;
    }
    json!({"type": "event_msg", "payload": payload}).to_string()
}

#[test]
fn context_usage_ignores_the_cumulative_session_total() {
    let mut a = acc();
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 500_000, 112_000)), None),
        NOW,
    ));
    assert_eq!(s.context_used_pct, Some(25.0));
    assert_eq!(s.context_window_size, Some(112_000));
}

#[test]
fn context_below_the_baseline_reads_as_zero() {
    let mut a = acc();
    let s = snap(a.ingest(&token_count(Some(info(8_000, 8_000, 112_000)), None), NOW));
    assert_eq!(s.context_used_pct, Some(0.0));
}

#[test]
fn a_window_at_or_below_the_baseline_gives_no_percentage() {
    let mut a = acc();
    let s = snap(a.ingest(&token_count(Some(info(5_000, 5_000, 12_000)), None), NOW));
    assert_eq!(s.context_used_pct, None);
    assert_eq!(s.context_window_size, Some(12_000));
}

#[test]
fn windows_are_matched_by_length_not_by_position() {
    let mut a = acc();
    let rl = limits(
        "codex",
        win(42.0, 10_080, 1_764_900_000),
        win(7.5, 300, 1_764_500_000),
    );
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(rl)),
        NOW,
    ));
    assert_eq!(
        rates(&s),
        (
            Some(7.5),
            Some(1_764_500_000),
            Some(42.0),
            Some(1_764_900_000)
        )
    );
}

#[test]
fn a_window_of_another_length_is_ignored() {
    let mut a = acc();
    let first = limits("codex", win(7.5, 300, 1_764_500_000), json!(null));
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(first)),
        NOW,
    ));
    assert_eq!(s.rate_5h_pct, Some(7.5));

    let second = limits("codex", win(30.0, 43_200, 1_766_000_000), json!(null));
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(second)),
        NOW,
    ));
    assert_eq!(rates(&s), no_rates());
}

#[test]
fn a_rate_limit_only_record_updates_the_rate_cells_and_keeps_the_context() {
    let mut a = acc();
    a.ingest(&token_count(Some(info(37_000, 37_000, 112_000)), None), NOW);
    let rl = limits("codex", win(12.0, 300, 1_764_500_000), json!(null));
    let line = json!({"type": "event_msg", "payload": {
        "type": "token_count", "info": null, "rate_limits": rl,
    }})
    .to_string();
    let s = snap(a.ingest(&line, NOW));
    assert_eq!(s.rate_5h_pct, Some(12.0));
    assert_eq!(s.rate_5h_resets_at, Some(1_764_500_000));
    assert_eq!(s.context_used_pct, Some(25.0));
    assert_eq!(s.context_window_size, Some(112_000));
}

#[test]
fn a_record_without_an_info_key_still_emits_the_rate_cells() {
    let mut a = acc();
    let rl = limits("codex", json!(null), win(42.0, 10_080, 1_764_900_000));
    let s = snap(a.ingest(&token_count(None, Some(rl)), NOW));
    assert_eq!(s.rate_7d_pct, Some(42.0));
    assert_eq!(s.rate_7d_resets_at, Some(1_764_900_000));
}

#[test]
fn null_rate_limits_leaves_the_rate_cells_empty() {
    let mut a = acc();
    let rl = limits(
        "codex",
        win(7.5, 300, 1_764_500_000),
        win(42.0, 10_080, 1_764_900_000),
    );
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(rl)),
        NOW,
    ));
    assert_eq!(s.rate_5h_pct, Some(7.5));
    assert_eq!(s.rate_7d_pct, Some(42.0));

    let line = json!({"type": "event_msg", "payload": {
        "type": "token_count",
        "info": info(37_000, 37_000, 112_000),
        "rate_limits": null,
    }})
    .to_string();
    let s = snap(a.ingest(&line, NOW));
    assert_eq!(rates(&s), no_rates());
    assert_eq!(s.context_used_pct, Some(25.0));
}

#[test]
fn a_non_codex_limit_snapshot_keeps_the_codex_values() {
    let mut a = acc();
    let codex = limits("codex", win(7.5, 300, 1_764_500_000), json!(null));
    a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(codex)),
        NOW,
    );

    let other = limits("codex_other", win(90.0, 300, 1_764_600_000), json!(null));
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(other)),
        NOW,
    ));
    assert_eq!(s.rate_5h_pct, Some(7.5));
    assert_eq!(s.rate_5h_resets_at, Some(1_764_500_000));
}

#[test]
fn a_window_whose_reset_already_passed_is_absent() {
    let mut a = acc();
    let rl = limits(
        "codex",
        win(80.0, 300, 1_763_990_000),
        win(42.0, 10_080, 1_764_900_000),
    );
    let s = snap(a.ingest(
        &token_count(Some(info(37_000, 37_000, 112_000)), Some(rl)),
        NOW,
    ));
    assert_eq!(s.rate_5h_pct, None);
    assert_eq!(s.rate_5h_resets_at, None);
    assert_eq!(s.rate_7d_pct, Some(42.0));
    assert_eq!(s.rate_7d_resets_at, Some(1_764_900_000));
}
