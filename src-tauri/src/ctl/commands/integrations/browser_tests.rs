use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use super::ports::{ContainerInfo, PortOwnerInfo};
use super::support::Ig;
use crate::ctl::commands::git_files_support::{ON, caller, reason};
use crate::ctl::fake_host::{ConfirmStep, FakeProc};
use crate::ctl::host::ConfirmOutcome;
use crate::mcp::CallerInfo;

const DEV_PORT: u16 = 1420;
const SERVER_PORT: u16 = 5173;

fn owner(pid: u32, start: u64) -> PortOwnerInfo {
    PortOwnerInfo {
        pid,
        start_time: Some(start),
        label: "vite".into(),
        project: Some("app".into()),
    }
}

fn contains_number(value: &Value, wanted: u16) -> bool {
    match value {
        Value::Number(n) => n.as_u64() == Some(u64::from(wanted)),
        Value::Array(items) => items.iter().any(|item| contains_number(item, wanted)),
        Value::Object(map) => map.values().any(|item| contains_number(item, wanted)),
        _ => false,
    }
}

fn dev_world() -> Ig {
    let ig = Ig::new(ON);
    ig.fake.process.listen(SERVER_PORT, owner(4100, 77));
    ig.fake.process.listen(DEV_PORT, owner(4300, 88));
    ig.fake.app.serve_dev_frontend_on(Some(DEV_PORT));
    ig
}

fn kill(port: u16) -> Value {
    json!({"port": port})
}

fn dialog_text(ig: &Ig) -> String {
    ig.gf
        .details(0)
        .into_iter()
        .map(|(label, value)| format!("{label}={value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn a_script_scheme_is_rejected_and_a_web_url_is_normalized() {
    let ig = Ig::new(ON);

    let script = ig
        .run(
            &caller("S1"),
            "browser.validate-url",
            json!({"url": "javascript:alert(1)"}),
        )
        .await;
    let web = ig
        .run(
            &caller("S1"),
            "browser.validate-url",
            json!({"url": "https://example.com"}),
        )
        .await;

    assert_eq!(reason(&script), "invalid_url", "{script}");
    assert_eq!(web["ok"], true, "{web}");
    assert!(
        web["result"].to_string().contains("https://example.com/"),
        "{web}"
    );
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn the_app_dev_port_is_hidden_from_the_list_and_the_info() {
    let ig = dev_world();

    let listed = ig.run(&caller("S1"), "browser.ports", json!({})).await;
    let info = ig
        .run(
            &caller("S1"),
            "browser.port-info",
            json!({"port": DEV_PORT}),
        )
        .await;
    let other = ig
        .run(
            &caller("S1"),
            "browser.port-info",
            json!({"port": SERVER_PORT}),
        )
        .await;

    assert_eq!(listed["ok"], true, "{listed}");
    assert!(contains_number(&listed["result"], SERVER_PORT), "{listed}");
    assert!(!contains_number(&listed["result"], DEV_PORT), "{listed}");
    assert_eq!(reason(&info), "port_not_found", "{info}");
    assert_eq!(other["ok"], true, "{other}");
}

#[tokio::test]
async fn in_a_release_build_nothing_is_hidden() {
    let ig = dev_world();
    ig.fake.app.serve_dev_frontend_on(None);

    let listed = ig.run(&caller("S1"), "browser.ports", json!({})).await;
    let info = ig
        .run(
            &caller("S1"),
            "browser.port-info",
            json!({"port": DEV_PORT}),
        )
        .await;

    assert!(contains_number(&listed["result"], DEV_PORT), "{listed}");
    assert_eq!(info["ok"], true, "{info}");
}

#[tokio::test]
async fn kill_refuses_the_app_dev_port_and_signals_nothing() {
    let ig = dev_world();

    let out = ig
        .run(&caller("S1"), "browser.kill-port", kill(DEV_PORT))
        .await;

    assert_eq!(reason(&out), "port_protected", "{out}");
    assert!(ig.fake.process.signalled().is_empty());
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn kill_asks_first_and_shows_label_project_pid_and_port() {
    let ig = dev_world();
    ig.gf.deny();

    let out = ig
        .run(&caller("S1"), "browser.kill-port", kill(SERVER_PORT))
        .await;

    assert_eq!(ig.gf.prompts(), 1, "{out}");
    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let shown = dialog_text(&ig);
    for part in ["vite", "app", "4100", "5173"] {
        assert!(shown.contains(part), "the dialog lacks `{part}`: {shown}");
    }
    assert!(ig.fake.process.signalled().is_empty());
}

#[tokio::test]
async fn kill_a_dev_server_sends_sigterm_to_its_owner_after_allow() {
    let ig = dev_world();
    ig.gf.allow();

    let out = ig
        .run(&caller("S1"), "browser.kill-port", kill(SERVER_PORT))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.process.signalled(), vec![4100]);
    assert!(contains_number(&out["result"], SERVER_PORT), "{out}");
}

#[tokio::test]
async fn an_owner_that_changed_during_the_dialog_is_not_signalled() {
    for replacement in [owner(4200, 77), owner(4100, 99), owner(7000, 77)] {
        let ig = dev_world();
        let process = ig.fake.process.clone();
        ig.gf.script(ConfirmStep::Do(
            Box::new(move || process.replace_owner(SERVER_PORT, replacement)),
            ConfirmOutcome::Allow,
        ));

        let out = ig
            .run(&caller("S1"), "browser.kill-port", kill(SERVER_PORT))
            .await;

        assert_eq!(reason(&out), "target_changed", "{out}");
        assert!(ig.fake.process.signalled().is_empty());
    }
}

#[tokio::test]
async fn a_container_owner_is_pinned_and_stopped_by_name() {
    let ig = Ig::new(ON);
    ig.fake.process.containers.lock().unwrap().insert(
        5432,
        ContainerInfo {
            name: "db".into(),
            image: "postgres".into(),
        },
    );
    ig.gf.allow();

    let out = ig.run(&caller("S1"), "browser.kill-port", kill(5432)).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.process.stopped(), vec!["db".to_string()]);
    assert!(ig.fake.process.signalled().is_empty());
    assert!(dialog_text(&ig).contains("db"));
}

#[tokio::test]
async fn a_container_replaced_during_the_dialog_is_not_stopped() {
    let ig = Ig::new(ON);
    let containers = ig.fake.process.clone();
    containers.containers.lock().unwrap().insert(
        5432,
        ContainerInfo {
            name: "db".into(),
            image: "postgres".into(),
        },
    );
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            containers.containers.lock().unwrap().insert(
                5432,
                ContainerInfo {
                    name: "other".into(),
                    image: "postgres".into(),
                },
            );
        }),
        ConfirmOutcome::Allow,
    ));

    let out = ig.run(&caller("S1"), "browser.kill-port", kill(5432)).await;

    assert_eq!(reason(&out), "target_changed", "{out}");
    assert!(ig.fake.process.stopped().is_empty());
}

#[tokio::test]
async fn nergals_own_listener_is_protected() {
    let ig = Ig::new(ON);
    ig.fake.process.listen(6000, owner(ig.fake.process.own, 1));

    let out = ig.run(&caller("S1"), "browser.kill-port", kill(6000)).await;

    assert_eq!(reason(&out), "port_protected", "{out}");
    assert!(ig.fake.process.signalled().is_empty());
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_port_owned_by_the_callers_process_tree_is_protected() {
    let mut ig = Ig::new(ON);
    let mut chains = HashMap::new();
    chains.insert(4242_u32, vec![4100_u32, 4000]);
    ig.gf.runtime(|ctl| {
        let mut ctl = ctl;
        ctl.proc_info = Arc::new(FakeProc {
            chains,
            ..FakeProc::default()
        });
        ctl
    });
    ig.fake.process.listen(SERVER_PORT, owner(4100, 77));
    let from_terminal = CallerInfo {
        session: Some("S1".into()),
        label: "agent S1".into(),
        peer_pid: Some(4242),
    };

    let out = ig
        .run(&from_terminal, "browser.kill-port", kill(SERVER_PORT))
        .await;

    assert_eq!(reason(&out), "port_protected", "{out}");
    assert!(ig.fake.process.signalled().is_empty());
}

#[tokio::test]
async fn nothing_listens() {
    let ig = Ig::new(ON);

    let out = ig
        .run(&caller("S1"), "browser.kill-port", kill(59_999))
        .await;

    assert_eq!(reason(&out), "port_not_found", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_port_outside_the_valid_range_is_invalid() {
    let ig = Ig::new(ON);

    for port in [0_u32, 70_000] {
        let out = ig
            .run(&caller("S1"), "browser.kill-port", json!({"port": port}))
            .await;

        assert_eq!(reason(&out), "invalid_args", "{out}");
    }
}
