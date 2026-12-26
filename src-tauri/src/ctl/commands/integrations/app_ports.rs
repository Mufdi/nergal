use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::ports::{
    AppPort, CheckedAsset, ContainerInfo, CreatedComment, HTTP_NOT_FOUND, HttpFetch,
    IntegrationPorts, LinearApi, PathsPort, PortOwnerInfo, ProcessPort, PtyPort, RemoteComment,
    RemoteOrganization, RemoteViewer, SecretStore,
};
use crate::db::SharedDb;
use crate::linear::client::LinearClient;

const KEYRING_SERVICE: &str = "nergal";
const JSON_TIMEOUT: Duration = Duration::from_secs(15);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);

pub fn production(app: AppHandle, db: SharedDb) -> IntegrationPorts {
    IntegrationPorts {
        linear: Arc::new(ActiveWorkspaceLinear {
            db,
            app: app.clone(),
        }),
        http: Arc::new(ReqwestHttp),
        process: Arc::new(OsProcess),
        secrets: Arc::new(KeyringSecrets),
        paths: Arc::new(AppPaths { app: app.clone() }),
        pty: Arc::new(AppPty { app: app.clone() }),
        app: Arc::new(TauriApp {
            app,
            assets: Mutex::new(Vec::new()),
        }),
    }
}

fn error_text(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

#[async_trait]
impl LinearApi for LinearClient {
    async fn issue_update(&self, issue_id: &str, input: Value) -> Result<(), String> {
        self.issue_update_value(issue_id, input)
            .await
            .map(|_| ())
            .map_err(error_text)
    }

    async fn comment_create(&self, issue_id: &str, body: &str) -> Result<CreatedComment, String> {
        let (id, created_at) = self
            .comment_create_full(issue_id, body)
            .await
            .map_err(error_text)?;
        Ok(CreatedComment {
            id,
            created_at: created_at.unwrap_or_default(),
        })
    }

    async fn issue_comments(&self, issue_id: &str) -> Result<Vec<RemoteComment>, String> {
        let detail = self.issue_detail(issue_id).await.map_err(error_text)?;
        Ok(detail
            .comments
            .into_iter()
            .map(|comment| RemoteComment {
                body: comment.body,
                author_id: comment.user.map(|user| user.id),
                created_at: comment.created_at,
            })
            .collect())
    }

    async fn relation_create(
        &self,
        issue_id: &str,
        related_id: &str,
        kind: &str,
    ) -> Result<(), String> {
        self.issue_relation_create(issue_id, related_id, kind)
            .await
            .map_err(error_text)
    }

    async fn resolve_organization(&self, _key: &str) -> Result<RemoteOrganization, String> {
        let org = LinearClient::resolve_organization(self)
            .await
            .map_err(error_text)?;
        Ok(RemoteOrganization {
            id: org.id,
            name: org.name,
            url_key: org.url_key,
        })
    }

    async fn viewer(&self) -> Result<RemoteViewer, String> {
        let viewer = self.get_viewer().await.map_err(error_text)?;
        Ok(RemoteViewer {
            id: viewer.id,
            name: viewer.name,
            email: viewer.email,
        })
    }
}

/// The key belongs to whichever workspace is active at call time, so the client is built per call.
struct ActiveWorkspaceLinear {
    db: SharedDb,
    app: AppHandle,
}

impl ActiveWorkspaceLinear {
    async fn client(&self) -> Result<LinearClient, String> {
        let stored = crate::linear::load_active_stored_key(&self.db).await?;
        crate::linear::build_client(stored.key).map_err(error_text)
    }
}

#[async_trait]
impl LinearApi for ActiveWorkspaceLinear {
    async fn issue_update(&self, issue_id: &str, input: Value) -> Result<(), String> {
        LinearApi::issue_update(&self.client().await?, issue_id, input).await
    }

    async fn comment_create(&self, issue_id: &str, body: &str) -> Result<CreatedComment, String> {
        LinearApi::comment_create(&self.client().await?, issue_id, body).await
    }

    async fn issue_comments(&self, issue_id: &str) -> Result<Vec<RemoteComment>, String> {
        LinearApi::issue_comments(&self.client().await?, issue_id).await
    }

    async fn relation_create(
        &self,
        issue_id: &str,
        related_id: &str,
        kind: &str,
    ) -> Result<(), String> {
        LinearApi::relation_create(&self.client().await?, issue_id, related_id, kind).await
    }

    /// The key being added is not stored yet, so it builds the client instead of the active one.
    async fn resolve_organization(&self, key: &str) -> Result<RemoteOrganization, String> {
        let client = crate::linear::build_client(key.to_string()).map_err(error_text)?;
        LinearApi::resolve_organization(&client, key).await
    }

    async fn viewer(&self) -> Result<RemoteViewer, String> {
        LinearApi::viewer(&self.client().await?).await
    }

    async fn ready(&self) -> Result<(), String> {
        self.client().await.map(|_| ())
    }

    fn sync_status(&self) -> crate::linear::SyncStatus {
        self.app
            .try_state::<crate::linear::LinearSyncState>()
            .map(|state| state.snapshot())
            .unwrap_or_default()
    }

    fn publish_sync_status(&self, status: crate::linear::SyncStatus) {
        crate::linear::set_status(&self.app, status);
    }

    fn restart_sync(&self) {
        crate::linear::restart(&self.app);
    }

    fn writeback(&self) -> Arc<crate::linear::writeback::WritebackRegistry> {
        self.app
            .try_state::<crate::linear::writeback::WritebackRegistry>()
            .map(|registry| Arc::new(registry.inner().clone()))
            .unwrap_or_default()
    }
}

struct ReqwestHttp;

impl ReqwestHttp {
    fn client(timeout: Duration) -> Result<reqwest::Client, String> {
        crate::http_client::builder()
            .user_agent(crate::updater::USER_AGENT)
            .timeout(timeout)
            .build()
            .map_err(|e| format!("http client: {e}"))
    }
}

#[async_trait]
impl HttpFetch for ReqwestHttp {
    async fn get_json(&self, url: &str) -> Result<Value, String> {
        let response = Self::client(JSON_TIMEOUT)?
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("request failed: {e}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(if status == reqwest::StatusCode::NOT_FOUND {
                HTTP_NOT_FOUND.to_string()
            } else {
                format!("HTTP {}", status.as_u16())
            });
        }
        response
            .json()
            .await
            .map_err(|e| format!("response body: {e}"))
    }

    async fn download(&self, url: &str, dest: &Path) -> Result<u64, String> {
        let mut response = Self::client(DOWNLOAD_TIMEOUT)?
            .get(url)
            .send()
            .await
            .map_err(|e| format!("download: {e}"))?;
        if !response.status().is_success() {
            return Err(format!("download returned {}", response.status()));
        }
        if let Some(dir) = dest.parent() {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|e| format!("create downloads dir: {e}"))?;
        }
        let mut partial = dest.as_os_str().to_owned();
        partial.push(".part");
        let partial = PathBuf::from(partial);
        let written = stream_to(&mut response, &partial).await;
        match written {
            Ok(size) => {
                tokio::fs::rename(&partial, dest)
                    .await
                    .map_err(|e| format!("save: {e}"))?;
                Ok(size)
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&partial).await;
                Err(error)
            }
        }
    }
}

async fn stream_to(response: &mut reqwest::Response, path: &Path) -> Result<u64, String> {
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|e| format!("save: {e}"))?;
    let mut size = 0u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("download body: {e}"))?
    {
        size += chunk.len() as u64;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("save: {e}"))?;
    }
    file.flush().await.map_err(|e| format!("save: {e}"))?;
    Ok(size)
}

struct OsProcess;

impl ProcessPort for OsProcess {
    fn listening_ports(&self) -> Vec<u16> {
        crate::platform_proc::listening_ports()
    }

    fn port_owner(&self, port: u16) -> Option<PortOwnerInfo> {
        let owner = crate::platform_proc::port_owner(port)?;
        Some(PortOwnerInfo {
            pid: owner.pid,
            start_time: crate::platform_proc::start_time_of(owner.pid),
            label: crate::browser::owner_label(&owner),
            project: owner.cwd_basename,
        })
    }

    fn docker_container(&self, port: u16) -> Option<ContainerInfo> {
        crate::browser::docker_container_for_port(port).map(|found| ContainerInfo {
            name: found.label,
            image: found.project.unwrap_or_default(),
        })
    }

    fn kill_pid(&self, pid: u32) -> Result<(), String> {
        crate::platform_proc::kill_pid(pid).map_err(|e| format!("kill({pid}) failed: {e}"))
    }

    fn docker_stop(&self, name: &str) -> Result<(), String> {
        crate::browser::docker_stop(name)
    }

    fn own_pid(&self) -> u32 {
        std::process::id()
    }
}

/// An error never carries the value, only the keyring's own reason.
struct KeyringSecrets;

impl KeyringSecrets {
    fn entry(name: &str) -> Result<keyring_core::Entry, String> {
        crate::secret_store::entry(KEYRING_SERVICE, name)
            .map_err(|e| format!("keyring entry init: {e}"))
    }
}

impl SecretStore for KeyringSecrets {
    fn get(&self, name: &str) -> Result<Option<String>, String> {
        if let Some(org) = crate::linear::auth::org_of_account(name) {
            return crate::linear::auth::load_key_for(org)
                .map(|stored| stored.map(|stored| stored.key))
                .map_err(error_text);
        }
        match Self::entry(name)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("keyring read failed: {e}")),
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        if let Some(org) = crate::linear::auth::org_of_account(name) {
            return crate::linear::auth::store_key_for(org, value)
                .map(|_| ())
                .map_err(error_text);
        }
        Self::entry(name)?
            .set_password(value)
            .map_err(|e| format!("keyring write failed: {e}"))
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        if let Some(org) = crate::linear::auth::org_of_account(name) {
            return crate::linear::auth::remove_key_for(org).map_err(error_text);
        }
        match Self::entry(name)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("keyring delete failed: {e}")),
        }
    }

    fn is_plaintext_fallback(&self, name: &str) -> bool {
        crate::linear::auth::org_of_account(name)
            .and_then(|org| crate::linear::auth::load_key_for(org).ok().flatten())
            .is_some_and(|stored| stored.on_disk)
    }
}

struct AppPaths {
    app: AppHandle,
}

impl PathsPort for AppPaths {
    fn log_file(&self) -> PathBuf {
        crate::updater::log_path()
    }

    fn claude_settings(&self) -> PathBuf {
        crate::setup::settings_path().unwrap_or_default()
    }

    fn codex_hooks(&self) -> PathBuf {
        crate::agents::codex::setup::codex_hooks_path().unwrap_or_default()
    }

    fn downloads_dir(&self) -> PathBuf {
        crate::updater::resolve_downloads_dir().unwrap_or_default()
    }

    fn obsidian_override(&self) -> PathBuf {
        crate::obsidian::config::global_toml_path().unwrap_or_default()
    }

    fn scratchpad_root(&self) -> PathBuf {
        self.app
            .try_state::<crate::scratchpad::commands::ScratchpadState>()
            .map(|state| state.current_root())
            .unwrap_or_default()
    }
}

struct AppPty {
    app: AppHandle,
}

impl PtyPort for AppPty {
    fn paste(&self, session_id: &str, text: &str, submit: bool) -> Result<(), String> {
        if submit {
            return crate::pty::paste_and_submit_settled(&self.app, session_id, text);
        }
        let pty = self
            .app
            .try_state::<crate::pty::PtyManager>()
            .ok_or_else(|| "PtyManager state unavailable".to_string())?;
        crate::pty::paste_to_session(pty.inner(), session_id, text, false)
    }
}

struct TauriApp {
    app: AppHandle,
    assets: Mutex<Vec<CheckedAsset>>,
}

#[async_trait]
impl AppPort for TauriApp {
    fn app_port(&self) -> Option<u16> {
        crate::browser_webview::commands::app_dev_port(&self.app)
    }

    /// `request_restart` is the path the updater's relaunch takes; only this thread calls it, so a
    /// late frontend report cannot start a second restart.
    fn request_restart(&self) -> Result<(), String> {
        let app = self.app.clone();
        let ready = match self.app.try_state::<super::restart::RestartReady>() {
            Some(state) => match state.arm() {
                Some(rx) => Some(rx),
                None => return Ok(()),
            },
            None => None,
        };
        let _ = self.app.emit("app:before-restart", ());
        std::thread::Builder::new()
            .name("ctl-app-restart".into())
            .spawn(move || {
                super::restart::restart_after_ready(
                    |budget| match ready {
                        Some(rx) => {
                            let started = std::time::Instant::now();
                            rx.recv_timeout(budget).ok().map(|()| started.elapsed())
                        }
                        None => {
                            std::thread::sleep(super::restart::RESTART_FLOOR);
                            None
                        }
                    },
                    std::thread::sleep,
                    || app.request_restart(),
                );
            })
            .map(|_| ())
            .map_err(|e| format!("restart thread: {e}"))
    }

    async fn rescan_agents(&self) {
        if let Some(agents) = self
            .app
            .try_state::<crate::agents::state::AgentRuntimeState>()
        {
            crate::hooks::server::rescan_agents(&self.app, agents.inner()).await;
        }
    }

    fn remember_assets(&self, assets: Vec<CheckedAsset>) {
        if let Ok(mut held) = self.assets.lock() {
            *held = assets;
        }
    }

    fn checked_assets(&self) -> Vec<CheckedAsset> {
        self.assets
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }

    fn refresh_codex_trust(&self) {
        if let Some(agents) = self
            .app
            .try_state::<crate::agents::state::AgentRuntimeState>()
        {
            crate::agents::codex::hook_trust::request_refresh(&self.app, agents.inner());
        }
    }

    fn emit(&self, event: &str, payload: Value) {
        if let Err(error) = self.app.emit(event, payload) {
            tracing::warn!("emit {event} failed: {error}");
        }
    }

    fn scratchpad_own_writes(&self) -> Arc<crate::scratchpad::OwnWriteHashes> {
        self.app
            .try_state::<crate::scratchpad::commands::ScratchpadState>()
            .map(|state| state.own_writes.clone())
            .unwrap_or_default()
    }

    fn rewatch_templates(&self, dir: Option<PathBuf>) -> Result<(), String> {
        let state = self
            .app
            .try_state::<crate::obsidian::templates_watcher::TemplatesWatcherState>()
            .ok_or_else(|| "templates watcher state unavailable".to_string())?;
        state.rewatch(dir, self.app.clone()).map_err(error_text)
    }

    fn templates_workspace(&self) -> Option<String> {
        self.app
            .try_state::<crate::obsidian::templates_watcher::TemplatesWatcherState>()
            .and_then(|state| state.bound_workspace())
    }

    fn rebuild_pin_watcher(&self) {
        let (Some(db), Some(watcher)) = (
            self.app.try_state::<SharedDb>(),
            self.app
                .try_state::<crate::obsidian::pinned_notes_watcher::PinnedNotesWatcherState>(),
        ) else {
            return;
        };
        crate::commands::rebuild_pinned_watcher(&db, &watcher, &self.app);
    }
}
