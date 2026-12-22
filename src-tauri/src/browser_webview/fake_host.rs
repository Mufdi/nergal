use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use serde_json::Value;
use url::Url;

use super::bounds::Rect;
use super::commands::{BrowserEnv, OpenOutcome, OpenRequest};
use super::hooks::ChildHooks;
use super::host::{ChildEvents, ChildHost, CreateSpec, EventEmitter, HistoryAction, PageEvent};
use super::policy::NavPolicy;
use super::registry::BrowserWebviewRegistry;
use super::visibility::Visibility;
use crate::db::{Database, SharedDb};
use crate::models::{Session, SessionStatus};

pub(crate) type Log = Arc<Mutex<Vec<String>>>;

pub(crate) const DEV_URL: &str = "http://localhost:1420";

#[derive(Debug, Clone)]
pub(crate) enum HostCall {
    Create(CreateSpec),
    Apply {
        label: String,
        visibility: Visibility,
        rect: Rect,
    },
    Navigate {
        label: String,
        url: String,
    },
    History {
        label: String,
        action: HistoryAction,
    },
    Close(String),
    Focus(String),
    FocusHost,
}

type CreateHook = Box<dyn Fn(&CreateSpec) + Send + Sync>;

pub(crate) struct FakeChildHost {
    registry: Arc<BrowserWebviewRegistry>,
    log: Log,
    calls: Mutex<Vec<HostCall>>,
    lock_violations: AtomicUsize,
    on_create: Mutex<Option<CreateHook>>,
    events: Mutex<Option<Arc<dyn ChildEvents>>>,
    minimized: AtomicBool,
}

impl FakeChildHost {
    fn new(registry: Arc<BrowserWebviewRegistry>, log: Log) -> Self {
        Self {
            registry,
            log,
            calls: Mutex::new(Vec::new()),
            lock_violations: AtomicUsize::new(0),
            on_create: Mutex::new(None),
            events: Mutex::new(None),
            minimized: AtomicBool::new(false),
        }
    }

    fn record(&self, call: HostCall, note: String) {
        if !self.registry.lock_is_free() {
            self.lock_violations.fetch_add(1, Ordering::SeqCst);
        }
        self.log.lock().unwrap().push(note);
        self.calls.lock().unwrap().push(call);
    }

    pub(crate) fn calls(&self) -> Vec<HostCall> {
        self.calls.lock().unwrap().clone()
    }

    pub(crate) fn creates(&self) -> Vec<CreateSpec> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                HostCall::Create(spec) => Some(spec),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn closes(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                HostCall::Close(label) => Some(label),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn applies(&self) -> Vec<(String, Visibility, Rect)> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                HostCall::Apply {
                    label,
                    visibility,
                    rect,
                } => Some((label, visibility, rect)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn navigates(&self) -> Vec<(String, String)> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                HostCall::Navigate { label, url } => Some((label, url)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn histories(&self) -> Vec<(String, HistoryAction)> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                HostCall::History { label, action } => Some((label, action)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn focus_calls(&self) -> Vec<HostCall> {
        self.calls()
            .into_iter()
            .filter(|c| matches!(c, HostCall::Focus(_) | HostCall::FocusHost))
            .collect()
    }

    pub(crate) fn lock_violations(&self) -> usize {
        self.lock_violations.load(Ordering::SeqCst)
    }

    pub(crate) fn set_minimized(&self, minimized: bool) {
        self.minimized.store(minimized, Ordering::SeqCst);
    }

    pub(crate) fn on_create(&self, hook: impl Fn(&CreateSpec) + Send + Sync + 'static) {
        *self.on_create.lock().unwrap() = Some(Box::new(hook));
    }

    fn sink(&self) -> Arc<dyn ChildEvents> {
        self.events
            .lock()
            .unwrap()
            .clone()
            .expect("no child was created, so no event sink was handed to the host")
    }

    pub(crate) fn fire_commit(&self, tab_id: &str) {
        self.sink().on_commit(tab_id);
    }

    pub(crate) fn fire_new_window(&self, tab_id: &str, url: &str) {
        self.sink().on_new_window(tab_id, url);
    }

    pub(crate) fn fire_page_event(&self, event: PageEvent) {
        self.sink().on_page_event(event);
    }

    pub(crate) fn fire_download(&self, view_label: &str, url: &str) {
        self.sink().on_download(view_label, url);
    }
}

impl ChildHost for FakeChildHost {
    fn create(&self, spec: &CreateSpec, events: Arc<dyn ChildEvents>) -> Result<()> {
        self.record(
            HostCall::Create(spec.clone()),
            format!("host:create:{}", spec.label),
        );
        *self.events.lock().unwrap() = Some(events);
        if let Some(hook) = self.on_create.lock().unwrap().as_ref() {
            hook(spec);
        }
        Ok(())
    }

    fn apply(&self, label: &str, visibility: Visibility, rect: Rect) -> Result<()> {
        self.record(
            HostCall::Apply {
                label: label.to_string(),
                visibility,
                rect,
            },
            format!("host:apply:{label}"),
        );
        Ok(())
    }

    fn navigate(&self, label: &str, url: &str) -> Result<()> {
        self.record(
            HostCall::Navigate {
                label: label.to_string(),
                url: url.to_string(),
            },
            format!("host:navigate:{label}"),
        );
        Ok(())
    }

    fn history(&self, label: &str, action: HistoryAction) -> Result<()> {
        self.record(
            HostCall::History {
                label: label.to_string(),
                action,
            },
            format!("host:history:{label}"),
        );
        Ok(())
    }

    fn close(&self, label: &str) -> Result<()> {
        self.record(
            HostCall::Close(label.to_string()),
            format!("host:close:{label}"),
        );
        Ok(())
    }

    fn focus(&self, label: &str) -> Result<()> {
        self.record(
            HostCall::Focus(label.to_string()),
            format!("host:focus:{label}"),
        );
        Ok(())
    }

    fn focus_host(&self) -> Result<()> {
        self.record(HostCall::FocusHost, "host:focus-host".to_string());
        Ok(())
    }

    fn window_active(&self) -> bool {
        !self.minimized.load(Ordering::SeqCst)
    }
}

pub(crate) struct FakeHooks {
    registry: Arc<BrowserWebviewRegistry>,
    log: Log,
    handles_new_window: AtomicBool,
    lock_violations: AtomicUsize,
    close_all_epochs: Mutex<Vec<u64>>,
}

impl FakeHooks {
    pub(crate) fn handle_new_windows(&self, handled: bool) {
        self.handles_new_window.store(handled, Ordering::SeqCst);
    }

    pub(crate) fn lock_violations(&self) -> usize {
        self.lock_violations.load(Ordering::SeqCst)
    }

    pub(crate) fn close_all_epochs(&self) -> Vec<u64> {
        self.close_all_epochs.lock().unwrap().clone()
    }

    fn check_lock(&self) {
        if !self.registry.lock_is_free() {
            self.lock_violations.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl ChildHooks for FakeHooks {
    fn on_new_window(&self, tab_id: &str, url: &str) -> bool {
        self.check_lock();
        self.log
            .lock()
            .unwrap()
            .push(format!("hook:new-window:{tab_id}:{url}"));
        self.handles_new_window.load(Ordering::SeqCst)
    }

    fn on_close_all(&self) {
        self.check_lock();
        self.log.lock().unwrap().push("hook:close-all".to_string());
        self.close_all_epochs
            .lock()
            .unwrap()
            .push(self.registry.epoch());
    }
}

pub(crate) struct FakeEmitter {
    registry: Arc<BrowserWebviewRegistry>,
    log: Log,
    emitted: Mutex<Vec<(String, String, Value)>>,
    lock_violations: AtomicUsize,
}

impl FakeEmitter {
    pub(crate) fn emitted(&self) -> Vec<(String, String, Value)> {
        self.emitted.lock().unwrap().clone()
    }

    pub(crate) fn events_named(&self, event: &str) -> Vec<Value> {
        self.emitted()
            .into_iter()
            .filter(|(_, name, _)| name == event)
            .map(|(_, _, payload)| payload)
            .collect()
    }

    pub(crate) fn lock_violations(&self) -> usize {
        self.lock_violations.load(Ordering::SeqCst)
    }
}

impl EventEmitter for FakeEmitter {
    fn emit_to(&self, target: &str, event: &str, payload: Value) {
        if !self.registry.lock_is_free() {
            self.lock_violations.fetch_add(1, Ordering::SeqCst);
        }
        self.log.lock().unwrap().push(format!("emit:{event}"));
        self.emitted
            .lock()
            .unwrap()
            .push((target.to_string(), event.to_string(), payload));
    }
}

pub(crate) struct Rig {
    pub env: BrowserEnv,
    pub registry: Arc<BrowserWebviewRegistry>,
    pub host: Arc<FakeChildHost>,
    pub hooks: Arc<FakeHooks>,
    pub emitter: Arc<FakeEmitter>,
    pub log: Log,
    pub db: SharedDb,
    pub data_dir: tempfile::TempDir,
}

pub(crate) fn session(id: &str, workspace_id: &str) -> Session {
    Session {
        id: id.into(),
        name: id.into(),
        workspace_id: workspace_id.into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: "claude-code".into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    }
}

pub(crate) fn database_with(sessions: &[(&str, &str)]) -> Database {
    let db = Database::open_in_memory().unwrap();
    let mut created: Vec<&str> = Vec::new();
    for (session_id, workspace_id) in sessions {
        if !created.contains(workspace_id) {
            let repo_path = format!("repo-{}", created.len());
            db.create_workspace(workspace_id, workspace_id, &repo_path)
                .unwrap();
            created.push(workspace_id);
        }
        db.create_session(&session(session_id, workspace_id))
            .unwrap();
    }
    db
}

pub(crate) fn rig_with(sessions: &[(&str, &str)]) -> Rig {
    let registry = Arc::new(BrowserWebviewRegistry::new());
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let host = Arc::new(FakeChildHost::new(registry.clone(), log.clone()));
    let hooks = Arc::new(FakeHooks {
        registry: registry.clone(),
        log: log.clone(),
        handles_new_window: AtomicBool::new(false),
        lock_violations: AtomicUsize::new(0),
        close_all_epochs: Mutex::new(Vec::new()),
    });
    let emitter = Arc::new(FakeEmitter {
        registry: registry.clone(),
        log: log.clone(),
        emitted: Mutex::new(Vec::new()),
        lock_violations: AtomicUsize::new(0),
    });
    let env = BrowserEnv {
        registry: registry.clone(),
        host: host.clone(),
        hooks: hooks.clone(),
        emitter: emitter.clone(),
        policy: NavPolicy::new(Some(Url::parse(DEV_URL).unwrap()), true),
    };
    Rig {
        env,
        registry,
        host,
        hooks,
        emitter,
        log,
        db: Arc::new(Mutex::new(database_with(sessions))),
        data_dir: tempfile::tempdir().unwrap(),
    }
}

pub(crate) fn rig() -> Rig {
    rig_with(&[("s1", "ws-7f3a"), ("s2", "ws-7f3a"), ("s3", "ws-b")])
}

pub(crate) const SLOT: Rect = Rect {
    x: 600,
    y: 80,
    w: 500,
    h: 700,
};

impl Rig {
    pub(crate) fn platform_data_dir(&self) -> Option<PathBuf> {
        Some(self.data_dir.path().to_path_buf())
    }

    pub(crate) fn profile_dir(&self, workspace_id: &str) -> PathBuf {
        self.data_dir
            .path()
            .join("nergal")
            .join("browser-profiles")
            .join(workspace_id)
    }

    pub(crate) fn request(&self, session_id: &str, tab_id: &str, url: &str) -> OpenRequest {
        OpenRequest {
            session_id: session_id.into(),
            tab_id: tab_id.into(),
            url: url.into(),
            rect: SLOT,
            visible: true,
            seq: 1,
        }
    }

    pub(crate) fn open(&self, session_id: &str, tab_id: &str) -> Result<OpenOutcome, String> {
        self.open_url(session_id, tab_id, "https://a.test/")
    }

    pub(crate) fn open_url(
        &self,
        session_id: &str,
        tab_id: &str,
        url: &str,
    ) -> Result<OpenOutcome, String> {
        super::commands::open_tab(
            &self.env,
            &self.db,
            self.platform_data_dir(),
            self.request(session_id, tab_id, url),
        )
    }
}
