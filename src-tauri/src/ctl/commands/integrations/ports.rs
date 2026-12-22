use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedComment {
    pub id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteComment {
    pub body: Option<String>,
    pub author_id: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteOrganization {
    pub id: String,
    pub name: String,
    pub url_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteViewer {
    pub id: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[async_trait]
pub trait LinearApi: Send + Sync {
    async fn issue_update(&self, issue_id: &str, input: Value) -> Result<(), String>;
    async fn comment_create(&self, issue_id: &str, body: &str) -> Result<CreatedComment, String>;
    async fn issue_comments(&self, issue_id: &str) -> Result<Vec<RemoteComment>, String>;
    async fn relation_create(
        &self,
        issue_id: &str,
        related_id: &str,
        kind: &str,
    ) -> Result<(), String>;
    async fn resolve_organization(&self, key: &str) -> Result<RemoteOrganization, String>;
    async fn viewer(&self) -> Result<RemoteViewer, String>;
    /// Fails when no call can reach Linear (no workspace, no key, a keyring that cannot be read),
    /// so a gated write learns it before it changes anything.
    async fn ready(&self) -> Result<(), String> {
        Ok(())
    }
    /// The four methods below only mean something for the port backed by the running app; a bare
    /// API client has no poller to report on or restart.
    fn sync_status(&self) -> crate::linear::SyncStatus {
        crate::linear::SyncStatus::default()
    }
    fn publish_sync_status(&self, _status: crate::linear::SyncStatus) {}
    fn restart_sync(&self) {}
    fn writeback(&self) -> Arc<crate::linear::writeback::WritebackRegistry> {
        Arc::default()
    }
}

pub const HTTP_NOT_FOUND: &str = "HTTP 404";

#[async_trait]
pub trait HttpFetch: Send + Sync {
    async fn get_json(&self, url: &str) -> Result<Value, String>;
    async fn download(&self, url: &str, dest: &Path) -> Result<u64, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortOwnerInfo {
    pub pid: u32,
    pub start_time: Option<u64>,
    pub label: String,
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerInfo {
    pub name: String,
    pub image: String,
}

pub trait ProcessPort: Send + Sync {
    fn listening_ports(&self) -> Vec<u16>;
    fn port_owner(&self, port: u16) -> Option<PortOwnerInfo>;
    fn docker_container(&self, port: u16) -> Option<ContainerInfo>;
    fn kill_pid(&self, pid: u32) -> Result<(), String>;
    fn docker_stop(&self, name: &str) -> Result<(), String>;
    fn own_pid(&self) -> u32;
}

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, String>;
    fn set(&self, name: &str, value: &str) -> Result<(), String>;
    fn delete(&self, name: &str) -> Result<(), String>;
    fn is_plaintext_fallback(&self, _name: &str) -> bool {
        false
    }
}

pub trait PathsPort: Send + Sync {
    fn log_file(&self) -> PathBuf;
    fn claude_settings(&self) -> PathBuf;
    fn codex_hooks(&self) -> PathBuf;
    fn downloads_dir(&self) -> PathBuf;
    fn obsidian_override(&self) -> PathBuf;
    fn scratchpad_root(&self) -> PathBuf;
}

pub trait PtyPort: Send + Sync {
    fn paste(&self, session_id: &str, text: &str, submit: bool) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[async_trait]
pub trait AppPort: Send + Sync {
    fn app_port(&self) -> Option<u16>;
    async fn rescan_agents(&self);
    fn remember_assets(&self, assets: Vec<CheckedAsset>);
    fn checked_assets(&self) -> Vec<CheckedAsset>;
    fn refresh_codex_trust(&self);
    fn emit(&self, event: &str, payload: Value);
    fn scratchpad_own_writes(&self) -> Arc<crate::scratchpad::OwnWriteHashes>;
    fn rewatch_templates(&self, dir: Option<PathBuf>) -> Result<(), String>;
    fn templates_workspace(&self) -> Option<String> {
        None
    }
    fn rebuild_pin_watcher(&self) {}
    fn request_restart(&self) -> Result<(), String>;
}

#[derive(Clone)]
pub struct IntegrationPorts {
    pub linear: Arc<dyn LinearApi>,
    pub http: Arc<dyn HttpFetch>,
    pub process: Arc<dyn ProcessPort>,
    pub secrets: Arc<dyn SecretStore>,
    pub paths: Arc<dyn PathsPort>,
    pub pty: Arc<dyn PtyPort>,
    pub app: Arc<dyn AppPort>,
}

const HEADLESS: &str = "not available without the app";

pub struct NoopPorts;

#[async_trait]
impl LinearApi for NoopPorts {
    async fn issue_update(&self, _issue_id: &str, _input: Value) -> Result<(), String> {
        Err(HEADLESS.into())
    }

    async fn comment_create(&self, _issue_id: &str, _body: &str) -> Result<CreatedComment, String> {
        Err(HEADLESS.into())
    }

    async fn issue_comments(&self, _issue_id: &str) -> Result<Vec<RemoteComment>, String> {
        Err(HEADLESS.into())
    }

    async fn relation_create(
        &self,
        _issue_id: &str,
        _related_id: &str,
        _kind: &str,
    ) -> Result<(), String> {
        Err(HEADLESS.into())
    }

    async fn resolve_organization(&self, _key: &str) -> Result<RemoteOrganization, String> {
        Err(HEADLESS.into())
    }

    async fn viewer(&self) -> Result<RemoteViewer, String> {
        Err(HEADLESS.into())
    }
}

#[async_trait]
impl HttpFetch for NoopPorts {
    async fn get_json(&self, _url: &str) -> Result<Value, String> {
        Err(HEADLESS.into())
    }

    async fn download(&self, _url: &str, _dest: &Path) -> Result<u64, String> {
        Err(HEADLESS.into())
    }
}

impl ProcessPort for NoopPorts {
    fn listening_ports(&self) -> Vec<u16> {
        Vec::new()
    }

    fn port_owner(&self, _port: u16) -> Option<PortOwnerInfo> {
        None
    }

    fn docker_container(&self, _port: u16) -> Option<ContainerInfo> {
        None
    }

    fn kill_pid(&self, _pid: u32) -> Result<(), String> {
        Err(HEADLESS.into())
    }

    fn docker_stop(&self, _name: &str) -> Result<(), String> {
        Err(HEADLESS.into())
    }

    fn own_pid(&self) -> u32 {
        std::process::id()
    }
}

impl SecretStore for NoopPorts {
    fn get(&self, _name: &str) -> Result<Option<String>, String> {
        Err(HEADLESS.into())
    }

    fn set(&self, _name: &str, _value: &str) -> Result<(), String> {
        Err(HEADLESS.into())
    }

    fn delete(&self, _name: &str) -> Result<(), String> {
        Err(HEADLESS.into())
    }
}

impl PathsPort for NoopPorts {
    fn log_file(&self) -> PathBuf {
        PathBuf::new()
    }

    fn claude_settings(&self) -> PathBuf {
        PathBuf::new()
    }

    fn codex_hooks(&self) -> PathBuf {
        PathBuf::new()
    }

    fn downloads_dir(&self) -> PathBuf {
        PathBuf::new()
    }

    fn obsidian_override(&self) -> PathBuf {
        PathBuf::new()
    }

    fn scratchpad_root(&self) -> PathBuf {
        PathBuf::new()
    }
}

impl PtyPort for NoopPorts {
    fn paste(&self, _session_id: &str, _text: &str, _submit: bool) -> Result<(), String> {
        Err(HEADLESS.into())
    }
}

#[async_trait]
impl AppPort for NoopPorts {
    fn app_port(&self) -> Option<u16> {
        None
    }

    fn request_restart(&self) -> Result<(), String> {
        Err(HEADLESS.into())
    }

    async fn rescan_agents(&self) {}

    fn remember_assets(&self, _assets: Vec<CheckedAsset>) {}

    fn checked_assets(&self) -> Vec<CheckedAsset> {
        Vec::new()
    }

    fn refresh_codex_trust(&self) {}

    fn emit(&self, _event: &str, _payload: Value) {}

    fn scratchpad_own_writes(&self) -> Arc<crate::scratchpad::OwnWriteHashes> {
        Arc::default()
    }

    fn rewatch_templates(&self, _dir: Option<PathBuf>) -> Result<(), String> {
        Ok(())
    }
}

impl IntegrationPorts {
    pub fn noop() -> Self {
        let noop = Arc::new(NoopPorts);
        Self {
            linear: noop.clone(),
            http: noop.clone(),
            process: noop.clone(),
            secrets: noop.clone(),
            paths: noop.clone(),
            pty: noop.clone(),
            app: noop,
        }
    }
}
