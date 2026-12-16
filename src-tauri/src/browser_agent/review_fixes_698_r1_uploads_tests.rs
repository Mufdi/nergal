use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::commands::{session_closed, stop};
use super::engine_host::{confinement, engine_rig};
use super::fake_host::ScriptedCall;
use super::host::BrowserAgentHost;
use super::patch_host::{PatchHost, patch_rig};
use super::uploads::{
    FileMeta, FileProbe, PassThrough, PrivateCopies, RealFiles, StagedInput, UploadStore,
    validate_paths, with_upload_root,
};
use crate::ctl::confine::protected_roots_from;

const OK: &str = r#"{"ok":true}"#;

#[cfg(target_os = "linux")]
mod real_fs {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn a_regular_file_is_read_once_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, b"hello").unwrap();

        assert_eq!(RealFiles.read_bounded(&file, 1024).unwrap(), b"hello");
    }

    #[test]
    fn a_file_swapped_for_a_symlink_after_the_validation_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        let secret = dir.path().join("secret.txt");
        std::fs::write(&file, b"harmless").unwrap();
        std::fs::write(&secret, b"private key").unwrap();
        let canonical = RealFiles.canonicalize(&file).unwrap();
        let roots: Vec<PathBuf> = Vec::new();
        validate_paths(
            &[canonical.to_string_lossy().into_owned()],
            &roots,
            &RealFiles,
        )
        .expect("valid when it was checked");

        std::fs::remove_file(&file).unwrap();
        symlink(&secret, &file).unwrap();

        assert!(RealFiles.read_bounded(&canonical, 1024).is_err());
    }

    #[test]
    fn a_symlinked_parent_directory_is_refused_too() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("a.txt"), b"x").unwrap();
        symlink(&real, dir.path().join("link")).unwrap();

        assert!(
            RealFiles
                .read_bounded(&dir.path().join("link").join("a.txt"), 1024)
                .is_err()
        );
    }

    #[test]
    fn a_file_larger_than_the_limit_is_refused_and_never_read_past_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("grown.bin");
        std::fs::write(&file, vec![1u8; 4096]).unwrap();

        assert!(RealFiles.read_bounded(&file, 1024).is_err());
        assert_eq!(RealFiles.read_bounded(&file, 4096).unwrap().len(), 4096);
    }

    #[test]
    fn a_directory_is_not_read() {
        let dir = tempfile::tempdir().unwrap();

        assert!(RealFiles.read_bounded(dir.path(), 1024).is_err());
    }

    #[test]
    fn the_private_copies_are_owner_only_and_keep_the_original_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrivateCopies::new(dir.path().join("uploads"));
        let originals = [
            Path::new("/work/report.pdf"),
            Path::new("/other/report.pdf"),
        ];
        let inputs = [
            StagedInput {
                original: originals[0],
                bytes: b"one",
            },
            StagedInput {
                original: originals[1],
                bytes: b"two",
            },
        ];

        let copies = store.stage("s1", &inputs).unwrap();

        assert_eq!(copies.len(), 2);
        assert_ne!(copies[0], copies[1], "equal names do not collide");
        for (copy, bytes) in copies.iter().zip([b"one", b"two"]) {
            assert_eq!(copy.file_name().unwrap(), "report.pdf");
            assert_eq!(std::fs::read(copy).unwrap(), bytes);
            let mode = std::fs::metadata(copy).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
            let parent = copy.parent().unwrap();
            assert_eq!(
                std::fs::metadata(parent).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert!(copy.starts_with(store.root().unwrap()));
        }
        assert_eq!(
            std::fs::metadata(store.root().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }

    #[test]
    fn clearing_a_session_removes_only_its_copies() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrivateCopies::new(dir.path().join("uploads"));
        let input = |bytes: &'static [u8]| StagedInput {
            original: Path::new("/work/a.txt"),
            bytes,
        };
        let mine = store.stage("s1", &[input(b"1")]).unwrap();
        let theirs = store.stage("s2", &[input(b"2")]).unwrap();

        store.clear_session("s1");

        assert!(!mine[0].exists());
        assert!(theirs[0].exists());
        store.clear_all();
        assert!(!theirs[0].exists());
        assert!(store.root().unwrap().is_dir());
    }

    #[test]
    fn a_path_inside_the_upload_folder_is_never_uploaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrivateCopies::new(dir.path().join("uploads"));
        let copy = store
            .stage(
                "s1",
                &[StagedInput {
                    original: Path::new("/work/a.txt"),
                    bytes: b"x",
                }],
            )
            .unwrap()
            .remove(0);
        let roots = with_upload_root(protected_roots_from(&confinement()), &store);

        let error = validate_paths(&[copy.to_string_lossy().into_owned()], &roots, &RealFiles)
            .expect_err("protected");

        assert_eq!(error.reason, "path_not_allowed");
    }
}

struct SwappedProbe {
    reads: AtomicUsize,
    metadata_calls: AtomicUsize,
}

impl FileProbe for SwappedProbe {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        Ok(path.to_path_buf())
    }

    fn metadata(&self, _path: &Path) -> io::Result<FileMeta> {
        let is_file = self.metadata_calls.fetch_add(1, Ordering::SeqCst) < 2;
        Ok(FileMeta { is_file, len: 8 })
    }

    fn read(&self, _path: &Path) -> io::Result<Vec<u8>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(b"secret".to_vec())
    }
}

#[tokio::test(start_paused = true)]
async fn a_file_swapped_after_the_validation_is_never_read_or_sent() {
    let probe = Arc::new(SwappedProbe {
        reads: AtomicUsize::new(0),
        metadata_calls: AtomicUsize::new(0),
    });
    let patched =
        patch_rig(|engine| PatchHost::with_files(engine, probe.clone(), Arc::new(PassThrough)));

    let reply = patched
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
        )
        .await;

    assert!(reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.reason(), "invalid_args");
    assert_eq!(probe.reads.load(Ordering::SeqCst), 0);
    assert!(patched.fake.engine_calls().is_empty());
}

struct NonUtf8Probe;

#[cfg(unix)]
impl FileProbe for NonUtf8Probe {
    fn canonicalize(&self, _path: &Path) -> io::Result<PathBuf> {
        use std::os::unix::ffi::OsStrExt;

        Ok(PathBuf::from(std::ffi::OsStr::from_bytes(
            b"/work/caf\xe9.pdf",
        )))
    }

    fn metadata(&self, _path: &Path) -> io::Result<FileMeta> {
        Ok(FileMeta {
            is_file: true,
            len: 3,
        })
    }

    fn read(&self, _path: &Path) -> io::Result<Vec<u8>> {
        Ok(vec![1, 2, 3])
    }
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_refused_instead_of_cancelling_the_chooser() {
    let error = validate_paths(&["/work/link.pdf".to_string()], &[], &NonUtf8Probe)
        .expect_err("not representable");

    assert_eq!(error.reason, "invalid_args");
}

#[derive(Default)]
struct RecordingStore {
    staged: Mutex<Vec<(String, Vec<Vec<u8>>)>>,
    cleared: Mutex<Vec<String>>,
}

impl UploadStore for RecordingStore {
    fn stage(&self, session: &str, files: &[StagedInput<'_>]) -> io::Result<Vec<PathBuf>> {
        self.staged.lock().unwrap().push((
            session.to_string(),
            files.iter().map(|file| file.bytes.to_vec()).collect(),
        ));
        Ok(files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                PathBuf::from(format!("/private/{index}"))
                    .join(file.original.file_name().unwrap_or_default())
            })
            .collect())
    }

    fn clear_session(&self, session: &str) {
        self.cleared.lock().unwrap().push(session.to_string());
    }

    fn clear_all(&self) {}

    fn root(&self) -> Option<PathBuf> {
        Some(PathBuf::from("/private"))
    }
}

#[tokio::test(start_paused = true)]
async fn the_chooser_is_answered_with_a_private_copy_of_the_bytes_read_once() {
    let store = Arc::new(RecordingStore::default());
    let patched = patch_rig(|engine| {
        engine.files().file("/work/report.pdf", vec![7; 64]);
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, store.clone())
    });
    let answered: Arc<Mutex<Option<Vec<PathBuf>>>> = Arc::new(Mutex::new(None));
    let (shared, slot) = (patched.fake.shared_arc(), answered.clone());
    patched
        .fake
        .script(ScriptedCall::json(OK).with_effect(move || {
            *slot.lock().unwrap() = shared.on_file_chooser("bt-1", shared.access.now());
        }));

    let reply = patched
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(
        answered.lock().unwrap().clone(),
        Some(vec![PathBuf::from("/private/0/report.pdf")])
    );
    assert_eq!(
        store.staged.lock().unwrap().clone(),
        vec![("s1".to_string(), vec![vec![7; 64]])]
    );
}

#[tokio::test(start_paused = true)]
async fn the_fallback_sends_the_bytes_that_were_read_once() {
    let store = Arc::new(RecordingStore::default());
    let patched = patch_rig(|engine| {
        engine.files().file("/work/report.pdf", b"first".to_vec());
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, store.clone())
    });
    patched.fake.script(ScriptedCall::json(OK));
    patched.fake.script(ScriptedCall::json(
        r#"{"ok":true,"attached":1,"names":["report.pdf"]}"#,
    ));

    let reply = patched
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    let calls = patched.fake.engine_calls();
    let sent = calls[1].1.args["files"][0]["b64"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert_eq!(sent, "Zmlyc3Q=");
}

#[tokio::test(start_paused = true)]
async fn stop_and_session_close_clear_the_copies_of_that_session() {
    let store = Arc::new(RecordingStore::default());
    let patched = patch_rig(|engine| {
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, store.clone())
    });

    stop(&*patched.host, "s1");
    session_closed(&*patched.host, "s1");

    assert_eq!(
        *store.cleared.lock().unwrap(),
        vec!["s1".to_string(), "s1".to_string()]
    );
}

#[tokio::test(start_paused = true)]
async fn an_input_without_multiple_reports_one_attached_file() {
    let engine = engine_rig();
    let shared = engine.host.shared();
    let now = engine.host.access().now();
    shared.arms.arm(
        "bt-1",
        vec![PathBuf::from("/p/a.txt"), PathBuf::from("/p/b.txt")],
        now,
    );
    tokio::time::advance(Duration::from_millis(1)).await;

    let paths = shared.on_file_chooser_selecting("bt-1", engine.host.access().now(), false);

    assert_eq!(paths, Some(vec![PathBuf::from("/p/a.txt")]));
    assert_eq!(shared.arms.take_answered("bt-1"), Some(1));
}
