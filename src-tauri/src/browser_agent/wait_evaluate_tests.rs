use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::drop_probe_host::DropProbeHost;
use super::fake_host::{Load, Reply, Rig, ScriptedCall, rig_on, snapshot_raw};
use super::host::HostError;
use super::runner::run_tool;
use crate::ctl::cancel::CancelToken;

const NOT_MET: &str = r#"{"ok":true,"met":false}"#;
const MET: &str = r#"{"ok":true,"met":true}"#;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn script_not_met(rig: &Rig, polls: usize) {
    for _ in 0..polls {
        rig.fake.script(ScriptedCall::json(NOT_MET));
    }
}

fn waited_ms(reply: &Reply) -> u64 {
    reply.body["waited_ms"].as_u64().unwrap_or(u64::MAX)
}

fn find_queries(rig: &Rig) -> Vec<Value> {
    rig.fake
        .engine_calls()
        .iter()
        .map(|(_, call)| call.args["query"].clone())
        .collect()
}

#[tokio::test(start_paused = true)]
async fn wait_for_text() {
    let rig = rig_on();
    script_not_met(&rig, 5);
    rig.fake.script(ScriptedCall::json(MET));

    let reply = rig
        .tool("browser_wait", json!({"text": "Done", "ms": 5000}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    let waited = waited_ms(&reply);
    assert!((1200..=1700).contains(&waited), "{waited}");
    assert_eq!(find_queries(&rig)[0]["text"], "Done");
}

#[tokio::test(start_paused = true)]
async fn wait_for_text_to_go() {
    let rig = rig_on();
    script_not_met(&rig, 3);
    rig.fake.script(ScriptedCall::json(MET));

    let reply = rig
        .tool("browser_wait", json!({"text_gone": "Loading", "ms": 5000}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    let queries = find_queries(&rig);
    assert_eq!(queries.len(), 4);
    assert_eq!(queries[0]["text_gone"], "Loading");
    assert_eq!(queries[0]["text"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn wait_for_an_element() {
    let rig = rig_on();
    script_not_met(&rig, 3);
    rig.fake.script(ScriptedCall::json(MET));

    let reply = rig
        .tool("browser_wait", json!({"selector": "#result", "ms": 5000}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(find_queries(&rig)[0]["selector"], "#result");
}

#[tokio::test(start_paused = true)]
async fn wait_for_a_navigation() {
    let rig = rig_on();
    let loading = {
        let fake = rig.fake.clone();
        async move {
            tokio::time::sleep(millis(500)).await;
            fake.bump_load("bt-1");
        }
    };

    let (reply, ()) = tokio::join!(
        rig.tool("browser_wait", json!({"load": true, "ms": 10000})),
        loading
    );

    assert!(!reply.is_error, "{:?}", reply.body);
    let waited = waited_ms(&reply);
    assert!((500..=800).contains(&waited), "{waited}");
    assert!(
        rig.fake.engine_calls().is_empty(),
        "a load wait polls the load counters, not the page"
    );
}

#[tokio::test(start_paused = true)]
async fn wait_for_a_navigation_that_already_finished() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::json(&snapshot_raw()));
    let snapshot = rig.tool("browser_snapshot", json!({})).await;
    assert!(!snapshot.is_error, "{:?}", snapshot.body);
    rig.fake.bump_load("bt-1");
    tokio::time::sleep(millis(400)).await;

    let started = Instant::now();
    let reply = rig
        .tool("browser_wait", json!({"load": true, "ms": 10000}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert!(started.elapsed() < millis(250), "{:?}", started.elapsed());
    assert!(waited_ms(&reply) < 250);
}

#[tokio::test(start_paused = true)]
async fn wait_times_out() {
    let rig = rig_on();

    let started = Instant::now();
    let reply = rig
        .tool("browser_wait", json!({"text": "never appears", "ms": 1000}))
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "wait_timeout");
    let took = started.elapsed();
    assert!(took >= secs(1) && took < millis(1500), "{took:?}");
}

#[tokio::test(start_paused = true)]
async fn a_load_wait_with_no_new_load_times_out() {
    let rig = rig_on();

    let reply = rig
        .tool("browser_wait", json!({"load": true, "ms": 1000}))
        .await;

    assert_eq!(reply.reason(), "wait_timeout");
}

#[tokio::test(start_paused = true)]
async fn evaluate_returns_a_json_value() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::json(r#"{"title":"Orders","links":3}"#));

    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "return {title: document.title, links: document.links.length}"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["untrusted"], true);
    assert_eq!(reply.body["result"], json!({"title": "Orders", "links": 3}));
}

#[tokio::test(start_paused = true)]
async fn a_trailing_line_comment_reaches_the_engine_unchanged() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::json("2"));

    let reply = rig
        .tool("browser_evaluate", json!({"code": "return 1 + 1 // add"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["result"], 2);
    let calls = rig.fake.engine_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1.body, "return 1 + 1 // add");
    assert_eq!(calls[0].1.args, json!({}));
}

#[tokio::test(start_paused = true)]
async fn a_promise_is_awaited() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::json("42").after(millis(500)));

    let started = Instant::now();
    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "return new Promise(r => setTimeout(() => r(42), 500))"}),
        )
        .await;

    assert_eq!(reply.body["result"], 42);
    let took = started.elapsed();
    assert!(took >= millis(500) && took < millis(1000), "{took:?}");
}

#[tokio::test(start_paused = true)]
async fn a_promise_that_never_settles_returns_page_unresponsive_about_at_timeout_ms() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::hangs());

    let started = Instant::now();
    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "return new Promise(() => {})", "timeout_ms": 1000}),
        )
        .await;

    assert_eq!(reply.reason(), "page_unresponsive");
    let took = started.elapsed();
    assert!(
        took >= secs(1) && took < secs(2),
        "the call ends at timeout_ms, not at the 2 second backstop: {took:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn the_engine_call_is_cancelled_when_the_timeout_fires() {
    let rig = rig_on();
    let probe = DropProbeHost::new(rig.fake.clone());
    rig.fake.script(ScriptedCall::hangs());

    let started = Instant::now();
    let out = run_tool(
        &*probe,
        "s1",
        "browser_evaluate",
        &json!({"code": "return new Promise(() => {})", "timeout_ms": 1000}),
        &mut CancelToken::never(),
    )
    .await;

    let error = out.expect_err("the call must time out");
    assert_eq!(error.reason, "page_unresponsive");
    assert_eq!(
        probe.dropped_calls(),
        1,
        "the engine call is dropped, not left to run for an hour"
    );
    assert!(started.elapsed() < secs(2), "{:?}", started.elapsed());
}

#[tokio::test(start_paused = true)]
async fn an_exception_is_a_script_error_with_its_message() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::fail(HostError::Engine("nope".into())));

    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "throw new Error('nope')"}),
        )
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "script_error");
    assert!(reply.message().contains("nope"), "{}", reply.message());
}

#[tokio::test(start_paused = true)]
async fn a_syntax_error_is_a_script_error_that_starts_with_syntax_error() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::fail(HostError::Engine(
        "SyntaxError: Unexpected end of script".into(),
    )));

    let reply = rig
        .tool("browser_evaluate", json!({"code": "return ("}))
        .await;

    assert_eq!(reply.reason(), "script_error");
    assert!(
        reply.message().starts_with("SyntaxError"),
        "{}",
        reply.message()
    );
}

#[tokio::test(start_paused = true)]
async fn exception_and_syntax_error() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::fail(HostError::Engine("nope".into())));
    rig.fake.script(ScriptedCall::fail(HostError::Engine(
        "SyntaxError: Unexpected end of script".into(),
    )));

    let thrown = rig
        .tool(
            "browser_evaluate",
            json!({"code": "throw new Error('nope')"}),
        )
        .await;
    let broken = rig
        .tool("browser_evaluate", json!({"code": "return ("}))
        .await;

    assert_eq!(thrown.reason(), "script_error");
    assert!(thrown.message().contains("nope"), "{}", thrown.message());
    assert_eq!(broken.reason(), "script_error");
    assert!(
        broken.message().starts_with("SyntaxError"),
        "{}",
        broken.message()
    );
}

#[tokio::test(start_paused = true)]
async fn an_unserializable_value_is_a_script_error() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::fail(HostError::Engine(
        "the returned value cannot be serialized to JSON".into(),
    )));

    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "const a = {}; a.a = a; return a"}),
        )
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "script_error");
}

#[tokio::test(start_paused = true)]
async fn an_undefined_result_is_null() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall {
        delay: Duration::ZERO,
        effect: None,
        result: Ok(super::host::EngineValue::Undefined),
    });

    let reply = rig
        .tool("browser_evaluate", json!({"code": "document.title.length"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["untrusted"], true);
    assert_eq!(reply.body["result"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn a_result_above_64_kib_is_cut_and_still_parses_around_it() {
    let rig = rig_on();
    let big = format!("\"{}\"", "x".repeat(100 * 1024));
    rig.fake.script(ScriptedCall::json(&big));

    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "return 'x'.repeat(102400)"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["truncated"], true);
    assert_eq!(reply.body["result"].as_str().map(str::len), Some(64 * 1024));
}

#[tokio::test(start_paused = true)]
async fn evaluate_waits_for_the_first_commit() {
    let rig = rig_on();
    rig.fake.shared_arc().set_mirror(
        "s1",
        super::tabs::Mirror {
            active_tab_id: Some("bt-5".into()),
            tabs: vec![super::tabs::MirrorTab {
                tab_id: "bt-5".into(),
                url: "http://localhost:8765/page".into(),
                title: String::new(),
                render: super::tabs::Render::Webview,
            }],
        },
    );
    rig.fake
        .script(ScriptedCall::json("\"http://localhost:8765/page\""));
    let committing = {
        let fake = rig.fake.clone();
        async move {
            tokio::time::sleep(secs(1)).await;
            fake.bump_load("bt-5");
        }
    };

    let started = Instant::now();
    let (reply, ()) = tokio::join!(
        rig.tool("browser_evaluate", json!({"code": "return location.href"})),
        committing
    );

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["result"], "http://localhost:8765/page");
    assert!(started.elapsed() >= secs(1));
    let calls = rig.fake.engine_calls();
    assert_eq!(calls.len(), 1, "no engine call ran before the commit");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_never_commits_returns_page_unresponsive_after_five_seconds() {
    let rig = rig_on();
    rig.fake.shared_arc().set_mirror(
        "s1",
        super::tabs::Mirror {
            active_tab_id: Some("bt-5".into()),
            tabs: vec![super::tabs::MirrorTab {
                tab_id: "bt-5".into(),
                url: "http://localhost:8765/hang".into(),
                title: String::new(),
                render: super::tabs::Render::Webview,
            }],
        },
    );

    let started = Instant::now();
    let reply = rig
        .tool("browser_evaluate", json!({"code": "return location.href"}))
        .await;

    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(
        reply
            .message()
            .contains("the page did not commit a document within 5 seconds"),
        "{}",
        reply.message()
    );
    let took = started.elapsed();
    assert!(took >= secs(5) && took < secs(6), "{took:?}");
    assert!(rig.fake.engine_calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_page_still_loading_after_its_commit_still_lets_evaluate_run() {
    let rig = rig_on();
    rig.fake.set_load(Load::CommitOnly);
    let navigated = rig
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/slow"}),
        )
        .await;
    assert_eq!(navigated.body["loaded"], false, "{:?}", navigated.body);
    rig.fake.script(ScriptedCall::json("2"));

    let reply = rig
        .tool("browser_evaluate", json!({"code": "return 1 + 1"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["result"], 2);
}

#[tokio::test(start_paused = true)]
async fn agent_text_is_data_not_script() {
    let rig = rig_on();
    let hostile = "\"); alert(1); (\u{2028}";

    let typed = rig
        .tool("browser_type", json!({"ref": "e1", "text": hostile}))
        .await;
    let waited = rig
        .tool("browser_wait", json!({"text": hostile, "ms": 300}))
        .await;

    assert!(!typed.is_error, "{:?}", typed.body);
    assert_eq!(waited.reason(), "wait_timeout");
    let calls = rig.fake.engine_calls();
    assert!(calls.len() >= 2);
    for (_, call) in &calls {
        assert!(!call.body.contains("alert(1)"), "{}", call.body);
        assert!(!call.body.contains('\u{2028}'), "{}", call.body);
        assert!(
            call.args.to_string().contains("alert(1)"),
            "the text travels as an argument: {}",
            call.args
        );
    }
}

fn is_call_of(source: &str, name: &str) -> bool {
    let needle = format!("{name}(");
    source.match_indices(&needle).any(|(at, _)| {
        !source[..at]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric() || before == '_')
    })
}

#[test]
fn a_csp_page_does_not_block_evaluate() {
    for (name, source) in [
        ("runtime.js", include_str!("runtime.js")),
        ("console.js", include_str!("console.js")),
        ("calls.rs", include_str!("calls.rs")),
    ] {
        assert!(!source.contains("__TAURI"), "{name} mentions __TAURI");
        assert!(!is_call_of(source, "invoke"), "{name} calls invoke(");
    }
    let calls = include_str!("calls.rs");
    assert!(!is_call_of(calls, "eval"), "calls.rs calls eval(");
    assert!(
        !calls.contains("new Function("),
        "calls.rs builds a Function"
    );
}

#[test]
fn the_scan_tells_a_call_from_a_longer_name() {
    assert!(is_call_of("x = eval(code)", "eval"));
    assert!(!is_call_of("fn retrieval(x)", "eval"));
    assert!(!is_call_of("fn shape_evaluate(x)", "eval"));
}
