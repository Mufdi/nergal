use javascriptcore::ValueExt;
use tauri::AppHandle;
use tokio::sync::oneshot;
use webkit2gtk::{WebViewExt, gio, gio::prelude::CancellableExt, glib};

use super::calls::evaluate_script;
use super::engine_args::prepare;
use super::engine_error::classify_failure;
use super::host::{EngineCall, EngineValue, HostError};
use crate::browser_webview::layout_linux::with_view;

/// Fires the engine's cancellable when the tool future is dropped, whether the runner timed out,
/// the user pressed Stop or the client aborted the call.
struct CancelOnDrop(gio::Cancellable);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub async fn evaluate(app: &AppHandle, label: &str, code: &str) -> Result<EngineValue, HostError> {
    call(
        app,
        label,
        EngineCall {
            body: evaluate_script(code),
            args: serde_json::json!({}),
            world: None,
        },
    )
    .await
}

pub async fn call(
    app: &AppHandle,
    label: &str,
    call: EngineCall,
) -> Result<EngineValue, HostError> {
    let (tx, rx) = oneshot::channel();
    let cancellable = gio::Cancellable::new();
    let _cancel = CancelOnDrop(cancellable.clone());
    let EngineCall { body, args, world } = call;
    let (body, variant) = prepare(&body, &args)?;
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
                    let _ = tx.send(convert(result));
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

/// Every call hands back one string (the runtime and recorder entries return their JSON text,
/// the evaluate script returns the recorder's capped serialization), taken as the text itself.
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
