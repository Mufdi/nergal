use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use javascriptcore::ValueExt;
use tauri::AppHandle;
use tokio::sync::oneshot;
use webkit2gtk::{
    FileChooserRequestExt, ScriptDialog, ScriptDialogType, SnapshotOptions,
    SnapshotRegion as Region, WebViewExt, gio, gio::prelude::CancellableExt, glib,
};

use super::calls::{
    CallState, EVALUATION_ID, EvalStep, bound_reply, evaluate_script, evaluation_step,
    main_world_script, take_script,
};
use super::dialogs::{DialogAnswer, DialogKind};
use super::engine_args::{prepare, prepare_main_world};
use super::engine_error::classify_failure;
use super::host::{EngineCall, EngineValue, HostError, RawSnapshot, SnapshotRegion};
use super::screenshot::check_surface_area;
use super::shared::{BrowserAgentShared, state_payload};
use crate::browser_webview::host::EventEmitter;
use crate::browser_webview::layout_linux::{on_main_thread, with_view};

thread_local! {
    /// A `ScriptDialog` and the view are `!Send`, so the dialogs the page waits on stay on the
    /// main thread and the rest of the app refers to them by id.
    static HELD: RefCell<HashMap<u64, ScriptDialog>> = RefCell::new(HashMap::new());
}

/// Fires the engine's cancellable when the tool future is dropped, whether the runner timed out,
/// the user pressed Stop or the client aborted the call.
struct CancelOnDrop(gio::Cancellable);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

static EVALUATIONS: AtomicU64 = AtomicU64::new(1);

const TAKE_EVERY: Duration = Duration::from_millis(100);

/// The agent's code runs through the async call, whose completion value the page can replace
/// through its own `Promise.prototype.then` (measured on 2.50.4), so that value is dropped
/// unread. The outcome travels through the recorder and comes back from a synchronous call, whose
/// primitive string the page cannot touch. That async call may never complete when the page
/// breaks `Promise`, so the recorder is also read while the call is still pending; `take`
/// consumes the outcome, so nothing reads it again once a step settles.
pub async fn evaluate(app: &AppHandle, label: &str, code: &str) -> Result<EngineValue, HostError> {
    let id = EVALUATIONS.fetch_add(1, Ordering::Relaxed);
    let (body, variant) = prepare_main_world(
        &evaluate_script(code),
        &serde_json::json!({ (EVALUATION_ID): id }),
    )?;
    let launched = launch(app, label, body, variant, None, ignore_value);
    tokio::pin!(launched);
    let mut tick = tokio::time::interval_at(tokio::time::Instant::now() + TAKE_EVERY, TAKE_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut state = CallState::Pending;
    loop {
        tokio::select! {
            outcome = &mut launched => {
                state = match outcome {
                    Ok(_) => CallState::Done,
                    Err(HostError::DocumentGone) => CallState::Gone,
                    Err(err) => CallState::Failed(err),
                };
            }
            _ = tick.tick() => {}
        }
        let reply = run_script(app, label, take_script(id)).await?;
        if let EvalStep::Settled(result) = evaluation_step(state.clone(), &reply) {
            return result;
        }
    }
}

pub async fn call(
    app: &AppHandle,
    label: &str,
    call: EngineCall,
) -> Result<EngineValue, HostError> {
    let EngineCall { body, args, world } = call;
    if world.is_none() {
        let script = main_world_script(&EngineCall {
            body,
            args,
            world: None,
        })?;
        return run_script(app, label, script).await.map(EngineValue::Json);
    }
    let (body, variant) = prepare(&body, &args)?;
    launch(app, label, body, variant, world, convert).await
}

async fn launch(
    app: &AppHandle,
    label: &str,
    body: String,
    variant: Option<glib::Variant>,
    world: Option<String>,
    settle: fn(Result<javascriptcore::Value, glib::Error>) -> Result<EngineValue, HostError>,
) -> Result<EngineValue, HostError> {
    let (tx, rx) = oneshot::channel();
    let cancellable = gio::Cancellable::new();
    let _cancel = CancelOnDrop(cancellable.clone());
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        with_view(&app, &label, move |view| {
            view.call_async_javascript_function(
                &body,
                variant.as_ref(),
                world.as_deref(),
                None,
                Some(&cancellable),
                move |result| {
                    let _ = tx.send(settle(result));
                },
            );
        })
    })
    .await
    .map_err(|err| HostError::Engine(err.to_string()))?
    .map_err(|err| HostError::Unavailable(err.to_string()))?;
    rx.await
        .map_err(|_| HostError::Engine("the page went away before the call finished".into()))?
}

async fn run_script(app: &AppHandle, label: &str, script: String) -> Result<String, HostError> {
    let (tx, rx) = oneshot::channel();
    let cancellable = gio::Cancellable::new();
    let _cancel = CancelOnDrop(cancellable.clone());
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        with_view(&app, &label, move |view| {
            view.evaluate_javascript(&script, None, None, Some(&cancellable), move |result| {
                let _ = tx.send(primitive_reply(result));
            });
        })
    })
    .await
    .map_err(|err| HostError::Engine(err.to_string()))?
    .map_err(|err| HostError::Unavailable(err.to_string()))?;
    rx.await
        .map_err(|_| HostError::Engine("the page went away before the call finished".into()))?
}

fn ignore_value(
    result: Result<javascriptcore::Value, glib::Error>,
) -> Result<EngineValue, HostError> {
    result
        .map(|_| EngineValue::Undefined)
        .map_err(|err| classify_failure(err.message()))
}

fn primitive_reply(
    result: Result<javascriptcore::Value, glib::Error>,
) -> Result<String, HostError> {
    let value = result.map_err(|err| classify_failure(err.message()))?;
    if !value.is_string() {
        return Err(HostError::Engine(
            "the recorder did not answer with text".to_string(),
        ));
    }
    bound_reply(value.to_str().to_string())
}

/// The runtime entries return their JSON text, taken as the text itself.
fn convert(result: Result<javascriptcore::Value, glib::Error>) -> Result<EngineValue, HostError> {
    let value = result.map_err(|err| classify_failure(err.message()))?;
    if value.is_undefined() {
        return Ok(EngineValue::Undefined);
    }
    if value.is_string() {
        return Ok(EngineValue::Json(value.to_str().to_string()));
    }
    value
        .to_json(0)
        .map(|json| EngineValue::Json(json.to_string()))
        .ok_or_else(|| {
            HostError::Engine("the returned value cannot be serialized to JSON".to_string())
        })
}

fn kind_of(kind: ScriptDialogType) -> Option<DialogKind> {
    match kind {
        ScriptDialogType::Alert => Some(DialogKind::Alert),
        ScriptDialogType::Confirm => Some(DialogKind::Confirm),
        ScriptDialogType::Prompt => Some(DialogKind::Prompt),
        ScriptDialogType::BeforeUnloadConfirm => Some(DialogKind::BeforeUnload),
        _ => None,
    }
}

/// Connects the two signals through which a page reaches the user. Both decide with the same pure
/// functions the tests drive, and answer "not handled" for everything that is not the agent's, so
/// the native dialog and chooser show exactly as before.
pub fn attach(
    view: &webkit2gtk::WebView,
    tab: &str,
    session: &str,
    shared: Arc<BrowserAgentShared>,
    emitter: Arc<dyn EventEmitter>,
) {
    let (dialog_tab, dialog_session, dialog_shared) =
        (tab.to_string(), session.to_string(), shared.clone());
    view.connect_script_dialog(move |_, dialog| {
        let Some(kind) = kind_of(dialog.dialog_type()) else {
            return false;
        };
        let message = dialog
            .message()
            .map(|text| text.to_string())
            .unwrap_or_default();
        let default_text = (kind == DialogKind::Prompt)
            .then(|| {
                dialog
                    .prompt_get_default_text()
                    .map(|text| text.to_string())
            })
            .flatten();
        let now = dialog_shared.access.now();
        let Some(id) = dialog_shared.hold_script_dialog(
            &dialog_tab,
            kind,
            &message,
            default_text.as_deref(),
            now,
        ) else {
            return false;
        };
        HELD.with(|held| held.borrow_mut().insert(id, dialog.clone()));
        emitter.emit_to(
            "main",
            "browser:agent-state",
            state_payload(&dialog_shared, &dialog_session, now),
        );
        true
    });

    let chooser_tab = tab.to_string();
    view.connect_run_file_chooser(move |_, request| {
        let Some(paths) = shared.on_file_chooser_selecting(
            &chooser_tab,
            shared.access.now(),
            request.selects_multiple(),
        ) else {
            return false;
        };
        let names: Vec<String> = paths
            .iter()
            .filter_map(|path| path.to_str().map(str::to_string))
            .collect();
        if names.len() != paths.len() {
            request.cancel();
            return true;
        }
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        request.select_files(&refs);
        true
    });
}

/// Answers the dialog `id` the page is waiting on. It must run where the `ScriptDialog` lives, so
/// it hops to the main thread, and it closes the dialog whatever the answer, because an unclosed
/// dialog leaves the page's script thread blocked. WebKit accepts `confirm_set_confirmed` only on
/// a confirm and a beforeunload dialog, and `prompt_set_text` only on a prompt.
pub fn dialog_answer(app: &AppHandle, id: u64, answer: DialogAnswer) -> Result<(), HostError> {
    on_main_thread(app, move || {
        let Some(dialog) = HELD.with(|held| held.borrow_mut().remove(&id)) else {
            return Err(HostError::Engine(
                "the dialog is not held by this window any more".into(),
            ));
        };
        match (answer, dialog.dialog_type()) {
            (DialogAnswer::Accept { text }, ScriptDialogType::Prompt) => {
                dialog.prompt_set_text(text.as_deref().unwrap_or_default());
            }
            (
                DialogAnswer::Accept { .. },
                ScriptDialogType::Confirm | ScriptDialogType::BeforeUnloadConfirm,
            ) => dialog.confirm_set_confirmed(true),
            (
                DialogAnswer::Dismiss,
                ScriptDialogType::Confirm | ScriptDialogType::BeforeUnloadConfirm,
            ) => dialog.confirm_set_confirmed(false),
            _ => {}
        }
        dialog.close();
        Ok(())
    })
    .map_err(|err| HostError::Engine(err.to_string()))?
}

/// Drops a dialog whose page is gone (a crash, a closed tab): there is nobody left to answer.
pub fn forget_dialog(app: &AppHandle, id: u64) {
    let forgotten = on_main_thread(app, move || {
        HELD.with(|held| held.borrow_mut().remove(&id));
    });
    if let Err(error) = forgotten {
        tracing::warn!("forgetting the held dialog {id} failed: {error}");
    }
}

fn region_of(region: SnapshotRegion) -> Region {
    match region {
        SnapshotRegion::Visible => Region::Visible,
        SnapshotRegion::FullDocument => Region::FullDocument,
    }
}

/// The surface comes back on the main thread. It is copied there into plain bytes, row padding
/// removed, so the encoding can run on a blocking thread.
pub async fn snapshot(
    app: &AppHandle,
    label: &str,
    region: SnapshotRegion,
) -> Result<RawSnapshot, HostError> {
    let (tx, rx) = oneshot::channel();
    let cancellable = gio::Cancellable::new();
    let _cancel = CancelOnDrop(cancellable.clone());
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        with_view(&app, &label, move |view| {
            view.snapshot(
                region_of(region),
                SnapshotOptions::NONE,
                Some(&cancellable),
                move |result| {
                    let _ = tx.send(copy_surface(result));
                },
            );
        })
    })
    .await
    .map_err(|err| HostError::Engine(err.to_string()))?
    .map_err(|err| HostError::Unavailable(err.to_string()))?;
    rx.await
        .map_err(|_| HostError::Engine("the page went away before the snapshot finished".into()))?
}

fn copy_surface(result: Result<cairo::Surface, glib::Error>) -> Result<RawSnapshot, HostError> {
    let surface = result.map_err(|err| HostError::Engine(err.message().to_string()))?;
    let mut image = cairo::ImageSurface::try_from(surface).map_err(|_| {
        HostError::Engine("the engine returned a surface that is not an image".into())
    })?;
    if image.format() != cairo::Format::ARgb32 {
        return Err(HostError::Engine(
            "the engine returned an image in an unexpected pixel format".into(),
        ));
    }
    let (width, height) = (
        image.width().max(0) as usize,
        image.height().max(0) as usize,
    );
    check_surface_area(width as u64, height as u64).map_err(HostError::Engine)?;
    let stride = image.stride() as usize;
    let data = image
        .data()
        .map_err(|err| HostError::Engine(format!("reading the snapshot failed: {err}")))?;
    let mut argb32 = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let start = row * stride;
        argb32.extend_from_slice(&data[start..start + width * 4]);
    }
    Ok(RawSnapshot {
        width: width as u32,
        height: height as u32,
        argb32,
    })
}
