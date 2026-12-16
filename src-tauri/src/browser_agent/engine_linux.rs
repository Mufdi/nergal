use javascriptcore::ValueExt;
use tauri::AppHandle;
use tokio::sync::oneshot;
use webkit2gtk::{WebViewExt, gio, gio::prelude::CancellableExt, glib};

use super::calls::returns_json_text;
use super::engine_args::prepare;
use super::host::{EngineCall, EngineValue, HostError};
use crate::browser_webview::layout_linux::with_view;

/// What the engine reports to a call whose document was replaced while the call was pending.
const DOCUMENT_GONE: &str = "no longer reachable";

/// Fires the engine's cancellable when the tool future is dropped, whether the runner timed out,
/// the user pressed Stop or the client aborted the call.
struct CancelOnDrop(gio::Cancellable);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub async fn call(
    app: &AppHandle,
    label: &str,
    call: EngineCall,
) -> Result<EngineValue, HostError> {
    let (tx, rx) = oneshot::channel();
    let cancellable = gio::Cancellable::new();
    let _cancel = CancelOnDrop(cancellable.clone());
    let as_text = returns_json_text(&call);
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
                    let _ = tx.send(convert(result, as_text));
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

fn convert(
    result: Result<javascriptcore::Value, glib::Error>,
    as_text: bool,
) -> Result<EngineValue, HostError> {
    let value = result.map_err(|err| {
        let message = err.message();
        if message.contains(DOCUMENT_GONE) {
            HostError::DocumentGone
        } else {
            HostError::Engine(message.to_string())
        }
    })?;
    if value.is_undefined() {
        return Ok(EngineValue::Undefined);
    }
    if as_text && value.is_string() {
        return Ok(EngineValue::Json(value.to_str().to_string()));
    }
    value
        .to_json(0)
        .map(|json| EngineValue::Json(json.to_string()))
        .ok_or_else(|| {
            HostError::Engine("the returned value cannot be serialized to JSON".to_string())
        })
}
