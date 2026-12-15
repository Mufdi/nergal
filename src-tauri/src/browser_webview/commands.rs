use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use super::bounds::Rect;
use super::crash_budget::CrashAction;
use super::hooks::ChildHooks;
use super::host::{ChildHost, EventEmitter, HistoryAction};
use super::policy::NavPolicy;
use super::registry::BrowserWebviewRegistry;
use crate::db::SharedDb;

#[derive(Clone)]
pub struct BrowserEnv {
    pub registry: Arc<BrowserWebviewRegistry>,
    pub host: Arc<dyn ChildHost>,
    pub hooks: Arc<dyn ChildHooks>,
    pub emitter: Arc<dyn EventEmitter>,
    pub policy: NavPolicy,
}

impl BrowserEnv {
    pub fn window_active(&self) -> bool {
        true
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenOutcome {
    Created,
    AlreadyExists,
    Superseded,
}

/// `platform_data_dir` is the value of `dirs::data_dir()`.
pub fn open_tab(
    _env: &BrowserEnv,
    _db: &SharedDb,
    _platform_data_dir: Option<PathBuf>,
    _req: OpenRequest,
) -> Result<OpenOutcome, String> {
    Err("not implemented".into())
}

pub fn set_state(_env: &BrowserEnv, _req: SetStateRequest) -> Result<(), String> {
    Err("not implemented".into())
}

pub fn navigate_tab(_env: &BrowserEnv, _tab_id: &str, _url: &str) -> Result<(), String> {
    Err("not implemented".into())
}

pub fn history_action(
    _env: &BrowserEnv,
    _tab_id: &str,
    _action: HistoryAction,
) -> Result<(), String> {
    Err("not implemented".into())
}

pub fn close_tab(_env: &BrowserEnv, _tab_id: &str) -> Result<(), String> {
    Err("not implemented".into())
}

pub fn close_session(_env: &BrowserEnv, _session_id: &str) -> Result<(), String> {
    Err("not implemented".into())
}

pub fn close_all(_env: &BrowserEnv) -> Result<(), String> {
    Err("not implemented".into())
}

pub fn handle_crash(
    _env: &BrowserEnv,
    _tab_id: &str,
    _now: Instant,
) -> Result<CrashAction, String> {
    Err("not implemented".into())
}
