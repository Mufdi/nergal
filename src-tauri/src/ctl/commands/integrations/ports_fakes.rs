use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use super::ports::{
    AppPort, CheckedAsset, ContainerInfo, CreatedComment, HttpFetch, IntegrationPorts, LinearApi,
    PathsPort, PortOwnerInfo, ProcessPort, PtyPort, RemoteComment, SecretStore,
};

#[derive(Default)]
pub(crate) struct FakeLinear {
    pub updates: Mutex<Vec<(String, Value)>>,
    pub comments: Mutex<Vec<(String, String)>>,
    pub delay: Mutex<Duration>,
    pub reject: AtomicBool,
}

impl FakeLinear {
    pub(crate) fn slow(&self, delay: Duration) {
        *self.delay.lock().unwrap() = delay;
    }

    pub(crate) fn posted(&self) -> Vec<(String, String)> {
        self.comments.lock().unwrap().clone()
    }

    pub(crate) fn updated(&self) -> Vec<(String, Value)> {
        self.updates.lock().unwrap().clone()
    }

    async fn wait(&self) {
        let delay = *self.delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
    }
}

#[async_trait]
impl LinearApi for FakeLinear {
    async fn issue_update(&self, issue_id: &str, input: Value) -> Result<(), String> {
        self.wait().await;
        if self.reject.load(Ordering::SeqCst) {
            return Err("rejected by the fake API".into());
        }
        self.updates
            .lock()
            .unwrap()
            .push((issue_id.to_string(), input));
        Ok(())
    }

    async fn comment_create(&self, issue_id: &str, body: &str) -> Result<CreatedComment, String> {
        self.wait().await;
        if self.reject.load(Ordering::SeqCst) {
            return Err("rejected by the fake API".into());
        }
        let mut comments = self.comments.lock().unwrap();
        comments.push((issue_id.to_string(), body.to_string()));
        Ok(CreatedComment {
            id: format!("comment-{}", comments.len()),
            created_at: "2026-12-15T10:00:00Z".into(),
        })
    }

    async fn issue_comments(&self, issue_id: &str) -> Result<Vec<RemoteComment>, String> {
        self.wait().await;
        Ok(self
            .comments
            .lock()
            .unwrap()
            .iter()
            .filter(|(issue, _)| issue == issue_id)
            .map(|(_, body)| RemoteComment {
                body: Some(body.clone()),
                author_id: None,
                created_at: Some("2026-12-15T10:00:00Z".into()),
            })
            .collect())
    }
}

#[derive(Default)]
pub(crate) struct FakeHttp {
    pub json: Mutex<HashMap<String, Value>>,
    pub gets: Mutex<Vec<String>>,
    pub downloads: Mutex<Vec<String>>,
    pub download_delay: Mutex<Duration>,
}

impl FakeHttp {
    pub(crate) fn script_json(&self, url_part: &str, body: Value) {
        self.json.lock().unwrap().insert(url_part.to_string(), body);
    }

    pub(crate) fn slow_download(&self, delay: Duration) {
        *self.download_delay.lock().unwrap() = delay;
    }

    pub(crate) fn requested(&self) -> usize {
        self.gets.lock().unwrap().len() + self.downloads.lock().unwrap().len()
    }

    pub(crate) fn downloaded(&self) -> Vec<String> {
        self.downloads.lock().unwrap().clone()
    }
}

#[async_trait]
impl HttpFetch for FakeHttp {
    async fn get_json(&self, url: &str) -> Result<Value, String> {
        self.gets.lock().unwrap().push(url.to_string());
        let scripted = self.json.lock().unwrap();
        scripted
            .iter()
            .find(|(part, _)| url.contains(part.as_str()))
            .map(|(_, body)| body.clone())
            .ok_or_else(|| format!("no scripted response for {url}"))
    }

    async fn download(&self, url: &str, dest: &Path) -> Result<u64, String> {
        self.downloads.lock().unwrap().push(url.to_string());
        let delay = *self.download_delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        std::fs::create_dir_all(dest.parent().unwrap_or(Path::new(".")))
            .map_err(|e| e.to_string())?;
        std::fs::write(dest, b"installer").map_err(|e| e.to_string())?;
        Ok(9)
    }
}

pub(crate) struct FakeProcess {
    pub ports: Mutex<Vec<u16>>,
    pub owners: Mutex<HashMap<u16, PortOwnerInfo>>,
    pub containers: Mutex<HashMap<u16, ContainerInfo>>,
    pub signals: Mutex<Vec<u32>>,
    pub stops: Mutex<Vec<String>>,
    pub own: u32,
}

impl Default for FakeProcess {
    fn default() -> Self {
        Self {
            ports: Mutex::new(Vec::new()),
            owners: Mutex::new(HashMap::new()),
            containers: Mutex::new(HashMap::new()),
            signals: Mutex::new(Vec::new()),
            stops: Mutex::new(Vec::new()),
            own: 7000,
        }
    }
}

impl FakeProcess {
    pub(crate) fn listen(&self, port: u16, owner: PortOwnerInfo) {
        let mut ports = self.ports.lock().unwrap();
        if !ports.contains(&port) {
            ports.push(port);
        }
        self.owners.lock().unwrap().insert(port, owner);
    }

    pub(crate) fn replace_owner(&self, port: u16, owner: PortOwnerInfo) {
        self.owners.lock().unwrap().insert(port, owner);
    }

    pub(crate) fn signalled(&self) -> Vec<u32> {
        self.signals.lock().unwrap().clone()
    }

    pub(crate) fn stopped(&self) -> Vec<String> {
        self.stops.lock().unwrap().clone()
    }
}

impl ProcessPort for FakeProcess {
    fn listening_ports(&self) -> Vec<u16> {
        self.ports.lock().unwrap().clone()
    }

    fn port_owner(&self, port: u16) -> Option<PortOwnerInfo> {
        self.owners.lock().unwrap().get(&port).cloned()
    }

    fn docker_container(&self, port: u16) -> Option<ContainerInfo> {
        self.containers.lock().unwrap().get(&port).cloned()
    }

    fn kill_pid(&self, pid: u32) -> Result<(), String> {
        self.signals.lock().unwrap().push(pid);
        Ok(())
    }

    fn docker_stop(&self, name: &str) -> Result<(), String> {
        self.stops.lock().unwrap().push(name.to_string());
        Ok(())
    }

    fn own_pid(&self) -> u32 {
        self.own
    }
}

#[derive(Default)]
pub(crate) struct FakeSecrets {
    pub store: Mutex<HashMap<String, String>>,
    pub delay: Mutex<Duration>,
    pub entered: AtomicBool,
    pub finished: AtomicBool,
}

impl FakeSecrets {
    pub(crate) fn slow(&self, delay: Duration) {
        *self.delay.lock().unwrap() = delay;
    }

    pub(crate) fn holds(&self, value: &str) -> bool {
        self.store.lock().unwrap().values().any(|v| v == value)
    }
}

impl SecretStore for FakeSecrets {
    fn get(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self.store.lock().unwrap().get(name).cloned())
    }

    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.entered.store(true, Ordering::SeqCst);
        let delay = *self.delay.lock().unwrap();
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        self.store
            .lock()
            .unwrap()
            .insert(name.to_string(), value.to_string());
        self.finished.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        self.store.lock().unwrap().remove(name);
        Ok(())
    }
}

pub(crate) struct FakePaths {
    pub log: PathBuf,
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub downloads: PathBuf,
    pub obsidian: PathBuf,
    pub scratchpad: PathBuf,
}

impl FakePaths {
    pub(crate) fn under(root: &Path) -> Self {
        Self {
            log: root.join("logs").join("nergal.log"),
            claude: root.join("claude").join("settings.json"),
            codex: root.join("codex").join("hooks.json"),
            downloads: root.join("downloads"),
            obsidian: root.join("no-global-override.json"),
            scratchpad: root.join("scratchpad"),
        }
    }
}

impl PathsPort for FakePaths {
    fn log_file(&self) -> PathBuf {
        self.log.clone()
    }

    fn claude_settings(&self) -> PathBuf {
        self.claude.clone()
    }

    fn codex_hooks(&self) -> PathBuf {
        self.codex.clone()
    }

    fn downloads_dir(&self) -> PathBuf {
        self.downloads.clone()
    }

    fn obsidian_override(&self) -> PathBuf {
        self.obsidian.clone()
    }

    fn scratchpad_root(&self) -> PathBuf {
        self.scratchpad.clone()
    }
}

#[derive(Default)]
pub(crate) struct FakePty {
    pub pastes: Mutex<Vec<(String, String, bool)>>,
}

impl PtyPort for FakePty {
    fn paste(&self, session_id: &str, text: &str, submit: bool) -> Result<(), String> {
        self.pastes
            .lock()
            .unwrap()
            .push((session_id.to_string(), text.to_string(), submit));
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct FakeApp {
    pub dev_port: Mutex<Option<u16>>,
    pub rescans: AtomicUsize,
    pub trust_refreshes: AtomicUsize,
    pub assets: Mutex<Vec<CheckedAsset>>,
    pub emitted: Mutex<Vec<(String, Value)>>,
    pub own_writes: Arc<crate::scratchpad::OwnWriteHashes>,
    pub template_watches: Mutex<Vec<Option<PathBuf>>>,
    pub templates_bound: Mutex<Option<String>>,
}

impl FakeApp {
    pub(crate) fn bind_templates_to(&self, workspace_id: &str) {
        *self.templates_bound.lock().unwrap() = Some(workspace_id.to_string());
    }

    pub(crate) fn template_rewatches(&self) -> Vec<Option<PathBuf>> {
        self.template_watches.lock().unwrap().clone()
    }

    pub(crate) fn serve_dev_frontend_on(&self, port: Option<u16>) {
        *self.dev_port.lock().unwrap() = port;
    }

    pub(crate) fn rescan_count(&self) -> usize {
        self.rescans.load(Ordering::SeqCst)
    }

    pub(crate) fn trust_refresh_count(&self) -> usize {
        self.trust_refreshes.load(Ordering::SeqCst)
    }

    pub(crate) fn events(&self, name: &str) -> Vec<Value> {
        self.emitted
            .lock()
            .unwrap()
            .iter()
            .filter(|(event, _)| event == name)
            .map(|(_, payload)| payload.clone())
            .collect()
    }
}

#[async_trait]
impl AppPort for FakeApp {
    fn app_port(&self) -> Option<u16> {
        *self.dev_port.lock().unwrap()
    }

    async fn rescan_agents(&self) {
        self.rescans.fetch_add(1, Ordering::SeqCst);
    }

    fn remember_assets(&self, assets: Vec<CheckedAsset>) {
        *self.assets.lock().unwrap() = assets;
    }

    fn checked_assets(&self) -> Vec<CheckedAsset> {
        self.assets.lock().unwrap().clone()
    }

    fn refresh_codex_trust(&self) {
        self.trust_refreshes.fetch_add(1, Ordering::SeqCst);
    }

    fn emit(&self, event: &str, payload: Value) {
        self.emitted
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }

    fn scratchpad_own_writes(&self) -> Arc<crate::scratchpad::OwnWriteHashes> {
        self.own_writes.clone()
    }

    fn rewatch_templates(&self, dir: Option<PathBuf>) -> Result<(), String> {
        self.template_watches.lock().unwrap().push(dir);
        Ok(())
    }

    fn templates_workspace(&self) -> Option<String> {
        self.templates_bound.lock().unwrap().clone()
    }
}

pub(crate) struct FakePorts {
    pub linear: Arc<FakeLinear>,
    pub http: Arc<FakeHttp>,
    pub process: Arc<FakeProcess>,
    pub secrets: Arc<FakeSecrets>,
    pub paths: Arc<FakePaths>,
    pub pty: Arc<FakePty>,
    pub app: Arc<FakeApp>,
}

/// The window of the fixtures shows the first seeded workspace.
fn window_on_w1() -> FakeApp {
    let app = FakeApp::default();
    app.bind_templates_to("W1");
    app
}

impl FakePorts {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            linear: Arc::default(),
            http: Arc::default(),
            process: Arc::default(),
            secrets: Arc::default(),
            paths: Arc::new(FakePaths::under(root)),
            pty: Arc::default(),
            app: Arc::new(window_on_w1()),
        }
    }

    pub(crate) fn ports(&self) -> IntegrationPorts {
        IntegrationPorts {
            linear: self.linear.clone(),
            http: self.http.clone(),
            process: self.process.clone(),
            secrets: self.secrets.clone(),
            paths: self.paths.clone(),
            pty: self.pty.clone(),
            app: self.app.clone(),
        }
    }
}
