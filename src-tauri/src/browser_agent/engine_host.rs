use std::collections::{HashMap, VecDeque};
use std::io;
use std::ops::Deref;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use url::Url;

use super::dialogs::DialogAnswer;
use super::fake_host::{FakeBrowserAgentHost, Rig, rig_on};
use super::host::{
    BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo, RawSnapshot, SnapshotRegion,
};
use super::shared::BrowserAgentShared;
use super::uploads::{FileMeta, FileProbe};
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;
use crate::ctl::confine::{ConfinementDirs, protected_roots_from};

pub(crate) const HOME: &str = "/u/tester";
pub(crate) const DATA_DIR: &str = "/u/tester/.local/share/nergal";

pub(crate) fn confinement() -> ConfinementDirs {
    ConfinementDirs {
        home: PathBuf::from(HOME),
        config_dir: PathBuf::from("/u/tester/.config/nergal"),
        data_dir: PathBuf::from(DATA_DIR),
        ipc_dir: PathBuf::from("/run/user/1000/nergal"),
    }
}

enum Node {
    File { len: u64, bytes: Vec<u8> },
    Dir,
    Link(PathBuf),
}

/// A filesystem that models symlinks and `..` without touching a disk.
#[derive(Default)]
pub(crate) struct FakeFiles {
    nodes: Mutex<HashMap<PathBuf, Node>>,
}

impl FakeFiles {
    pub(crate) fn file(&self, path: &str, bytes: Vec<u8>) {
        let len = bytes.len() as u64;
        self.nodes
            .lock()
            .unwrap()
            .insert(PathBuf::from(path), Node::File { len, bytes });
    }

    pub(crate) fn sized_file(&self, path: &str, len: u64) {
        self.nodes.lock().unwrap().insert(
            PathBuf::from(path),
            Node::File {
                len,
                bytes: Vec::new(),
            },
        );
    }

    pub(crate) fn dir(&self, path: &str) {
        self.nodes
            .lock()
            .unwrap()
            .insert(PathBuf::from(path), Node::Dir);
    }

    pub(crate) fn link(&self, path: &str, target: &str) {
        self.nodes
            .lock()
            .unwrap()
            .insert(PathBuf::from(path), Node::Link(PathBuf::from(target)));
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn not_found() -> io::Error {
    io::ErrorKind::NotFound.into()
}

impl FileProbe for FakeFiles {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        let nodes = self.nodes.lock().unwrap();
        let mut current = normalize(path);
        for _ in 0..8 {
            match nodes.get(&current) {
                Some(Node::Link(target)) => current = normalize(target),
                Some(_) => return Ok(current),
                None => return Err(not_found()),
            }
        }
        Err(not_found())
    }

    fn metadata(&self, path: &Path) -> io::Result<FileMeta> {
        match self.nodes.lock().unwrap().get(path) {
            Some(Node::File { len, .. }) => Ok(FileMeta {
                is_file: true,
                len: *len,
            }),
            Some(Node::Dir) => Ok(FileMeta {
                is_file: false,
                len: 0,
            }),
            _ => Err(not_found()),
        }
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        match self.nodes.lock().unwrap().get(path) {
            Some(Node::File { bytes, .. }) => Ok(bytes.clone()),
            _ => Err(not_found()),
        }
    }
}

/// The dialog and chooser release seams stay at the trait defaults on purpose, so the tests
/// exercise them.
pub(crate) struct EngineHost {
    pub inner: Arc<FakeBrowserAgentHost>,
    files: Arc<FakeFiles>,
    answers: Mutex<Vec<(String, u64, DialogAnswer)>>,
    snapshots: Mutex<VecDeque<Result<RawSnapshot, HostError>>>,
    regions: Mutex<Vec<SnapshotRegion>>,
}

impl EngineHost {
    pub(crate) fn new(inner: Arc<FakeBrowserAgentHost>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            files: Arc::new(FakeFiles::default()),
            answers: Mutex::new(Vec::new()),
            snapshots: Mutex::new(VecDeque::new()),
            regions: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn files(&self) -> &FakeFiles {
        &self.files
    }

    pub(crate) fn answers(&self) -> Vec<(String, u64, DialogAnswer)> {
        self.answers.lock().unwrap().clone()
    }

    pub(crate) fn script_snapshot(&self, result: Result<RawSnapshot, HostError>) {
        self.snapshots.lock().unwrap().push_back(result);
    }

    pub(crate) fn regions(&self) -> Vec<SnapshotRegion> {
        self.regions.lock().unwrap().clone()
    }
}

pub(crate) fn opaque_white(width: u32, height: u32) -> RawSnapshot {
    RawSnapshot {
        width,
        height,
        argb32: vec![255; (width * height * 4) as usize],
    }
}

#[async_trait]
impl BrowserAgentHost for EngineHost {
    fn shared(&self) -> &BrowserAgentShared {
        self.inner.shared()
    }

    fn set_on(&self, session: &str, enabled: bool) {
        self.inner.set_on(session, enabled);
    }

    fn revoke(&self, session: &str) {
        self.inner.revoke(session);
    }

    fn tab_exists(&self, tab: &str) -> bool {
        self.inner.tab_exists(tab)
    }

    fn window_active(&self) -> bool {
        self.inner.window_active()
    }

    fn minimized_state_reported(&self) -> bool {
        self.inner.minimized_state_reported()
    }

    fn app_origin_blocked(&self, url: &Url) -> bool {
        self.inner.app_origin_blocked(url)
    }

    fn load_state(&self, tab: &str) -> Option<LoadState> {
        self.inner.load_state(tab)
    }

    fn page_info(&self, tab: &str) -> Option<PageInfo> {
        self.inner.page_info(tab)
    }

    fn crash_seq(&self, tab: &str) -> u64 {
        self.inner.crash_seq(tab)
    }

    async fn navigate(&self, tab: &str, url: &str) -> Result<(), HostError> {
        self.inner.navigate(tab, url).await
    }

    async fn history(&self, tab: &str, action: HistoryAction) -> Result<(), HostError> {
        self.inner.history(tab, action).await
    }

    async fn tab_open(&self, session: &str, url: &str) -> Result<String, HostError> {
        self.inner.tab_open(session, url).await
    }

    async fn tab_close(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.inner.tab_close(session, tab).await
    }

    async fn ensure_live(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.inner.ensure_live(session, tab).await
    }

    fn hold_lease(&self, session: &str, tab: &str) {
        self.inner.hold_lease(session, tab);
    }

    fn release_lease(&self, session: &str, tab: &str) {
        self.inner.release_lease(session, tab);
    }

    fn chord_register(&self) {
        self.inner.chord_register();
    }

    fn chord_unregister(&self) {
        self.inner.chord_unregister();
    }

    fn emit_state(&self, session: &str) {
        self.inner.emit_state(session);
    }

    async fn call_async(&self, tab: &str, call: EngineCall) -> Result<EngineValue, HostError> {
        self.inner.call_async(tab, call).await
    }

    async fn snapshot(&self, _tab: &str, region: SnapshotRegion) -> Result<RawSnapshot, HostError> {
        self.regions.lock().unwrap().push(region);
        self.snapshots
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(HostError::Engine("no snapshot was scripted".into())))
    }

    fn dialog_answer(&self, tab: &str, id: u64, answer: DialogAnswer) -> Result<(), HostError> {
        self.answers
            .lock()
            .unwrap()
            .push((tab.to_string(), id, answer));
        Ok(())
    }

    fn protected_roots(&self) -> Vec<PathBuf> {
        protected_roots_from(&confinement())
    }

    fn file_probe(&self) -> Arc<dyn FileProbe> {
        self.files.clone()
    }
}

pub(crate) struct EngineRig {
    pub rig: Rig,
    pub host: Arc<EngineHost>,
}

impl Deref for EngineRig {
    type Target = Rig;

    fn deref(&self) -> &Rig {
        &self.rig
    }
}

pub(crate) fn engine_rig() -> EngineRig {
    let rig = rig_on();
    let host = EngineHost::new(rig.fake.clone());
    let ctx = crate::mcp::DaemonContext {
        ctl: rig.env.ctx.ctl.clone().with_browser(host.clone()),
        ..rig.env.ctx.clone()
    };
    EngineRig {
        rig: Rig { ctx, ..rig },
        host,
    }
}
