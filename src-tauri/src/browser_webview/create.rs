use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde_json::json;

use super::commands::BrowserEnv;
use super::crash_budget::crash_page_url;
use super::focus::{FocusEffect, FocusEvent};
use super::host::{ChildEvents, CreateSpec, PageEvent};
use super::page_events::{
    EMIT_INTERVAL, MAX_URL_BYTES, PageEventCoalescer, Submit, truncate_title,
};
use super::registry::CreationVerdict;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateOutcome {
    Created,
    Closing,
    Superseded,
}

/// Fires from the layout module's engine signals; every method copies out of the
/// registry and releases its lock before calling a hook or the emitter.
pub struct ChildEventSink {
    env: BrowserEnv,
    coalescer: Arc<Mutex<PageEventCoalescer>>,
}

impl ChildEventSink {
    pub fn new(env: BrowserEnv) -> Self {
        Self::with_interval(env, EMIT_INTERVAL)
    }

    pub fn with_interval(env: BrowserEnv, interval: Duration) -> Self {
        Self {
            env,
            coalescer: Arc::new(Mutex::new(PageEventCoalescer::new(interval))),
        }
    }

    fn emit_page_event(env: &BrowserEnv, event: &PageEvent) {
        env.emitter.emit_to(
            "main",
            "browser:page-event",
            serde_json::to_value(event).unwrap_or_default(),
        );
    }

    fn schedule_flush(&self, tab_id: String, wait: Duration) {
        let env = self.env.clone();
        let coalescer = self.coalescer.clone();
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            let held = coalescer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .flush(&tab_id, Instant::now());
            if let Some(event) = held
                && env.registry.exists(&tab_id)
            {
                Self::emit_page_event(&env, &event);
            }
        });
    }
}

impl ChildEvents for ChildEventSink {
    fn on_commit(&self, tab_id: &str) {
        self.env.registry.bump_commit(tab_id);
    }

    fn on_new_window(&self, tab_id: &str, url: &str) {
        if self.env.hooks.on_new_window(tab_id, url) {
            return;
        }
        self.env.emitter.emit_to(
            "main",
            "browser:new-window",
            json!({ "tab_id": tab_id, "url": url }),
        );
    }

    fn on_page_event(&self, mut event: PageEvent) {
        let registry = &self.env.registry;
        if !registry.exists(&event.tab_id) {
            return;
        }
        if event.url.len() > MAX_URL_BYTES {
            return;
        }
        if let Some(title) = &event.title {
            registry.set_page_title(&event.tab_id, &truncate_title(title));
        }
        registry.adopt_page_url(&event.tab_id, &event.url);
        let was_loading = registry
            .load_state(&event.tab_id)
            .is_some_and(|load| load.loading);
        if was_loading != event.loading {
            registry.mark_load(&event.tab_id, event.loading);
        }
        if event.url == crash_page_url()
            && let Some(real) = registry.current_url(&event.tab_id)
        {
            event.url = real;
        }
        let tab_id = event.tab_id.clone();
        let submitted = self
            .coalescer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .submit(event, Instant::now());
        match submitted {
            Submit::Emit(event) => Self::emit_page_event(&self.env, &event),
            Submit::FlushAfter(wait) => self.schedule_flush(tab_id, wait),
            Submit::Held => {}
        }
    }

    fn on_download(&self, view_label: &str, url: &str) {
        let Some(tab_id) = self.env.registry.tab_for_label(view_label) else {
            return;
        };
        self.env.emitter.emit_to(
            "main",
            "browser:download-blocked",
            json!({ "tab_id": tab_id, "url": url }),
        );
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Creation {
    pub epoch: u64,
    pub generation: u64,
}

const EVICTION_ATTEMPTS: usize = 3;

/// The only caller of `ChildHost::create`: opening a tab and recreating a dormant one
/// both end here, so eviction, supersession and the latest desired state behave the same.
/// Every error leaves the registry matching the host: a fresh open leaves no entry and a
/// recreation returns to `Dormant`.
pub fn create_child(
    env: &BrowserEnv,
    mut spec: CreateSpec,
    creation: Creation,
) -> Result<CreateOutcome> {
    let registry = &env.registry;
    if let Err(err) = make_room(env) {
        registry.fail_creation(&spec.tab_id, creation.generation);
        return Err(err);
    }
    let gate = registry.creation_gate(&spec.tab_id);
    let _held = gate.lock().unwrap_or_else(PoisonError::into_inner);
    spec.user_scripts = env.hooks.user_scripts(&spec.tab_id, &spec.session_id);
    let events: Arc<dyn ChildEvents> = Arc::new(ChildEventSink::new(env.clone()));
    if let Err(err) = env.host.create(&spec, events) {
        registry.fail_creation(&spec.tab_id, creation.generation);
        return Err(err);
    }
    match registry.finish_creation_for(&spec.tab_id, creation.epoch, creation.generation) {
        CreationVerdict::Closing => {
            env.host.close(&spec.label)?;
            Ok(CreateOutcome::Closing)
        }
        CreationVerdict::Superseded => {
            env.host.close(&spec.label)?;
            Ok(CreateOutcome::Superseded)
        }
        CreationVerdict::Proceed => {
            if let Err(err) = settle(env, &spec) {
                if let Err(close_err) = env.host.close(&spec.label) {
                    tracing::warn!("closing browser webview {} failed: {close_err}", spec.label);
                }
                registry.fail_creation(&spec.tab_id, creation.generation);
                return Err(err);
            }
            Ok(CreateOutcome::Created)
        }
    }
}

fn settle(env: &BrowserEnv, spec: &CreateSpec) -> Result<()> {
    if let Some(url) = env.registry.url(&spec.tab_id)
        && url != spec.url
    {
        env.host.navigate(&spec.label, &url)?;
    }
    apply_current(env, &spec.tab_id)
}

/// Closes the least recently shown hidden child when the cap is reached. The close runs
/// under the victim's creation gate so a recreation of it waits for the close to end.
fn make_room(env: &BrowserEnv) -> Result<()> {
    let registry = &env.registry;
    for _ in 0..EVICTION_ATTEMPTS {
        let Some(victim) = registry.evict_candidate() else {
            return Ok(());
        };
        let gate = registry.creation_gate(&victim);
        let _held = gate.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(label) = registry.claim_eviction(&victim) else {
            continue;
        };
        if let Err(err) = env.host.close(&label) {
            registry.restore_evicted(&victim);
            return Err(err);
        }
        return Ok(());
    }
    Ok(())
}

/// Applies the registry's latest desired state, never the arguments of the call that
/// triggered it, so a hide or navigation that raced a creation is not lost.
pub fn apply_current(env: &BrowserEnv, tab_id: &str) -> Result<()> {
    let gate = env.registry.apply_gate(tab_id);
    let _held = gate.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(plan) = env.registry.begin_apply(tab_id, Instant::now()) else {
        return Ok(());
    };
    let hiding = matches!(plan.focus_event, Some(FocusEvent::BeginHide { .. }));
    if hiding && let Some(event) = plan.focus_event {
        run_focus(env, tab_id, &plan.label, event)?;
    }
    env.host.apply(&plan.label, plan.visibility, plan.rect)?;
    if !hiding && let Some(event) = plan.focus_event {
        run_focus(env, tab_id, &plan.label, event)?;
    }
    Ok(())
}

pub(super) fn run_focus(
    env: &BrowserEnv,
    tab_id: &str,
    label: &str,
    event: FocusEvent,
) -> Result<()> {
    match env.registry.apply_focus(tab_id, event) {
        FocusEffect::None => Ok(()),
        FocusEffect::MoveToHost => env.host.focus_host(),
        FocusEffect::RestoreFocus if env.window_active() => env.host.focus(label),
        FocusEffect::RestoreFocus => Ok(()),
    }
}
