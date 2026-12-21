use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use url::Url;

use super::bounds::Rect;
use super::crash_budget::CrashAction;
use super::create::{CreateOutcome, Creation, apply_current, create_child, run_focus};
use super::focus::FocusEvent;
use super::hooks::ChildHooks;
use super::host::{ChildHost, CreateSpec, EventEmitter, HistoryAction};
use super::key_filter::{Chord, ChordKind, ChordSet, KeyedChord, static_code};
#[cfg(target_os = "linux")]
use super::layout_linux as layout;
#[cfg(not(target_os = "linux"))]
use super::layout_stub as layout;
use super::policy::{NavPolicy, label_for_tab};
use super::profile::{profile_data_dir, profile_data_dir_with, profile_dir, workspace_for_session};
use super::registry::{
    BrowserWebviewRegistry, CloseAction, Desired, EntryState, InsertOutcome, NewEntry, Recreation,
};
use crate::browser::validate_url;
use crate::db::SharedDb;

#[derive(Clone)]
pub struct BrowserEnv {
    pub registry: Arc<BrowserWebviewRegistry>,
    pub host: Arc<dyn ChildHost>,
    pub hooks: Arc<dyn ChildHooks>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub emitter: Arc<dyn EventEmitter>,
    pub policy: NavPolicy,
}

impl BrowserEnv {
    pub fn window_active(&self) -> bool {
        self.host.window_active()
    }
}

#[derive(Debug, Clone)]
pub struct OpenRequest {
    pub session_id: String,
    pub tab_id: String,
    pub url: String,
    pub rect: Rect,
    pub visible: bool,
    pub seq: u64,
}

#[derive(Debug, Clone)]
pub struct SetStateRequest {
    pub tab_id: String,
    pub rect: Rect,
    pub visible: bool,
    pub overlay: bool,
    pub seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenOutcome {
    Created,
    AlreadyExists,
    Superseded,
}

/// The panel tells a refused URL from an engine failure by this prefix: a refusal discards
/// the tab, anything else may fall back to the basic view.
pub const POLICY_DENIED_PREFIX: &str = "policy_denied: ";

fn denied(reason: impl std::fmt::Display) -> String {
    format!("{POLICY_DENIED_PREFIX}{reason}")
}

fn stringify<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

/// `platform_data_dir` is the value of `dirs::data_dir()`.
pub fn open_tab(
    env: &BrowserEnv,
    db: &SharedDb,
    platform_data_dir: Option<PathBuf>,
    req: OpenRequest,
) -> Result<OpenOutcome, String> {
    let url = validate_url(&req.url).map_err(denied)?;
    if !env.policy.allows(&url) {
        return Err(denied(format!("navigation to {url} is not allowed")));
    }
    let label = label_for_tab(&req.tab_id).map_err(stringify)?;
    let workspace_id = {
        let guard = db
            .lock()
            .map_err(|e| format!("database lock poisoned: {e}"))?;
        workspace_for_session(&guard, &req.session_id).map_err(stringify)?
    };
    let profile_dir = profile_data_dir_with(platform_data_dir)
        .and_then(|data_dir| profile_dir(&data_dir, &workspace_id))
        .map_err(stringify)?;

    let epoch = env.registry.epoch();
    let (inserted, generation) = env.registry.open_pending(NewEntry {
        tab_id: req.tab_id.clone(),
        label: label.clone(),
        session_id: req.session_id.clone(),
        workspace_id,
        url: url.to_string(),
        seq: req.seq,
        desired: Desired {
            rect: req.rect,
            visible: req.visible,
        },
    });
    if inserted == InsertOutcome::AlreadyExists {
        return Ok(OpenOutcome::AlreadyExists);
    }
    let desired = env.registry.desired(&req.tab_id).unwrap_or(Desired {
        rect: req.rect,
        visible: req.visible,
    });
    let spec = CreateSpec {
        tab_id: req.tab_id,
        label,
        session_id: req.session_id,
        profile_dir,
        url: url.to_string(),
        rect: desired.rect,
        visible: desired.visible,
        focused: false,
        policy: env.policy.clone(),
        user_scripts: Vec::new(),
    };
    let creation = Creation { epoch, generation };
    match create_child(env, spec, creation).map_err(stringify)? {
        CreateOutcome::Created => Ok(OpenOutcome::Created),
        CreateOutcome::Closing | CreateOutcome::Superseded => Ok(OpenOutcome::Superseded),
    }
}

pub fn set_state(env: &BrowserEnv, req: SetStateRequest) -> Result<(), String> {
    let registry = &env.registry;
    if !registry.upsert_desired(&req.tab_id, req.seq, req.rect, req.visible) {
        return Ok(());
    }
    match registry.state(&req.tab_id) {
        Some(EntryState::Live) => {
            registry.set_overlay_hint(&req.tab_id, req.overlay);
            apply_current(env, &req.tab_id).map_err(stringify)
        }
        Some(EntryState::Dormant) => recreate(env, &req.tab_id),
        _ => Ok(()),
    }
}

pub(crate) fn recreate(env: &BrowserEnv, tab_id: &str) -> Result<(), String> {
    let epoch = env.registry.epoch();
    let Some(recreation) = env.registry.begin_recreation(tab_id) else {
        return Ok(());
    };
    let creation = Creation {
        epoch,
        generation: recreation.generation,
    };
    let spec = match recreation_spec(env, recreation) {
        Ok(spec) => spec,
        Err(err) => {
            env.registry.fail_creation(tab_id, creation.generation);
            return Err(err);
        }
    };
    create_child(env, spec, creation).map_err(stringify)?;
    Ok(())
}

fn recreation_spec(env: &BrowserEnv, recreation: Recreation) -> Result<CreateSpec, String> {
    let target = Url::parse(&recreation.url).map_err(stringify)?;
    if !env.policy.allows(&target) {
        return Err(format!("navigation to {target} is not allowed"));
    }
    let profile_dir = profile_data_dir()
        .and_then(|data_dir| profile_dir(&data_dir, &recreation.workspace_id))
        .map_err(stringify)?;
    Ok(CreateSpec {
        tab_id: recreation.tab_id,
        label: recreation.label,
        session_id: recreation.session_id,
        profile_dir,
        url: recreation.url,
        rect: recreation.desired.rect,
        visible: recreation.desired.visible,
        focused: false,
        policy: env.policy.clone(),
        user_scripts: Vec::new(),
    })
}

pub fn navigate_tab(env: &BrowserEnv, tab_id: &str, url: &str) -> Result<(), String> {
    let target = validate_url(url)?;
    if !env.policy.allows(&target) {
        return Err(format!("navigation to {target} is not allowed"));
    }
    let url = target.to_string();
    let registry = &env.registry;
    let state = registry.state(tab_id);
    if !matches!(
        state,
        Some(EntryState::Pending | EntryState::Live | EntryState::Dormant)
    ) || !registry.set_url(tab_id, &url)
    {
        return Err(format!("unknown browser tab: {tab_id}"));
    }
    registry.clear_crashed(tab_id);
    if state == Some(EntryState::Live)
        && let Some(label) = registry.label_of(tab_id)
    {
        env.host.navigate(&label, &url).map_err(stringify)?;
    }
    Ok(())
}

pub fn history_action(env: &BrowserEnv, tab_id: &str, action: HistoryAction) -> Result<(), String> {
    let registry = &env.registry;
    let Some(label) = registry.label_of(tab_id) else {
        return Err(format!("unknown browser tab: {tab_id}"));
    };
    if registry.state(tab_id) != Some(EntryState::Live) {
        return Ok(());
    }
    let reload = matches!(action, HistoryAction::Reload | HistoryAction::HardReload);
    if reload
        && registry.is_crashed(tab_id)
        && let Some(url) = registry.url(tab_id)
    {
        registry.clear_crashed(tab_id);
        return env.host.navigate(&label, &url).map_err(stringify);
    }
    env.host.history(&label, action).map_err(stringify)
}

pub fn close_tab(env: &BrowserEnv, tab_id: &str) -> Result<(), String> {
    match env.registry.begin_close(tab_id) {
        CloseAction::Close(label) => {
            let gate = env.registry.creation_gate(tab_id);
            let _held = gate.lock().unwrap_or_else(PoisonError::into_inner);
            env.host.close(&label).map_err(stringify)
        }
        CloseAction::AfterCreation | CloseAction::Nothing => Ok(()),
    }
}

fn close_labels(env: &BrowserEnv, labels: Vec<String>) {
    for label in labels {
        if let Err(err) = env.host.close(&label) {
            tracing::warn!("closing browser webview {label} failed: {err}");
        }
    }
}

pub fn close_session(env: &BrowserEnv, session_id: &str) -> Result<(), String> {
    close_labels(env, env.registry.remove_session(session_id));
    Ok(())
}

pub fn close_all(env: &BrowserEnv) -> Result<(), String> {
    close_labels(env, env.registry.drain_all());
    env.hooks.on_close_all();
    Ok(())
}

pub fn handle_crash(env: &BrowserEnv, tab_id: &str, now: Instant) -> Result<CrashAction, String> {
    let registry = &env.registry;
    let (Some(action), Some(label)) = (
        registry.record_crash(tab_id, now),
        registry.label_of(tab_id),
    ) else {
        return Err(format!("unknown browser tab: {tab_id}"));
    };
    let target = match &action {
        CrashAction::Reload => registry.url(tab_id).unwrap_or_default(),
        CrashAction::CrashPage(page) => page.clone(),
    };
    env.host.navigate(&label, &target).map_err(stringify)?;
    Ok(action)
}

pub(crate) struct TauriEmitter(pub(crate) AppHandle);

impl EventEmitter for TauriEmitter {
    fn emit_to(&self, target: &str, event: &str, payload: serde_json::Value) {
        if let Err(err) = self.0.emit_to(target, event, payload) {
            tracing::warn!("emitting {event} failed: {err}");
        }
    }
}

pub(crate) fn env_from(app: &AppHandle) -> Result<BrowserEnv, String> {
    let registry = app
        .try_state::<Arc<BrowserWebviewRegistry>>()
        .ok_or("browser webview registry is not managed")?;
    let hooks = app
        .try_state::<Arc<dyn ChildHooks>>()
        .ok_or("browser webview hooks are not managed")?;
    let emitter: Arc<dyn EventEmitter> = Arc::new(TauriEmitter(app.clone()));
    #[cfg(target_os = "linux")]
    let host: Arc<dyn ChildHost> = Arc::new(layout::GtkHost::new(
        app.clone(),
        registry.inner().clone(),
        emitter.clone(),
    ));
    #[cfg(not(target_os = "linux"))]
    let host: Arc<dyn ChildHost> = Arc::new(layout::UnsupportedHost);
    Ok(BrowserEnv {
        registry: registry.inner().clone(),
        host,
        hooks: hooks.inner().clone(),
        emitter,
        policy: NavPolicy::new(app.config().build.dev_url.clone(), tauri::is_dev()),
    })
}

/// Every command that reaches the host waits on the main thread, so it runs on the
/// blocking pool instead of parking an async worker.
async fn blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| format!("browser webview task failed: {e}"))?
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordKindArg {
    Overlay,
    Move,
    Action,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChordArg {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    #[serde(default)]
    pub meta: bool,
    pub code: String,
    pub kind: ChordKindArg,
    #[serde(default)]
    pub key: Option<String>,
}

#[tauri::command]
pub async fn browser_webview_supported() -> bool {
    layout::supported()
}

// Tauri maps each command argument to a top-level JS key, so the flat shape shared with
// `set_state` costs one argument per field.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn browser_webview_open(
    app: AppHandle,
    db: State<'_, SharedDb>,
    session_id: String,
    tab_id: String,
    url: String,
    rect: Rect,
    visible: bool,
    seq: u64,
) -> Result<OpenOutcome, String> {
    let env = env_from(&app)?;
    let db = db.inner().clone();
    blocking(move || {
        let request = OpenRequest {
            session_id,
            tab_id,
            url,
            rect,
            visible,
            seq,
        };
        open_tab(&env, &db, dirs::data_dir(), request)
    })
    .await
}

#[tauri::command]
pub async fn browser_webview_set_state(
    app: AppHandle,
    tab_id: String,
    rect: Rect,
    visible: bool,
    overlay: bool,
    seq: u64,
) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || {
        set_state(
            &env,
            SetStateRequest {
                tab_id,
                rect,
                visible,
                overlay,
                seq,
            },
        )
    })
    .await
}

#[tauri::command]
pub async fn browser_webview_navigate(
    app: AppHandle,
    tab_id: String,
    url: String,
) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || navigate_tab(&env, &tab_id, &url)).await
}

#[tauri::command]
pub async fn browser_webview_history(
    app: AppHandle,
    tab_id: String,
    action: HistoryAction,
) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || history_action(&env, &tab_id, action)).await
}

#[tauri::command]
pub async fn browser_webview_focus(app: AppHandle, tab_id: String) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || focus_tab(&env, &tab_id)).await
}

/// The explicit activation also clears a page-focus memory the user left behind (a leader
/// sequence cancelled from the page), so a later overlay close cannot hand focus back to a
/// page they walked away from.
pub fn focus_tab(env: &BrowserEnv, tab_id: &str) -> Result<(), String> {
    let Some(label) = env.registry.label_of(tab_id) else {
        return Err(format!("unknown browser tab: {tab_id}"));
    };
    if env.registry.state(tab_id) != Some(EntryState::Live) {
        return Ok(());
    }
    env.registry.apply_focus(tab_id, FocusEvent::PageActivated);
    env.host.focus(&label).map_err(stringify)
}

pub fn hold_page_focus(env: &BrowserEnv, tab_id: &str) -> Result<bool, String> {
    if !env.registry.hold_page_focus(tab_id) {
        return Ok(false);
    }
    env.host.focus_host().map_err(stringify)?;
    Ok(true)
}

/// Steps the focus machine instead of focusing the page directly, so a click in the main
/// webview or the URL bar during the dialog, which already cleared the memory, keeps its focus.
pub fn release_page_focus(env: &BrowserEnv, tab_id: &str) -> Result<(), String> {
    let Some(label) = env.registry.label_of(tab_id) else {
        return Ok(());
    };
    run_focus(env, tab_id, &label, FocusEvent::DialogClosed).map_err(stringify)
}

#[tauri::command]
pub async fn browser_webview_release_page_focus(
    app: AppHandle,
    tab_id: String,
) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || release_page_focus(&env, &tab_id)).await
}

#[tauri::command]
pub async fn browser_webview_hold_page_focus(
    app: AppHandle,
    tab_id: String,
) -> Result<bool, String> {
    let env = env_from(&app)?;
    blocking(move || hold_page_focus(&env, &tab_id)).await
}

#[tauri::command]
pub async fn browser_webview_focus_host(app: AppHandle) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || env.host.focus_host().map_err(stringify)).await
}

#[tauri::command]
pub async fn browser_webview_set_key_intercepts(
    app: AppHandle,
    chords: Vec<ChordArg>,
) -> Result<(), String> {
    let env = env_from(&app)?;
    set_key_intercepts(&env, chords)
}

/// Applies every chord the key table can match and names the ones it cannot, so a
/// rebound shortcut is never dropped without the caller learning about it.
pub fn set_key_intercepts(env: &BrowserEnv, args: Vec<ChordArg>) -> Result<(), String> {
    let mut chords = Vec::new();
    let mut keyed = Vec::new();
    let mut unmapped = Vec::new();
    for arg in args {
        let Some(code) = static_code(&arg.code) else {
            unmapped.push(arg.code);
            continue;
        };
        let kind = match arg.kind {
            ChordKindArg::Overlay => ChordKind::Overlay,
            ChordKindArg::Move => ChordKind::Move,
            ChordKindArg::Action => ChordKind::Action,
        };
        let chord = Chord {
            ctrl: arg.ctrl,
            shift: arg.shift,
            alt: arg.alt,
            meta: arg.meta,
            code,
        };
        let mut glyphs = arg.key.as_deref().unwrap_or_default().chars();
        match (glyphs.next(), glyphs.next()) {
            (None, _) => chords.push((chord, kind)),
            (Some(key), None) => keyed.push(KeyedChord { chord, key, kind }),
            (Some(_), Some(_)) => {
                unmapped.push(format!("{} (key must be one character)", arg.code))
            }
        }
    }
    env.registry.set_chords(ChordSet { chords });
    env.registry.set_keyed_chords(keyed);
    if unmapped.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "key codes a browser page cannot report, so their chords are not intercepted: {}",
            unmapped.join(", ")
        ))
    }
}

#[tauri::command]
pub async fn browser_webview_release_focus(app: AppHandle, tab_id: String) -> Result<(), String> {
    let env = env_from(&app)?;
    env.registry.apply_focus(&tab_id, FocusEvent::ReleaseFocus);
    Ok(())
}

#[tauri::command]
pub async fn browser_webview_close(app: AppHandle, tab_id: String) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || close_tab(&env, &tab_id)).await
}

#[tauri::command]
pub async fn browser_webview_close_session(
    app: AppHandle,
    session_id: String,
) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || close_session(&env, &session_id)).await
}

#[tauri::command]
pub async fn browser_webview_close_all(app: AppHandle) -> Result<(), String> {
    let env = env_from(&app)?;
    blocking(move || close_all(&env)).await
}

#[tauri::command]
pub async fn browser_webview_app_port(app: AppHandle) -> Option<u16> {
    app_dev_port(&app)
}

pub(crate) fn app_dev_port(app: &AppHandle) -> Option<u16> {
    if !tauri::is_dev() {
        return None;
    }
    app.config()
        .build
        .dev_url
        .as_ref()
        .and_then(|url| url.port_or_known_default())
}
