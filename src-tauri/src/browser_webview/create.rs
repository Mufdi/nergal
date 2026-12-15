use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use serde_json::json;

use super::commands::BrowserEnv;
use super::focus::{FocusEffect, FocusEvent};
use super::host::{ChildEvents, CreateSpec, PageEvent};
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
    // Read only by the GTK host of FRI-694.
    #[allow(dead_code)]
    env: BrowserEnv,
}

impl ChildEventSink {
    pub fn new(env: BrowserEnv) -> Self {
        Self { env }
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
        registry.set_current_url(&event.tab_id, &event.url);
        let was_loading = registry
            .load_state(&event.tab_id)
            .is_some_and(|load| load.loading);
        if was_loading != event.loading {
            registry.mark_load(&event.tab_id, event.loading);
        }
        if event.url.starts_with("data:")
            && let Some(real) = registry.current_url(&event.tab_id)
        {
            event.url = real;
        }
        self.env.emitter.emit_to(
            "main",
            "browser:page-event",
            serde_json::to_value(&event).unwrap_or_default(),
        );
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

/// The only caller of `ChildHost::create`: opening a tab and recreating a dormant one
/// both end here, so eviction, supersession and the latest desired state behave the same.
pub fn create_child(env: &BrowserEnv, spec: CreateSpec, epoch: u64) -> Result<CreateOutcome> {
    if let Some(victim) = env.registry.evict_candidate()
        && let Some(label) = env.registry.label_of(&victim)
    {
        env.registry.mark_dormant(&victim);
        env.host.close(&label)?;
    }
    let events: Arc<dyn ChildEvents> = Arc::new(ChildEventSink::new(env.clone()));
    if let Err(err) = env.host.create(&spec, events) {
        env.registry.remove(&spec.tab_id);
        return Err(err);
    }
    match env.registry.finish_creation(&spec.tab_id, epoch) {
        CreationVerdict::Closing => {
            env.host.close(&spec.label)?;
            Ok(CreateOutcome::Closing)
        }
        CreationVerdict::Superseded => {
            env.host.close(&spec.label)?;
            Ok(CreateOutcome::Superseded)
        }
        CreationVerdict::Proceed => {
            if let Some(url) = env.registry.url(&spec.tab_id)
                && url != spec.url
            {
                env.host.navigate(&spec.label, &url)?;
            }
            apply_current(env, &spec.tab_id)?;
            Ok(CreateOutcome::Created)
        }
    }
}

/// Applies the registry's latest desired state, never the arguments of the call that
/// triggered it, so a hide or navigation that raced a creation is not lost.
pub fn apply_current(env: &BrowserEnv, tab_id: &str) -> Result<()> {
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

fn run_focus(env: &BrowserEnv, tab_id: &str, label: &str, event: FocusEvent) -> Result<()> {
    match env.registry.apply_focus(tab_id, event) {
        FocusEffect::None => Ok(()),
        FocusEffect::MoveToHost => env.host.focus_host(),
        FocusEffect::RestoreFocus if env.window_active() => env.host.focus(label),
        FocusEffect::RestoreFocus => Ok(()),
    }
}
