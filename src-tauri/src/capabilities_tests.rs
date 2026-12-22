use std::path::PathBuf;

use serde_json::Value;

const PERMISSIONS: [&str; 33] = [
    "core:default",
    "shell:allow-open",
    "core:event:default",
    "core:event:allow-emit",
    "core:event:allow-listen",
    "core:app:default",
    "core:window:default",
    "core:window:allow-set-title",
    "core:window:allow-show",
    "core:window:allow-hide",
    "dialog:default",
    "notification:default",
    "opener:default",
    "opener:allow-open-url",
    "opener:allow-reveal-item-in-dir",
    "clipboard-manager:allow-write-text",
    "clipboard-manager:allow-read-text",
    "core:window:allow-is-focused",
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-close",
    "core:window:allow-destroy",
    "core:window:allow-start-dragging",
    "core:window:allow-is-maximized",
    "global-shortcut:default",
    "global-shortcut:allow-register",
    "global-shortcut:allow-unregister",
    "global-shortcut:allow-unregister-all",
    "global-shortcut:allow-is-registered",
    "updater:default",
    "process:default",
    "process:allow-restart",
    "deep-link:default",
];

fn capability_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    files
}

#[test]
fn capabilities_grant_nothing_to_browser_labels() {
    let files = capability_files();
    assert!(!files.is_empty(), "no capability file was found");

    for file in files {
        let capability: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap())
            .expect("a capability file is valid JSON");
        let name = file.file_name().unwrap().to_string_lossy().into_owned();

        assert!(
            capability.get("remote").is_none(),
            "{name} has a remote scope"
        );
        assert!(
            capability.get("windows").is_none(),
            "{name} scopes by window, so every webview in the window inherits it. Fix: scope by `webviews: [\"main\"]`."
        );
        assert_eq!(
            capability["webviews"],
            serde_json::json!(["main"]),
            "{name}"
        );
        let permissions: Vec<&str> = capability["permissions"]
            .as_array()
            .expect("permissions is an array")
            .iter()
            .map(|p| p.as_str().expect("a plain permission string"))
            .collect();
        assert_eq!(
            permissions, PERMISSIONS,
            "{name} changed its permission set"
        );
    }
}

#[test]
fn capabilities_file_unchanged() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("capabilities/default.json");
    let capability: Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).expect("valid JSON");

    let permissions: Vec<&str> = capability["permissions"]
        .as_array()
        .expect("permissions is an array")
        .iter()
        .map(|p| p.as_str().expect("a plain permission string"))
        .collect();
    assert_eq!(permissions, PERMISSIONS);
    assert_eq!(capability["webviews"], serde_json::json!(["main"]));
    assert!(capability.get("windows").is_none());
}

mod runtime {
    use serde_json::json;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
    use tauri::webview::{InvokeRequest, Webview, WebviewBuilder};
    use tauri::window::WindowBuilder;
    use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl};

    const APP_ORIGIN: &str = "tauri://localhost/";

    struct Handle(Webview<MockRuntime>);

    impl AsRef<Webview<MockRuntime>> for Handle {
        fn as_ref(&self) -> &Webview<MockRuntime> {
            &self.0
        }
    }

    struct Harness {
        _app: tauri::App<MockRuntime>,
        main: Handle,
        child: Handle,
    }

    fn harness() -> Harness {
        let app = mock_builder()
            .invoke_handler(tauri::generate_handler![
                crate::browser::browser_validate_url
            ])
            .build(tauri::generate_context!())
            .unwrap();
        let window = match app.get_window("main") {
            Some(window) => window,
            None => WindowBuilder::new(&app, "main").build().unwrap(),
        };
        let add = |label: &str| {
            window
                .add_child(
                    WebviewBuilder::new(label, WebviewUrl::App("index.html".into())),
                    LogicalPosition::new(0.0, 0.0),
                    LogicalSize::new(100.0, 100.0),
                )
                .unwrap()
        };
        let main = Handle(add("main"));
        let child = Handle(add("browser-bt-1"));
        Harness {
            _app: app,
            main,
            child,
        }
    }

    fn request(cmd: &str, body: serde_json::Value) -> InvokeRequest {
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: APP_ORIGIN.parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        }
    }

    #[test]
    fn plugin_command_from_a_browser_label_is_denied_even_with_a_local_origin() {
        let h = harness();

        let from_main = get_ipc_response(&h.main, request("plugin:app|version", json!({})));
        let from_child = get_ipc_response(&h.child, request("plugin:app|version", json!({})));

        assert!(
            from_main.is_ok(),
            "main must keep its commands: {from_main:?}"
        );
        assert!(
            from_child.is_err(),
            "a child inside `main` inherits the window-scoped capability. Fix: scope the capability by `webviews: [\"main\"]`."
        );
    }

    #[test]
    fn app_command_from_a_local_origin_shows_the_hole_the_navigation_filter_closes() {
        let h = harness();

        let from_child = get_ipc_response(
            &h.child,
            request(
                "browser_validate_url",
                json!({"url": "https://example.com/"}),
            ),
        );

        assert!(
            from_child.is_ok(),
            "an app command from a local origin skips the ACL while the app has no manifest: {from_child:?}"
        );
    }
}
