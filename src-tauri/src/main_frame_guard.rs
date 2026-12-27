//! Keeps the app window on the app. The browser pages are separate raw WebKit views with a policy
//! of their own.

use tauri::Runtime;
use tauri::plugin::TauriPlugin;

/// Only the main frame is restricted: the app embeds live previews of any address in iframes.
#[cfg(any(target_os = "linux", test))]
fn frame_load_allowed(
    url: &url::Url,
    is_main_frame: bool,
    dev_url: Option<&url::Url>,
    is_dev: bool,
) -> bool {
    if !is_main_frame {
        return true;
    }
    let app_origin = match url.scheme() {
        "about" => return matches!(url.path(), "blank" | "srcdoc"),
        "blob" => return true,
        "tauri" => url.host_str() == Some("localhost"),
        "http" | "https" if cfg!(windows) && url.host_str() == Some("tauri.localhost") => true,
        _ => is_dev && dev_url.is_some_and(|dev| dev.origin() == url.origin()),
    };
    // The asset resolver answers any unknown path with the app page, which would restart the app.
    app_origin && matches!(url.path(), "" | "/" | "/index.html")
}

/// A main-frame load that fails before any response never reaches the policy check. The app page's
/// own failure still shows, or a dead dev server would leave a blank window.
#[cfg(any(target_os = "linux", test))]
fn failed_load_keeps_page(uri: &str, dev_url: Option<&url::Url>, is_dev: bool) -> bool {
    !url::Url::parse(uri).is_ok_and(|url| frame_load_allowed(&url, true, dev_url, is_dev))
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("main-frame-guard")
        .on_webview_ready(|webview| {
            if webview.label() == "main" {
                guard(&webview);
            }
        })
        .build()
}

// The response decision, not `on_navigation`: a navigation action does not say which frame it
// is for, and only the response knows whether it replaces the page.
#[cfg(target_os = "linux")]
fn guard<R: Runtime>(webview: &tauri::Webview<R>) {
    use tauri::Manager;
    use webkit2gtk::glib::prelude::Cast;
    use webkit2gtk::{
        PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt,
        URIRequestExt, WebViewExt,
    };

    let dev_url = webview.config().build.dev_url.clone();
    let is_dev = tauri::is_dev();
    let connected = webview.with_webview(move |platform| {
        let view = platform.inner();
        let failed_dev_url = dev_url.clone();
        // Unhandled, WebKit replaces the page with its own error page.
        view.connect_load_failed(move |_, _, uri, _| {
            failed_load_keeps_page(uri, failed_dev_url.as_ref(), is_dev)
        });
        view.connect_decide_policy(move |_, decision, kind| {
            if kind != PolicyDecisionType::Response {
                return false;
            }
            let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() else {
                return false;
            };
            let allowed = response
                .request()
                .and_then(|request| request.uri())
                .and_then(|uri| url::Url::parse(&uri).ok())
                .is_some_and(|url| {
                    frame_load_allowed(
                        &url,
                        response.is_main_frame_main_resource(),
                        dev_url.as_ref(),
                        is_dev,
                    )
                });
            if allowed {
                return false;
            }
            decision.ignore();
            true
        });
    });
    if let Err(err) = connected {
        tracing::error!("main frame guard: not installed: {err}");
    }
}

#[cfg(not(target_os = "linux"))]
fn guard<R: Runtime>(_webview: &tauri::Webview<R>) {}

#[cfg(test)]
#[path = "main_frame_guard_tests.rs"]
mod tests;
