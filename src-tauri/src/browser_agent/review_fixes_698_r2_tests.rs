use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::commands::{access_set, session_closed, stop};
use super::dialogs::DialogKind;
use super::engine_host::{engine_rig, opaque_white};
use super::fake_host::ScriptedCall;
use super::host::BrowserAgentHost;
use super::patch_host::{PatchHost, patch_rig};
use super::uploads::{PrivateCopies, SessionEpoch, StagedInput, UploadStore};

#[derive(Default)]
struct CountingStore {
    cleared: Mutex<Vec<String>>,
}

impl UploadStore for CountingStore {
    fn stage_at(
        &self,
        _session: &str,
        _epoch: SessionEpoch,
        files: &[StagedInput<'_>],
    ) -> io::Result<Vec<PathBuf>> {
        Ok(files
            .iter()
            .map(|file| file.original.to_path_buf())
            .collect())
    }

    fn clear_session(&self, session: &str) {
        self.cleared.lock().unwrap().push(session.to_string());
    }

    fn clear_all(&self) {}

    fn root(&self) -> Option<PathBuf> {
        None
    }
}

struct OverBudgetStore;

impl UploadStore for OverBudgetStore {
    fn stage_at(
        &self,
        _session: &str,
        _epoch: SessionEpoch,
        _files: &[StagedInput<'_>],
    ) -> io::Result<Vec<PathBuf>> {
        Err(io::ErrorKind::QuotaExceeded.into())
    }

    fn clear_session(&self, _session: &str) {}

    fn clear_all(&self) {}

    fn root(&self) -> Option<PathBuf> {
        None
    }
}

fn input(bytes: &[u8]) -> StagedInput<'_> {
    StagedInput {
        original: Path::new("/work/a.txt"),
        bytes,
    }
}

#[tokio::test(start_paused = true)]
async fn stop_and_turning_access_off_keep_the_copies_a_page_may_still_submit() {
    let store = Arc::new(CountingStore::default());
    let patched = patch_rig(|engine| {
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, store.clone())
    });

    stop(&*patched.host, "s1");
    access_set(&*patched.host, "s1", false);

    assert!(store.cleared.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn closing_the_session_clears_its_copies() {
    let store = Arc::new(CountingStore::default());
    let patched = patch_rig(|engine| {
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, store.clone())
    });

    session_closed(&*patched.host, "s1");

    assert_eq!(*store.cleared.lock().unwrap(), vec!["s1".to_string()]);
}

#[test]
fn a_session_cannot_stage_past_its_byte_budget() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrivateCopies::with_budget(dir.path().join("uploads"), 10);

    store.stage("s1", &[input(&[1; 6])]).unwrap();
    let over = store.stage("s1", &[input(&[2; 6])]).unwrap_err();
    let other = store.stage("s2", &[input(&[3; 6])]);

    assert_eq!(over.kind(), io::ErrorKind::QuotaExceeded);
    assert!(other.is_ok());
}

#[test]
fn clearing_a_session_gives_its_budget_back() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrivateCopies::with_budget(dir.path().join("uploads"), 10);
    store.stage("s1", &[input(&[1; 8])]).unwrap();

    store.clear_session("s1");

    assert!(store.stage("s1", &[input(&[1; 8])]).is_ok());
}

#[test]
fn a_failed_stage_does_not_keep_its_reservation() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrivateCopies::with_budget(dir.path().join("uploads"), 10);
    let nameless = StagedInput {
        original: Path::new("/"),
        bytes: &[1; 8],
    };

    assert!(store.stage("s1", &[nameless]).is_err());

    assert!(store.stage("s1", &[input(&[1; 8])]).is_ok());
}

#[test]
fn a_write_that_ends_after_its_session_was_cleared_deletes_what_it_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrivateCopies::with_budget(dir.path().join("uploads"), 1 << 20);
    let written = Mutex::new(Vec::new());

    let result = store.stage_then("s1", store.epoch("s1"), &[input(b"late")], |copies| {
        written.lock().unwrap().extend_from_slice(copies);
        store.clear_session("s1");
    });

    assert!(result.is_err());
    let written = written.lock().unwrap();
    assert_eq!(written.len(), 1);
    assert!(!written[0].exists());
    assert!(store.stage("s1", &[input(&[1; 16])]).is_ok());
}

#[test]
fn clearing_every_copy_also_cancels_a_write_in_flight() {
    let dir = tempfile::tempdir().unwrap();
    let store = PrivateCopies::with_budget(dir.path().join("uploads"), 1 << 20);

    let result = store.stage_then("s1", store.epoch("s1"), &[input(b"late")], |_| {
        store.clear_all()
    });

    assert!(result.is_err());
}

#[tokio::test(start_paused = true)]
async fn an_upload_over_the_session_budget_is_invalid_args_naming_the_limit() {
    let patched = patch_rig(|engine| {
        engine.files().file("/work/report.pdf", vec![7; 64]);
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, Arc::new(OverBudgetStore))
    });

    let reply = patched
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
        )
        .await;

    assert!(reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.reason(), "invalid_args");
    assert!(
        reply.body["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("1 GiB"),
        "{:?}",
        reply.body
    );
}

#[tokio::test(start_paused = true)]
async fn a_load_wait_returns_the_dialog_the_new_page_raises() {
    let engine = engine_rig();
    let shared = engine.fake.shared_arc();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let now = shared.access.now();
        shared.on_script_dialog("bt-1", DialogKind::Alert, "Welcome", None, now);
    });

    let reply = engine
        .tool("browser_wait", json!({"load": true, "ms": 30000}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["dialog"]["message"], "Welcome");
}

#[tokio::test(start_paused = true)]
async fn a_text_wait_returns_the_dialog_raised_between_two_polls() {
    let engine = engine_rig();
    for _ in 0..60 {
        engine
            .fake
            .script(ScriptedCall::json(r#"{"ok":true,"met":false}"#));
    }
    let shared = engine.fake.shared_arc();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1050)).await;
        let now = shared.access.now();
        shared.on_script_dialog("bt-1", DialogKind::Confirm, "Late?", None, now);
    });

    let reply = engine
        .tool("browser_wait", json!({"text": "Done", "ms": 10000}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["dialog"]["message"], "Late?");
}

async fn capture_hint(scroll_width: f64, scroll_height: f64) -> String {
    let engine = engine_rig();
    engine.fake.script(ScriptedCall::json(
        &json!({
            "ok": true, "x": 0.0, "y": 0.0, "width": 1000, "height": 700,
            "devicePixelRatio": 1.0, "scrollHeight": scroll_height, "scrollWidth": scroll_width,
        })
        .to_string(),
    ));
    engine.host.script_snapshot(Ok(opaque_white(1000, 700)));
    let reply = engine
        .tool("browser_screenshot", json!({"full_page": true}))
        .await;
    assert_eq!(reply.body["truncated"], true, "{:?}", reply.body);
    reply.body["hint"].as_str().unwrap_or_default().to_string()
}

#[tokio::test(start_paused = true)]
async fn the_truncation_hint_names_the_width_when_the_width_was_cut() {
    let hint = capture_hint(32_767.0, 10_000.0).await;

    assert!(hint.contains("wider"), "{hint}");
    assert!(!hint.contains("taller"), "{hint}");
}

#[tokio::test(start_paused = true)]
async fn the_truncation_hint_names_the_height_when_the_height_was_cut() {
    let hint = capture_hint(1000.0, 20_000.0).await;

    assert!(hint.contains("taller"), "{hint}");
    assert!(!hint.contains("wider"), "{hint}");
}

#[cfg(target_os = "linux")]
mod linux_fs {
    use std::os::unix::fs::symlink;

    use crate::browser_agent::uploads::{
        FileProbe, RealFiles, is_pseudo_fs_error, open_by_walk, validate_paths,
    };

    #[test]
    fn a_pseudo_file_is_never_a_valid_upload_path() {
        let error = validate_paths(&["/proc/self/environ".to_string()], &[], &RealFiles)
            .expect_err("a pseudo file");

        assert_eq!(error.reason, "path_not_allowed");
    }

    #[test]
    fn the_sys_and_dev_trees_are_refused_too() {
        for raw in ["/sys/kernel", "/dev/null"] {
            let error = validate_paths(&[raw.to_string()], &[], &RealFiles).expect_err(raw);

            assert_eq!(error.reason, "path_not_allowed", "{raw}");
        }
    }

    #[test]
    fn a_pseudo_filesystem_is_refused_on_the_open_descriptor() {
        let resolved = RealFiles
            .canonicalize(std::path::Path::new("/proc/self/environ"))
            .unwrap();
        let error = RealFiles
            .read_bounded(&resolved, 1 << 20)
            .expect_err("the process environment is not an upload");

        assert!(is_pseudo_fs_error(&error));
    }

    #[test]
    fn the_walk_opens_a_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        std::fs::write(root.join("a/b/c.txt"), b"hi").unwrap();

        let mut opened = open_by_walk(&root.join("a/b/c.txt")).unwrap();

        let mut text = String::new();
        std::io::Read::read_to_string(&mut opened, &mut text).unwrap();
        assert_eq!(text, "hi");
    }

    #[test]
    fn the_walk_refuses_a_symlinked_parent_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::fs::create_dir(root.join("real")).unwrap();
        std::fs::write(root.join("real/a.txt"), b"x").unwrap();
        symlink(root.join("real"), root.join("link")).unwrap();

        assert!(open_by_walk(&root.join("link/a.txt")).is_err());
    }

    #[test]
    fn the_walk_refuses_a_symlinked_last_component() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::fs::write(root.join("a.txt"), b"x").unwrap();
        symlink(root.join("a.txt"), root.join("b.txt")).unwrap();

        assert!(open_by_walk(&root.join("b.txt")).is_err());
    }
}

#[test]
fn a_session_cleared_while_its_files_were_being_read_leaves_no_copy_behind() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("uploads");
    let store = PrivateCopies::with_budget(root.clone(), 1 << 20);
    let epoch = store.epoch("s1");

    store.clear_session("s1");
    let result = store.stage_at("s1", epoch, &[input(b"read before the close")]);

    assert!(result.is_err());
    let leftovers = std::fs::read_dir(&root).unwrap().flatten().count();
    assert_eq!(leftovers, 0);
    assert!(store.stage("s1", &[input(&[1; 16])]).is_ok());
}
