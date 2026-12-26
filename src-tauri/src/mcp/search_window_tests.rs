use serde_json::{Value, json};

use super::search_sessions_within;
use crate::mcp::search_window_support::*;

const IGNORED: &str = "The history window is 0 (live sessions only), so days_back was ignored.";

#[test]
fn a_wider_window_finds_an_older_session() {
    let env = env_with_window(7);
    add(
        &env.ctx,
        past("s1", Some("Built the quake terminal"), 30 * DAY),
    );

    let narrow = search_sessions_within(&env.ctx, "quake", None, 7).unwrap();
    let wide = search_sessions_within(&env.ctx, "quake", Some(60), 7).unwrap();

    assert_eq!(ids(&wide), ["s1"]);
    assert_eq!(wide["total"], json!(1));
    assert_eq!(wide["window_days"], json!(60));
    assert_eq!(wide["skipped_without_summary"], json!(0));
    assert_eq!(ids(&narrow), [] as [&str; 0]);
    assert_eq!(narrow.get("total"), None::<&Value>);
    assert_eq!(narrow.get("window_days"), None::<&Value>);
}

#[test]
fn days_back_never_narrows_the_window() {
    let env = env_with_window(7);
    add(&env.ctx, past("s1", Some("Fixed the toast"), 5 * DAY));

    let found = search_sessions_within(&env.ctx, "toast", Some(1), 7).unwrap();

    assert_eq!(ids(&found), ["s1"]);
    assert_eq!(found["window_days"], json!(7));
}

#[test]
fn a_window_of_0_stays_live_only() {
    let env = env_with_window(0);
    add(&env.ctx, past("s1", Some("Fixed the toast"), MINUTE));
    add(&env.ctx, past("s2", Some("Fixed the toast"), HOUR));
    env.ctx.agents.mark_live("s1", "pty-window-0");

    let found = search_sessions_within(&env.ctx, "toast", Some(30), 0).unwrap();

    assert_eq!(ids(&found), ["s1"]);
    assert_eq!(found["window_days"], json!(0));
    let note = found["note"].as_str().unwrap();
    assert!(note.contains(IGNORED), "{note}");
}

#[test]
fn a_widened_answer_is_capped_and_counts_sessions_without_a_summary() {
    let env = env_with_window(7);
    for n in 1..=25 {
        let name = format!("toast-{n:02}");
        add(&env.ctx, past(&name, Some("Worked on the panel"), HOUR));
    }
    for n in 1..=3 {
        let name = format!("other-{n}");
        add(&env.ctx, past(&name, None, HOUR));
    }

    let found = search_sessions_within(&env.ctx, "toast", Some(30), 7).unwrap();

    assert_eq!(ids(&found).len(), 20);
    assert_eq!(found["total"], json!(25));
    assert_eq!(found["skipped_without_summary"], json!(3));
}

#[test]
fn a_widened_empty_query_keeps_the_most_recent_sessions() {
    let env = env_with_window(7);
    for n in 1..=25u64 {
        let name = format!("s{n:02}");
        add(
            &env.ctx,
            Past {
                updated_ago: n * MINUTE,
                created_at: n,
                ..past(&name, None, (26 - n) * HOUR)
            },
        );
    }

    let found = search_sessions_within(&env.ctx, "", Some(30), 7).unwrap();

    let newest_first: Vec<String> = (6..=25).rev().map(|n| format!("s{n:02}")).collect();
    assert_eq!(ids(&found), newest_first);
    assert_eq!(found["total"], json!(25));
}
