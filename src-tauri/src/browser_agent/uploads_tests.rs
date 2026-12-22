use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::commands::stop;
use super::engine_host::{DATA_DIR, FakeFiles, confinement, engine_rig};
use super::fake_host::ManualClock;
use super::host::BrowserAgentHost;
use super::shared::BrowserAgentShared;
use super::tabs::{Mirror, MirrorTab, Render};
use super::uploads::{
    CHOOSER_TTL, ChooserArms, ChooserDecision, chooser_decision, fallback_plan, validate_paths,
};
use crate::ctl::confine::protected_roots_from;

const MIB: u64 = 1024 * 1024;

fn files() -> FakeFiles {
    let fs = FakeFiles::default();
    fs.file("/work/report.pdf", vec![7; 20 * 1024]);
    fs.file("/work/notes.txt", vec![1; 10]);
    fs.sized_file("/work/huge.bin", 51 * MIB);
    fs.dir("/work/reports");
    fs.file("/u/tester/.local/share/nergal/profile/cookies", vec![1]);
    fs.file("/u/tester/.config/nergal/config.toml", vec![1]);
    fs.file("/run/user/1000/nergal/hook.sock", vec![1]);
    fs.file("/u/tester/.claude/settings.json", vec![1]);
    fs.file("/u/tester/.codex/auth.json", vec![1]);
    fs.file("/u/tester/.config/gh/hosts.yml", vec![1]);
    fs.file("/u/tester/.ssh/id_ed25519", vec![1]);
    fs.file("/u/tester/.gnupg/pubring.kbx", vec![1]);
    fs.link(
        "/work/link.db",
        "/u/tester/.local/share/nergal/profile/cookies",
    );
    fs.file("/data/real.pdf", vec![2; 8]);
    fs.link("/work/shortcut.pdf", "/data/real.pdf");
    fs
}

fn check(paths: &[&str]) -> Result<Vec<PathBuf>, super::error::ToolError> {
    let owned: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    validate_paths(&owned, &protected_roots_from(&confinement()), &files())
}

#[test]
fn a_regular_file_outside_every_protected_root_is_accepted() {
    assert_eq!(
        check(&["/work/report.pdf"]).expect("an ordinary file"),
        vec![PathBuf::from("/work/report.pdf")]
    );
}

#[test]
fn a_relative_path_is_invalid() {
    let error = check(&["reports/a.pdf"]).expect_err("relative");

    assert_eq!(error.reason, "invalid_args");
}

#[test]
fn a_missing_file_is_invalid() {
    let error = check(&["/work/missing.pdf"]).expect_err("missing");

    assert_eq!(error.reason, "invalid_args");
}

#[test]
fn a_directory_is_invalid() {
    let error = check(&["/work/reports"]).expect_err("a directory");

    assert_eq!(error.reason, "invalid_args");
}

#[test]
fn a_file_above_fifty_mebibytes_is_invalid() {
    let error = check(&["/work/huge.bin"]).expect_err("too large");

    assert_eq!(error.reason, "invalid_args");
}

#[test]
fn eleven_paths_are_invalid() {
    let paths = ["/work/report.pdf"; 11];

    let error = check(&paths).expect_err("too many");

    assert_eq!(error.reason, "invalid_args");
}

#[test]
fn nergal_s_own_data_is_refused() {
    for path in [
        "/u/tester/.local/share/nergal/profile/cookies",
        "/u/tester/.config/nergal/config.toml",
        "/run/user/1000/nergal/hook.sock",
    ] {
        let error = check(&[path]).expect_err(path);

        assert_eq!(error.reason, "path_not_allowed", "{path}");
    }
}

#[test]
fn credential_folders_are_refused() {
    for path in [
        "/u/tester/.claude/settings.json",
        "/u/tester/.codex/auth.json",
        "/u/tester/.config/gh/hosts.yml",
        "/u/tester/.ssh/id_ed25519",
        "/u/tester/.gnupg/pubring.kbx",
    ] {
        let error = check(&[path]).expect_err(path);

        assert_eq!(error.reason, "path_not_allowed", "{path}");
    }
}

#[test]
fn symlink_into_nergal_s_data_is_refused() {
    let error = check(&["/work/link.db"]).expect_err("a link to the profile");

    assert_eq!(error.reason, "path_not_allowed");
}

#[test]
fn dot_dot_path_into_nergal_s_data_is_refused() {
    let path = format!("/work/..{DATA_DIR}/profile/cookies");

    let error = check(&[path.as_str()]).expect_err("a dot-dot path");

    assert_eq!(error.reason, "path_not_allowed");
}

#[test]
fn the_validated_path_is_the_canonical_one() {
    assert_eq!(
        check(&["/work/shortcut.pdf"]).expect("a link to an ordinary file"),
        vec![PathBuf::from("/data/real.pdf")]
    );
}

#[test]
fn one_refused_path_refuses_the_whole_call() {
    let error = check(&["/work/report.pdf", "/u/tester/.ssh/id_ed25519"]).expect_err("one bad");

    assert_eq!(error.reason, "path_not_allowed");
}

#[test]
fn an_arm_expires_after_ten_seconds() {
    let arms = ChooserArms::new();
    let start = Instant::now();
    arms.arm("bt-1", vec![PathBuf::from("/work/report.pdf")], start);

    assert!(arms.is_armed("bt-1", start + CHOOSER_TTL - Duration::from_secs(1)));
    assert!(!arms.is_armed("bt-1", start + CHOOSER_TTL));
    assert_eq!(arms.take("bt-1", start + CHOOSER_TTL), None);
}

#[test]
fn clearing_a_tab_removes_its_arm() {
    let arms = ChooserArms::new();
    let start = Instant::now();
    arms.arm("bt-1", vec![PathBuf::from("/work/report.pdf")], start);
    arms.arm("bt-2", vec![PathBuf::from("/work/notes.txt")], start);

    arms.clear("bt-1");

    assert!(!arms.is_armed("bt-1", start));
    assert!(arms.is_armed("bt-2", start));
}

#[test]
fn a_chooser_is_handled_only_when_it_is_armed_and_the_permission_is_on() {
    let arms = ChooserArms::new();
    let now = Instant::now();
    let paths = vec![PathBuf::from("/work/report.pdf")];

    assert_eq!(
        chooser_decision(&arms, "bt-1", true, now),
        ChooserDecision::Native
    );
    arms.arm("bt-1", paths.clone(), now);
    assert_eq!(
        chooser_decision(&arms, "bt-1", false, now),
        ChooserDecision::Native
    );
    assert_eq!(
        chooser_decision(&arms, "bt-1", true, now),
        ChooserDecision::Handled(paths)
    );
}

#[test]
fn an_armed_chooser_is_answered_once() {
    let arms = ChooserArms::new();
    let now = Instant::now();
    arms.arm("bt-1", vec![PathBuf::from("/work/report.pdf")], now);

    let first = chooser_decision(&arms, "bt-1", true, now);
    let second = chooser_decision(&arms, "bt-1", true, now);

    assert!(matches!(first, ChooserDecision::Handled(_)));
    assert_eq!(second, ChooserDecision::Native);
}

#[test]
fn the_file_chooser_handler_core_answers_only_an_armed_tab_of_a_session_that_is_on() {
    let clock = ManualClock::new();
    let shared = BrowserAgentShared::with_clock(clock.clone());
    shared.set_mirror(
        "s1",
        Mirror {
            active_tab_id: Some("bt-1".into()),
            tabs: vec![MirrorTab {
                tab_id: "bt-1".into(),
                url: "http://localhost:8765/".into(),
                title: String::new(),
                render: Render::Webview,
            }],
        },
    );
    let paths = vec![PathBuf::from("/work/report.pdf")];

    shared.access.grant("s1");
    assert_eq!(shared.on_file_chooser("bt-1", clock.now_for_test()), None);
    shared.arms.arm("bt-1", paths.clone(), clock.now_for_test());
    assert_eq!(
        shared.on_file_chooser("bt-1", clock.now_for_test()),
        Some(paths.clone())
    );

    shared.arms.arm("bt-1", paths, clock.now_for_test());
    shared.access.revoke("s1");
    assert_eq!(shared.on_file_chooser("bt-1", clock.now_for_test()), None);
}

#[test]
fn the_fallback_accepts_files_that_total_four_mebibytes() {
    let plan = fallback_plan(&[
        (PathBuf::from("/work/report.pdf"), 2 * MIB),
        (PathBuf::from("/work/notes.txt"), 2 * MIB),
    ])
    .expect("within the fallback limit");

    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].name, "report.pdf");
    assert_eq!(plan[0].mime, "application/pdf");
    assert_eq!(plan[1].name, "notes.txt");
}

#[test]
fn the_fallback_refuses_files_that_total_eight_mebibytes() {
    let error = fallback_plan(&[
        (PathBuf::from("/work/a.bin"), 4 * MIB),
        (PathBuf::from("/work/b.bin"), 4 * MIB),
    ])
    .expect_err("above the fallback limit");

    assert_eq!(error.reason, "no_file_chooser");
}

#[test]
fn an_unknown_extension_gets_the_generic_mime_type() {
    let plan = fallback_plan(&[(PathBuf::from("/work/data.zzz"), 10)]).expect("a small file");

    assert_eq!(plan[0].mime, "application/octet-stream");
}

#[test]
fn stopping_clears_the_armed_choosers_of_the_session() {
    let engine = engine_rig();
    let now = engine.host.access().now();
    engine
        .host
        .shared()
        .arms
        .arm("bt-1", vec![PathBuf::from("/work/report.pdf")], now);

    stop(&*engine.host, "s1");

    assert!(!engine.host.shared().arms.is_armed("bt-1", now));
}

#[test]
fn paths_are_validated() {
    let eleven = ["/work/report.pdf"; 11];
    let cases: [&[&str]; 4] = [
        &["reports/a.pdf"],
        &["/work/missing.pdf"],
        &["/work/reports"],
        &eleven,
    ];

    for paths in cases {
        let error = check(paths).expect_err("an invalid call");

        assert_eq!(error.reason, "invalid_args", "{paths:?}");
    }
}

#[test]
fn unarmed_chooser_stays_native() {
    let arms = ChooserArms::new();

    assert_eq!(
        chooser_decision(&arms, "bt-1", true, Instant::now()),
        ChooserDecision::Native
    );
}
