use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

// Shape recorded from `codex app-server` 0.172.0: `hooks/list` returns `data[].hooks[]` with the
// handler fields flattened into the hook object and camelCase event names.
fn hook(event: &str, command: &str, enabled: bool, trust: &str) -> Value {
    json!({
        "key": format!("/fake/home/.codex/hooks.json:{event}:0:0"),
        "eventName": event,
        "handlerType": "command",
        "command": command,
        "async": true,
        "matcher": null,
        "timeoutSec": 600,
        "statusMessage": null,
        "additionalContextLimit": null,
        "sourcePath": "/fake/home/.codex/hooks.json",
        "source": "user",
        "pluginId": null,
        "environmentId": null,
        "displayOrder": 0,
        "enabled": enabled,
        "isManaged": trust == "managed",
        "currentHash": "sha256:00",
        "trustStatus": trust,
    })
}

fn nergal(event: &str) -> Value {
    nergal_with(event, true, "trusted")
}

fn nergal_with(event: &str, enabled: bool, trust: &str) -> Value {
    let command = match event {
        "userPromptSubmit" => "nergal hook inject-edits",
        "preToolUse" => "nergal hook send pre-tool",
        "stop" => "nergal hook send stop",
        _ => "nergal hook send session-start",
    };
    hook(event, command, enabled, trust)
}

fn listing(hooks: Vec<Value>) -> Value {
    json!({ "data": [{ "cwd": "/fake/home", "hooks": hooks, "warnings": [], "errors": [] }] })
}

fn busy_set() -> Vec<Value> {
    vec![
        nergal("userPromptSubmit"),
        nergal("preToolUse"),
        nergal("stop"),
    ]
}

fn busy_set_plus(extra: Vec<Value>) -> Vec<Value> {
    let mut hooks = busy_set();
    hooks.extend(extra);
    hooks
}

#[test]
fn classify_maps_each_listing_to_the_status_the_user_should_see() {
    let other_untrusted = hook("stop", "echo other", false, "untrusted");
    let lookalike = hook("stop", "sh -c 'nergal hook send stop'", true, "untrusted");
    let cases: Vec<(&str, Value, HookStatus)> = vec![
        (
            "busy set trusted and enabled",
            listing(busy_set()),
            HookStatus::Ok,
        ),
        (
            "extra trusted nergal hooks",
            listing(busy_set_plus(vec![nergal("sessionStart")])),
            HookStatus::Ok,
        ),
        (
            "non-nergal hooks are ignored even when untrusted or disabled",
            listing(busy_set_plus(vec![
                other_untrusted.clone(),
                lookalike.clone(),
            ])),
            HookStatus::Ok,
        ),
        (
            "an untrusted nergal hook",
            listing(busy_set_plus(vec![nergal_with(
                "sessionStart",
                true,
                "untrusted",
            )])),
            HookStatus::NeedsAttention,
        ),
        (
            "a modified busy-signal hook",
            listing(vec![
                nergal("userPromptSubmit"),
                nergal("preToolUse"),
                nergal_with("stop", true, "modified"),
            ]),
            HookStatus::NeedsAttention,
        ),
        (
            "a busy-signal hook disabled",
            listing(vec![
                nergal("userPromptSubmit"),
                nergal_with("preToolUse", false, "trusted"),
                nergal("stop"),
            ]),
            HookStatus::NeedsAttention,
        ),
        (
            "stop missing while other nergal hooks exist",
            listing(vec![nergal("userPromptSubmit"), nergal("preToolUse")]),
            HookStatus::NeedsAttention,
        ),
        (
            "user prompt submit missing while other nergal hooks exist",
            listing(vec![nergal("preToolUse"), nergal("stop")]),
            HookStatus::NeedsAttention,
        ),
        ("empty listing", listing(vec![]), HookStatus::Unknown),
        (
            "no data entries",
            json!({ "data": [] }),
            HookStatus::Unknown,
        ),
        (
            "managed hooks only",
            listing(vec![hook("stop", "corp-audit stop", true, "managed")]),
            HookStatus::Unknown,
        ),
        (
            "no nergal entry among other hooks",
            listing(vec![other_untrusted, lookalike]),
            HookStatus::Unknown,
        ),
        ("null result", Value::Null, HookStatus::Unknown),
        (
            "data is not an array",
            json!({ "data": "x" }),
            HookStatus::Unknown,
        ),
        (
            "hooks is not an array",
            json!({ "data": [{ "cwd": "/fake/home", "hooks": "nope" }] }),
            HookStatus::Unknown,
        ),
    ];
    for (name, input, expected) in cases {
        assert_eq!(classify(&input), expected, "{name}");
    }
}

#[test]
fn a_feature_reported_off_needs_attention_and_unreported_or_on_keeps_the_listing_status() {
    let ok = listing(busy_set());
    let cases = [
        ("feature off", Some(false), HookStatus::NeedsAttention),
        ("feature on", Some(true), HookStatus::Ok),
        ("feature state not reported", None, HookStatus::Ok),
    ];
    for (name, feature, expected) in cases {
        assert_eq!(classify_with_feature(&ok, feature), expected, "{name}");
    }
}

#[test]
fn the_hooks_feature_state_is_read_from_the_experimental_feature_list() {
    let entry = |name: &str, enabled: bool| json!({ "name": name, "enabled": enabled, "defaultEnabled": true, "stage": "stable" });
    let cases = [
        (
            "hooks on",
            json!({ "data": [entry("memories", false), entry("hooks", true)] }),
            Some(true),
        ),
        (
            "hooks off",
            json!({ "data": [entry("hooks", false)] }),
            Some(false),
        ),
        (
            "other feature named like hooks",
            json!({ "data": [entry("plugin_hooks", false)] }),
            None,
        ),
        ("malformed", json!({ "data": "x" }), None),
    ];
    for (name, input, expected) in cases {
        assert_eq!(hooks_feature_enabled(&input), expected, "{name}");
    }
}

#[cfg(unix)]
mod probe_with_fake_binary {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    const SHORT: Duration = Duration::from_millis(400);

    fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(
            &path,
            format!("#!/bin/sh\n[ \"$NERGAL_EXEC_PROBE\" = 1 ] && exit 0\n{body}\n"),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        wait_until_executable(&path);
        path
    }

    // A concurrent test's fork can briefly inherit this thread's write handle, and exec of a file
    // open for writing fails with ETXTBSY until that child execs. Renaming does not help (same
    // inode), so wait it out here instead of letting the probe under test see a spawn failure.
    fn wait_until_executable(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match std::process::Command::new(path)
                .env("NERGAL_EXEC_PROBE", "1")
                .status()
            {
                Err(e) if e.raw_os_error() == Some(26) && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => return,
            }
        }
    }

    // Answers the three requests the probe is allowed to send, echoing each request id.
    fn fake_app_server(dir: &Path, hooks: &Value, features: &Value) -> PathBuf {
        std::fs::write(dir.join("hooks.json"), hooks.to_string()).unwrap();
        std::fs::write(dir.join("features.json"), features.to_string()).unwrap();
        let body = format!(
            r#"while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) printf '{{"id":%s,"result":{{"userAgent":"fake"}}}}\n' "$id" ;;
    *'"hooks/list"'*) printf '{{"id":%s,"result":' "$id"; cat "{d}/hooks.json"; printf '}}\n' ;;
    *'"experimentalFeature/list"'*) printf '{{"id":%s,"result":' "$id"; cat "{d}/features.json"; printf '}}\n' ;;
  esac
done"#,
            d = dir.display()
        );
        write_script(dir, "codex", &body)
    }

    fn features(hooks_enabled: bool) -> Value {
        json!({ "data": [{ "name": "hooks", "enabled": hooks_enabled, "defaultEnabled": true, "stage": "stable" }] })
    }

    #[test]
    fn a_healthy_fake_app_server_probes_ok() {
        let dir = tempfile::tempdir().unwrap();
        let bin = fake_app_server(dir.path(), &listing(busy_set()), &features(true));

        assert_eq!(
            probe(&bin, Path::new("/fake/home"), Duration::from_secs(5)),
            HookStatus::Ok
        );
    }

    #[test]
    fn an_untrusted_nergal_hook_in_the_fake_app_server_probes_needs_attention() {
        let dir = tempfile::tempdir().unwrap();
        let hooks = listing(busy_set_plus(vec![nergal_with(
            "sessionStart",
            true,
            "untrusted",
        )]));
        let bin = fake_app_server(dir.path(), &hooks, &features(true));

        assert_eq!(
            probe(&bin, Path::new("/fake/home"), Duration::from_secs(5)),
            HookStatus::NeedsAttention
        );
    }

    #[test]
    fn the_feature_reported_off_by_the_fake_app_server_probes_needs_attention() {
        let dir = tempfile::tempdir().unwrap();
        let bin = fake_app_server(dir.path(), &listing(busy_set()), &features(false));

        assert_eq!(
            probe(&bin, Path::new("/fake/home"), Duration::from_secs(5)),
            HookStatus::NeedsAttention
        );
    }

    #[test]
    fn a_missing_binary_probes_unknown() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(
            probe(
                &dir.path().join("no-such-codex"),
                Path::new("/fake/home"),
                SHORT
            ),
            HookStatus::Unknown
        );
    }

    #[test]
    fn a_binary_that_exits_with_an_error_probes_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let bin = write_script(dir.path(), "codex", "exit 1");

        assert_eq!(
            probe(&bin, Path::new("/fake/home"), SHORT),
            HookStatus::Unknown
        );
    }

    #[test]
    fn a_silent_binary_is_killed_at_the_timeout_and_the_probe_returns_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let bin = write_script(
            dir.path(),
            "codex",
            &format!("echo $$ > \"{}\"\nexec sleep 30", pid_file.display()),
        );

        // Leaves a loaded machine room to reach `echo $$` before the timeout kill, so the test
        // never judges a child that was killed before it ran.
        let timeout = Duration::from_secs(2);
        let started = Instant::now();
        let status = probe(&bin, Path::new("/fake/home"), timeout);
        let elapsed = started.elapsed();

        assert_eq!(status, HookStatus::Unknown);
        assert!(
            elapsed < Duration::from_secs(6),
            "probe waited {elapsed:?} on a 2 s timeout"
        );
        let pid = std::fs::read_to_string(&pid_file).expect("the probe never started the binary");
        assert!(
            !Path::new("/proc").join(pid.trim()).exists() || cfg!(not(target_os = "linux")),
            "the silent child {} is still running",
            pid.trim()
        );
    }
}

fn counting_runner() -> (
    Arc<ProbeRunner>,
    Arc<AtomicUsize>,
    mpsc::Receiver<()>,
    mpsc::Sender<()>,
) {
    let runs = Arc::new(AtomicUsize::new(0));
    let (started_tx, started_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let release_rx = Arc::new(Mutex::new(release_rx));
    let job_runs = runs.clone();
    let job: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let previous = job_runs.fetch_add(1, Ordering::SeqCst);
        if previous == 0 {
            let _ = started_tx.send(());
            let _ = release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10));
        }
    });
    (
        Arc::new(ProbeRunner::new(job)),
        runs,
        started_rx,
        release_tx,
    )
}

#[test]
fn requests_that_arrive_while_a_probe_runs_fold_into_one_rerun() {
    let (runner, runs, started, release) = counting_runner();
    let first = {
        let runner = runner.clone();
        std::thread::spawn(move || runner.request())
    };
    started
        .recv_timeout(Duration::from_secs(5))
        .expect("the first probe never started");

    let burst: Vec<_> = (0..8)
        .map(|_| {
            let runner = runner.clone();
            std::thread::spawn(move || runner.request())
        })
        .collect();
    for handle in burst {
        handle.join().unwrap();
    }
    release.send(()).unwrap();
    first.join().unwrap();

    assert_eq!(
        runs.load(Ordering::SeqCst),
        2,
        "one run plus one folded rerun"
    );
}
