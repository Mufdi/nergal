use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Once;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use serde_json::json;
use tauri::{AppHandle, Manager};
use webkit2gtk::{
    CookieManagerExt, CookiePersistentStorage, DownloadExt, LoadEvent, NavigationPolicyDecision,
    NavigationPolicyDecisionExt, PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision,
    ResponsePolicyDecisionExt, SettingsExt, URIRequestExt, UserContentInjectedFrames,
    UserContentManager, UserContentManagerExt, UserScript, UserScriptInjectionTime, WebContext,
    WebContextExt, WebViewExt, WebsiteDataManager, WebsiteDataManagerExt,
};

use super::bounds::{self, Bounds, Rect};
use super::commands::{env_from, handle_crash};
use super::context_cache::ProfileCache;
use super::delivery::{Delivery, finish};
use super::edge_resize::{Edge, cursor_change, edge_at};
use super::focus::{FocusEffect, FocusEvent};
use super::hardening::{PAGE_FOCUS_EVENT, SandboxPlan, page_focus_payload, sandbox_plan};
use super::host::{
    ChildEvents, ChildHost, CreateSpec, EventEmitter, HistoryAction, HistoryState, PageScript,
    page_event_for_title_change, page_event_for_uri_change,
};
use super::key_filter::{Chord, Decision, code_from_evdev};
use super::policy::{FrameKind, NavPolicy};
use super::registry::BrowserWebviewRegistry;
use super::visibility::Visibility;

const MAIN_THREAD_TIMEOUT: Duration = Duration::from_secs(10);
const PARKED_ORIGIN: (i32, i32) = (0, -10_000);

#[derive(Clone)]
struct ChildView {
    tab_id: String,
    fixed: gtk::Fixed,
    slot: Rc<Cell<Rect>>,
    widget: webkit2gtk::WebView,
    events: Arc<dyn ChildEvents>,
}

#[derive(Clone)]
struct HostParts {
    overlay: gtk::Overlay,
    widget: gtk::Widget,
}

thread_local! {
    static HOST: RefCell<Option<HostParts>> = const { RefCell::new(None) };
    static VIEWS: RefCell<HashMap<String, ChildView>> = RefCell::new(HashMap::new());
    static CONTEXTS: RefCell<ProfileCache<WebContext>> = RefCell::new(ProfileCache::new());
}

fn host_parts() -> Option<HostParts> {
    HOST.with(|host| host.borrow().clone())
}

fn view_of(label: &str) -> Option<ChildView> {
    VIEWS.with(|views| views.borrow().get(label).cloned())
}

/// Runs `task` on the GTK main thread and returns its result. A caller that already is the main
/// thread (a synchronous Tauri command) runs it in place, because waiting for itself would stall
/// until the timeout.
pub(crate) fn on_main_thread<T, F>(app: &AppHandle, task: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    if gtk::is_initialized_main_thread() {
        return Ok(task());
    }
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(task());
    })
    .map_err(|err| anyhow!("dispatching to the main thread failed: {err}"))?;
    rx.recv_timeout(MAIN_THREAD_TIMEOUT)
        .map_err(|err| anyhow!("the main thread did not answer: {err}"))
}

/// Runs `task` on the GTK main thread with the view of `label`. The closure must only start work
/// (an engine call whose result a callback sends elsewhere) and return, so the main thread is never
/// held for the length of a page script.
pub(crate) fn with_view<T, F>(app: &AppHandle, label: &str, task: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&webkit2gtk::WebView) -> T + Send + 'static,
{
    let target = label.to_string();
    on_main_thread(app, move || {
        view_of(&target)
            .map(|view| task(&view.widget))
            .ok_or_else(|| anyhow!("unknown browser webview: {target}"))
    })?
}

fn user_script_of(script: &PageScript) -> UserScript {
    match &script.world {
        Some(world) => UserScript::for_world(
            &script.source,
            UserContentInjectedFrames::AllFrames,
            UserScriptInjectionTime::Start,
            world,
            &[],
            &[],
        ),
        None => UserScript::new(
            &script.source,
            UserContentInjectedFrames::AllFrames,
            UserScriptInjectionTime::Start,
            &[],
            &[],
        ),
    }
}

fn tab_ids() -> Vec<String> {
    VIEWS.with(|views| views.borrow().values().map(|v| v.tab_id.clone()).collect())
}

pub fn supported() -> bool {
    true
}

/// Must run in `setup` before any child exists: the overlay is what lets a child sit
/// over the host, and reparenting the host later would flicker and resize the terminal.
pub fn wrap_host_once(app: &AppHandle) {
    let Some(host) = app.get_webview_window("main") else {
        tracing::error!("browser layout: main webview not found at setup");
        return;
    };
    let handle = app.clone();
    let scheduled = host.with_webview(move |platform| {
        if let Err(err) = wrap_host(&handle, platform.inner().upcast()) {
            tracing::error!("browser layout: wrapping the host webview failed: {err:#}");
        }
    });
    if let Err(err) = scheduled {
        tracing::error!("browser layout: reaching the host webview failed: {err}");
    }
}

fn wrap_host(app: &AppHandle, widget: gtk::Widget) -> Result<()> {
    if host_parts().is_some() {
        return Ok(());
    }
    let vbox = widget
        .parent()
        .and_then(|parent| parent.downcast::<gtk::Box>().ok())
        .ok_or_else(|| anyhow!("the host webview parent is not a gtk::Box"))?;
    vbox.remove(&widget);
    let overlay = gtk::Overlay::new();
    overlay.add(&widget);
    vbox.pack_start(&overlay, true, true, 0);
    overlay.show_all();
    overlay.connect_get_child_position(child_allocation);
    attach_host_click(app, &widget);
    attach_edge_resize(&widget);
    HOST.with(|host| *host.borrow_mut() = Some(HostParts { overlay, widget }));
    Ok(())
}

fn attach_host_click(app: &AppHandle, widget: &gtk::Widget) {
    let Some(registry) = app
        .try_state::<Arc<BrowserWebviewRegistry>>()
        .map(|state| state.inner().clone())
    else {
        tracing::warn!("browser layout: no registry, host clicks will not clear page focus");
        return;
    };
    widget.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
    widget.connect_button_press_event(move |_, _| {
        for tab in tab_ids() {
            registry.apply_focus(&tab, FocusEvent::HostClick);
        }
        glib::Propagation::Proceed
    });
}

fn gdk_edge(edge: Edge) -> gdk::WindowEdge {
    match edge {
        Edge::North => gdk::WindowEdge::North,
        Edge::South => gdk::WindowEdge::South,
        Edge::East => gdk::WindowEdge::East,
        Edge::West => gdk::WindowEdge::West,
        Edge::NorthEast => gdk::WindowEdge::NorthEast,
        Edge::NorthWest => gdk::WindowEdge::NorthWest,
        Edge::SouthEast => gdk::WindowEdge::SouthEast,
        Edge::SouthWest => gdk::WindowEdge::SouthWest,
    }
}

fn cursor_name(edge: Edge) -> &'static str {
    match edge {
        Edge::North => "n-resize",
        Edge::South => "s-resize",
        Edge::East => "e-resize",
        Edge::West => "w-resize",
        Edge::NorthEast => "ne-resize",
        Edge::NorthWest => "nw-resize",
        Edge::SouthEast => "se-resize",
        Edge::SouthWest => "sw-resize",
    }
}

/// Tauri's own handler for this does `parent().parent()` and unwraps a `gtk::Window`
/// downcast, which panics once the host sits inside the overlay, so the window edges
/// resize here instead. Returns the toplevel only when a resize is allowed.
fn resizable_toplevel(widget: &gtk::Widget) -> Option<gtk::Window> {
    let window = widget.toplevel()?.downcast::<gtk::Window>().ok()?;
    let fullscreen = window
        .window()
        .is_some_and(|gdk| gdk.state().contains(gdk::WindowState::FULLSCREEN));
    (!window.is_decorated() && window.is_resizable() && !window.is_maximized() && !fullscreen)
        .then_some(window)
}

fn edge_under(widget: &gtk::Widget, x: f64, y: f64) -> Option<Edge> {
    resizable_toplevel(widget)?;
    edge_at(widget.allocated_width(), widget.allocated_height(), x, y)
}

fn apply_edge_cursor(widget: &gtk::Widget, shown: &Cell<Option<Edge>>, now: Option<Edge>) {
    let Some(change) = cursor_change(shown.get(), now) else {
        return;
    };
    shown.set(now);
    let cursor =
        change.and_then(|edge| gdk::Cursor::from_name(&widget.display(), cursor_name(edge)));
    if let Some(window) = widget.window() {
        window.set_cursor(cursor.as_ref());
    }
}

fn begin_edge_drag(widget: &gtk::Widget, edge: Edge, event: &gdk::EventButton) {
    let Some(window) = resizable_toplevel(widget) else {
        return;
    };
    let (root_x, root_y) = event.root();
    window.begin_resize_drag(
        gdk_edge(edge),
        1,
        root_x as i32,
        root_y as i32,
        event.time(),
    );
}

fn attach_edge_resize(widget: &gtk::Widget) {
    widget.add_events(gdk::EventMask::BUTTON_PRESS_MASK | gdk::EventMask::POINTER_MOTION_MASK);
    let shown = Rc::new(Cell::new(None));
    widget.connect_motion_notify_event(move |widget, event| {
        let (x, y) = event.position();
        apply_edge_cursor(widget, &shown, edge_under(widget, x, y));
        glib::Propagation::Proceed
    });
    widget.connect_button_press_event(|widget, event| {
        if event.button() != 1 {
            return glib::Propagation::Proceed;
        }
        let (x, y) = event.position();
        let Some(edge) = edge_under(widget, x, y) else {
            return glib::Propagation::Proceed;
        };
        begin_edge_drag(widget, edge, event);
        glib::Propagation::Stop
    });
}

/// The page sits above the host, so the host's window-edge band is covered wherever the
/// dock touches the window edge; the same hit test runs in the host's coordinates here.
fn host_edge_under_child(child: &gtk::Widget, x: f64, y: f64) -> Option<Edge> {
    let host = host_parts()?.widget;
    let (host_x, host_y) = child.translate_coordinates(&host, x as i32, y as i32)?;
    edge_under(&host, f64::from(host_x), f64::from(host_y))
}

fn attach_child_edge_resize(child: &gtk::Widget) {
    child.add_events(gdk::EventMask::BUTTON_PRESS_MASK | gdk::EventMask::POINTER_MOTION_MASK);
    let shown = Rc::new(Cell::new(None));
    child.connect_motion_notify_event(move |widget, event| {
        let (x, y) = event.position();
        apply_edge_cursor(widget, &shown, host_edge_under_child(widget, x, y));
        glib::Propagation::Proceed
    });
    child.connect_button_press_event(|widget, event| {
        if event.button() != 1 {
            return glib::Propagation::Proceed;
        }
        let (x, y) = event.position();
        let Some(edge) = host_edge_under_child(widget, x, y) else {
            return glib::Propagation::Proceed;
        };
        begin_edge_drag(widget, edge, event);
        glib::Propagation::Stop
    });
}

#[derive(Clone)]
pub struct GtkHost {
    app: AppHandle,
    registry: Arc<BrowserWebviewRegistry>,
    emitter: Arc<dyn EventEmitter>,
}

impl GtkHost {
    pub fn new(
        app: AppHandle,
        registry: Arc<BrowserWebviewRegistry>,
        emitter: Arc<dyn EventEmitter>,
    ) -> Self {
        Self {
            app,
            registry,
            emitter,
        }
    }

    fn on_main<T, F>(&self, task: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&GtkHost) -> Result<T> + Send + 'static,
    {
        self.dispatch(false, task, |_, _| {})
    }

    /// A request that times out may still be queued; `skip_when_abandoned` keeps it from
    /// running at all and `undo` reverses one that finished after the caller gave up.
    fn dispatch<T, F, U>(&self, skip_when_abandoned: bool, task: F, undo: U) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&GtkHost) -> Result<T> + Send + 'static,
        U: FnOnce(&GtkHost, T) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let delivery = Arc::new(Delivery::new());
        let host = self.clone();
        let worker_delivery = delivery.clone();
        self.app
            .run_on_main_thread(move || {
                debug_assert!(gtk::is_initialized_main_thread());
                if skip_when_abandoned && worker_delivery.is_abandoned() {
                    return;
                }
                let result = task(&host);
                finish(&worker_delivery, &tx, result, |value| undo(&host, value));
            })
            .map_err(|err| anyhow!("dispatching to the main thread failed: {err}"))?;
        match rx.recv_timeout(MAIN_THREAD_TIMEOUT) {
            Ok(result) => result,
            Err(err) if delivery.abandon() => Err(anyhow!("the main thread did not answer: {err}")),
            Err(_) => rx
                .try_recv()
                .map_err(|err| anyhow!("the main thread did not answer: {err}"))?,
        }
    }

    fn create_on_main(&self, spec: CreateSpec, events: Arc<dyn ChildEvents>) -> Result<()> {
        let parts = host_parts().ok_or_else(|| anyhow!("the host webview is not wrapped"))?;
        if view_of(&spec.label).is_some() {
            anyhow::bail!("browser webview {} already exists", spec.label);
        }

        let (width, height) = (
            parts.overlay.allocated_width(),
            parts.overlay.allocated_height(),
        );
        let (rect, show) = match (spec.visible, bounds::normalize(spec.rect, width, height)) {
            (true, Bounds::Show(rect)) => (rect, true),
            _ => (
                Rect {
                    x: 0,
                    y: 0,
                    w: 2,
                    h: 2,
                },
                false,
            ),
        };

        let context = context_for(&spec.profile_dir)?;
        let manager = UserContentManager::new();
        for script in &spec.user_scripts {
            manager.add_script(&user_script_of(script));
        }
        let widget = webkit2gtk::WebView::builder()
            .web_context(&context)
            .user_content_manager(&manager)
            .build();
        let as_widget: gtk::Widget = widget.clone().upcast();
        let fixed = gtk::Fixed::new();
        as_widget.set_size_request(rect.w, rect.h);
        let (view_x, view_y) = bounds::placement(rect).view_origin;
        fixed.put(&as_widget, view_x, view_y);
        parts.overlay.add_overlay(&fixed);
        parts.overlay.set_overlay_pass_through(&fixed, true);
        if show {
            fixed.show_all();
        } else {
            as_widget.show();
        }

        if let Some(settings) = WebViewExt::settings(&widget) {
            settings.set_enable_fullscreen(false);
        }
        attach_child_edge_resize(&as_widget);
        self.connect_child_signals(&spec, &widget, &events);
        VIEWS.with(|views| {
            views.borrow_mut().insert(
                spec.label.clone(),
                ChildView {
                    tab_id: spec.tab_id.clone(),
                    fixed,
                    slot: Rc::new(Cell::new(rect)),
                    widget: widget.clone(),
                    events,
                },
            );
        });
        match env_from(&self.app) {
            Ok(env) => env
                .hooks
                .on_created(&spec.tab_id, &spec.session_id, &widget),
            Err(err) => tracing::warn!(
                "browser webview {}: creation hook skipped: {err}",
                spec.label
            ),
        }
        if spec.focused {
            widget.grab_focus();
        }
        widget.load_uri(&spec.url);
        Ok(())
    }

    fn connect_child_signals(
        &self,
        spec: &CreateSpec,
        widget: &webkit2gtk::WebView,
        events: &Arc<dyn ChildEvents>,
    ) {
        let tab_id = spec.tab_id.clone();

        connect_navigation_policy(widget, &spec.policy, &tab_id, events);

        let create_events = events.clone();
        let create_tab = tab_id.clone();
        widget.connect_create(move |_, action| {
            let url = action.request().and_then(|request| request.uri());
            if let Some(url) = url {
                create_events.on_new_window(&create_tab, &url);
            }
            None
        });

        let registry = self.registry.clone();
        let emitter = self.emitter.clone();
        let key_tab = tab_id.clone();
        widget.connect_key_press_event(move |_, event| {
            let Some(code) = code_from_evdev(event.hardware_keycode()) else {
                return glib::Propagation::Proceed;
            };
            let modifiers = event.state();
            let chord = Chord {
                ctrl: modifiers.contains(gdk::ModifierType::CONTROL_MASK),
                shift: modifiers.contains(gdk::ModifierType::SHIFT_MASK),
                alt: modifiers.contains(gdk::ModifierType::MOD1_MASK),
                meta: modifiers
                    .intersects(gdk::ModifierType::META_MASK | gdk::ModifierType::SUPER_MASK),
                code,
            };
            let typed = event.keyval().to_unicode();
            let Decision::Intercept(kind) = registry.decide_chord_for_key(&chord, typed) else {
                return glib::Propagation::Proceed;
            };
            if registry.apply_focus(&key_tab, FocusEvent::Intercept(kind))
                == FocusEffect::MoveToHost
                && let Some(host) = host_parts()
            {
                host.widget.grab_focus();
            }
            let key = typed
                .filter(|c| !c.is_control())
                .map_or_else(|| code.to_string(), |c| c.to_string());
            emitter.emit_to(
                "main",
                "browser:child-key",
                json!({
                    "code": code,
                    "key": key,
                    "ctrl": chord.ctrl,
                    "shift": chord.shift,
                    "alt": chord.alt,
                    "meta": chord.meta,
                }),
            );
            glib::Propagation::Stop
        });

        let registry = self.registry.clone();
        let focus_tab = tab_id.clone();
        let focus_emitter = self.emitter.clone();
        widget.connect_focus_in_event(move |_, _| {
            registry.apply_focus(&focus_tab, FocusEvent::ChildFocusIn);
            focus_emitter.emit_to("main", PAGE_FOCUS_EVENT, page_focus_payload(&focus_tab));
            glib::Propagation::Proceed
        });
        let registry = self.registry.clone();
        let focus_tab = tab_id.clone();
        widget.connect_focus_out_event(move |_, _| {
            registry.apply_focus(&focus_tab, FocusEvent::ChildFocusOut);
            glib::Propagation::Proceed
        });

        let load_events = events.clone();
        let load_tab = tab_id.clone();
        widget.connect_load_changed(move |view, event| match event {
            LoadEvent::Started => emit_page_event(view, &load_tab, &load_events, true),
            LoadEvent::Committed => load_events.on_commit(&load_tab),
            LoadEvent::Finished => emit_page_event(view, &load_tab, &load_events, false),
            _ => {}
        });

        let page_events = events.clone();
        let page_tab = tab_id.clone();
        widget.connect_uri_notify(move |view| {
            emit_page_event(view, &page_tab, &page_events, view.is_loading());
        });
        let page_events = events.clone();
        let page_tab = tab_id.clone();
        widget.connect_is_loading_notify(move |view| {
            emit_page_event(view, &page_tab, &page_events, view.is_loading());
        });
        let page_events = events.clone();
        let page_tab = tab_id.clone();
        widget.connect_title_notify(move |view| {
            emit_page_event(view, &page_tab, &page_events, view.is_loading());
        });
        if let Some(history) = widget.back_forward_list() {
            let page_events = events.clone();
            let page_tab = tab_id.clone();
            let observed = widget.downgrade();
            history.connect_local("changed", false, move |_| {
                if let Some(view) = observed.upgrade() {
                    emit_page_event(&view, &page_tab, &page_events, view.is_loading());
                }
                None
            });
        }

        let app = self.app.clone();
        let crash_tab = tab_id;
        widget.connect_web_process_terminated(move |_, reason| {
            tracing::error!("browser webview {crash_tab} web process terminated ({reason:?})");
            let outcome =
                env_from(&app).and_then(|env| handle_crash(&env, &crash_tab, Instant::now()));
            if let Err(err) = outcome {
                tracing::error!("recovering browser webview {crash_tab} failed: {err}");
            }
        });
    }

    fn apply_on_main(&self, label: &str, visibility: Visibility, rect: Rect) -> Result<()> {
        let view = view_of(label).ok_or_else(|| anyhow!("unknown browser webview: {label}"))?;
        let parts = host_parts().ok_or_else(|| anyhow!("the host webview is not wrapped"))?;
        match visibility {
            Visibility::Hidden => hide(&view, &parts),
            Visibility::Visible => {
                let (width, height) = (
                    parts.overlay.allocated_width(),
                    parts.overlay.allocated_height(),
                );
                match bounds::normalize(rect, width, height) {
                    Bounds::Show(visible) => place(&view, visible),
                    Bounds::Hide => hide(&view, &parts),
                }
            }
            Visibility::Parked => place(
                &view,
                Rect {
                    x: PARKED_ORIGIN.0,
                    y: PARKED_ORIGIN.1,
                    w: rect.w.max(1),
                    h: rect.h.max(1),
                },
            ),
        }
        Ok(())
    }

    fn close_on_main(&self, label: &str) -> Result<()> {
        let Some(view) = VIEWS.with(|views| views.borrow_mut().remove(label)) else {
            return Ok(());
        };
        if let Some(parts) = host_parts() {
            if view.widget.is_focus() {
                parts.widget.grab_focus();
            }
            parts.overlay.remove(&view.fixed);
        }
        // The signal closures keep clones of the view alive; destroying it is what ends
        // its web process instead of waiting for every clone to drop.
        unsafe { view.widget.destroy() };
        Ok(())
    }
}

fn place(view: &ChildView, rect: Rect) {
    let widget: &gtk::Widget = view.widget.upcast_ref();
    widget.set_size_request(rect.w, rect.h);
    view.slot.set(rect);
    view.fixed.queue_resize();
    view.fixed.show();
}

/// GTK may allocate synchronously from a widget call made while `VIEWS` is borrowed, so a busy
/// map leaves that one allocation to the overlay's default instead of panicking.
fn child_allocation(_: &gtk::Overlay, child: &gtk::Widget) -> Option<gdk::Rectangle> {
    let slot = VIEWS.with(|views| {
        let views = views.try_borrow().ok()?;
        views
            .values()
            .find(|view| view.fixed.upcast_ref::<gtk::Widget>() == child)
            .map(|view| view.slot.get())
    })?;
    let container = bounds::placement(slot).container?;
    Some(gdk::Rectangle::new(
        container.x,
        container.y,
        container.w,
        container.h,
    ))
}

fn hide(view: &ChildView, parts: &HostParts) {
    if view.widget.is_focus() {
        parts.widget.grab_focus();
    }
    view.fixed.hide();
}

/// The engine shares one `WebContext` per data manager, so one context per profile
/// directory is what keeps a workspace's cookies and storage together and apart from
/// every other workspace; its download handler is connected here, exactly once.
fn context_for(profile_dir: &Path) -> Result<WebContext> {
    CONTEXTS.with(|contexts| {
        contexts
            .borrow_mut()
            .get_or_create(profile_dir, || build_context(profile_dir))
    })
}

fn build_context(profile_dir: &Path) -> Result<WebContext> {
    super::profile::create_private_dir_all(profile_dir)
        .context("creating the browser profile directory")?;
    let dir = profile_dir.to_string_lossy();
    let manager = WebsiteDataManager::builder()
        .base_cache_directory(dir.as_ref())
        .base_data_directory(dir.as_ref())
        .build();
    if let Some(cookies) = manager.cookie_manager() {
        cookies.set_persistent_storage(
            &profile_dir.join("cookies").to_string_lossy(),
            CookiePersistentStorage::Text,
        );
    }
    let context = WebContext::with_website_data_manager(&manager);
    enable_sandbox(&context, profile_dir);
    connect_download_refusal(&context);
    Ok(context)
}

fn enable_sandbox(context: &WebContext, profile_dir: &Path) {
    static MISSING_WARNING: Once = Once::new();
    match sandbox_plan(which::which("bwrap").is_ok()) {
        SandboxPlan::Enable => {
            context.set_sandbox_enabled(true);
            // Cookies and storage belong to the unsandboxed network process, so a compromised
            // renderer only needs to see the profile, never write it.
            context.add_path_to_sandbox(profile_dir, true);
        }
        SandboxPlan::Skip => MISSING_WARNING.call_once(|| {
            tracing::warn!(
                "bubblewrap is not installed, so browser pages run without the WebKit sandbox"
            );
        }),
    }
}

fn connect_download_refusal(context: &WebContext) {
    context.connect_download_started(|_, download| {
        let url = download
            .request()
            .and_then(|request| request.uri())
            .map(|uri| uri.to_string())
            .unwrap_or_default();
        let source = download.web_view();
        download.cancel();
        let owner = source.and_then(|source| {
            VIEWS.with(|views| {
                views
                    .borrow()
                    .iter()
                    .find(|(_, view)| view.widget == source)
                    .map(|(label, view)| (label.clone(), view.events.clone()))
            })
        });
        if let Some((label, events)) = owner {
            events.on_download(&label, &url);
        }
    });
}

fn connect_navigation_policy(
    widget: &webkit2gtk::WebView,
    policy: &NavPolicy,
    tab_id: &str,
    events: &Arc<dyn ChildEvents>,
) {
    let policy = policy.clone();
    let tab_id = tab_id.to_string();
    let events = events.clone();
    widget.connect_decide_policy(move |_, decision, kind| match kind {
        PolicyDecisionType::NavigationAction => {
            let target = decision
                .downcast_ref::<NavigationPolicyDecision>()
                .and_then(|nav| nav.navigation_action())
                .and_then(|action| action.request())
                .and_then(|request| request.uri())
                .and_then(|uri| url::Url::parse(&uri).ok());
            if target.is_some_and(|target| policy.allows_action(&target)) {
                decision.use_();
            } else {
                decision.ignore();
            }
            true
        }
        PolicyDecisionType::NewWindowAction => {
            let target = decision
                .downcast_ref::<NavigationPolicyDecision>()
                .and_then(|nav| nav.navigation_action())
                .and_then(|action| action.request())
                .and_then(|request| request.uri());
            if let Some(target) = target {
                events.on_new_window(&tab_id, &target);
            }
            decision.ignore();
            true
        }
        PolicyDecisionType::Response => {
            let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() else {
                return false;
            };
            let frame = if response.is_main_frame_main_resource() {
                FrameKind::Main
            } else {
                FrameKind::Sub
            };
            let target = response
                .request()
                .and_then(|request| request.uri())
                .and_then(|uri| url::Url::parse(&uri).ok());
            if target.is_some_and(|target| !policy.allows_in(&target, frame)) {
                decision.ignore();
                return true;
            }
            false
        }
        _ => false,
    });
}

fn emit_page_event(
    view: &webkit2gtk::WebView,
    tab_id: &str,
    events: &Arc<dyn ChildEvents>,
    loading: bool,
) {
    let Some(url) = view.uri().map(|uri| uri.to_string()) else {
        return;
    };
    let history = HistoryState {
        can_back: view.can_go_back(),
        can_forward: view.can_go_forward(),
    };
    let mut event = page_event_for_uri_change(tab_id, &url, history, loading);
    if let Some(title) = view.title().filter(|title| !title.is_empty()) {
        event = page_event_for_title_change(&event, &title);
    }
    events.on_page_event(event);
}

impl ChildHost for GtkHost {
    fn create(&self, spec: &CreateSpec, events: Arc<dyn ChildEvents>) -> Result<()> {
        let spec = spec.clone();
        let label = spec.label.clone();
        self.dispatch(
            true,
            move |host| host.create_on_main(spec, events),
            move |host, ()| {
                if let Err(err) = host.close_on_main(&label) {
                    tracing::warn!("closing the abandoned browser webview {label} failed: {err}");
                }
            },
        )
    }

    fn apply(&self, label: &str, visibility: Visibility, rect: Rect) -> Result<()> {
        let label = label.to_string();
        self.on_main(move |host| host.apply_on_main(&label, visibility, rect))
    }

    fn navigate(&self, label: &str, url: &str) -> Result<()> {
        let (label, url) = (label.to_string(), url.to_string());
        self.on_main(move |_| {
            let view =
                view_of(&label).ok_or_else(|| anyhow!("unknown browser webview: {label}"))?;
            view.widget.load_uri(&url);
            Ok(())
        })
    }

    fn history(&self, label: &str, action: HistoryAction) -> Result<()> {
        let label = label.to_string();
        self.on_main(move |_| {
            let view =
                view_of(&label).ok_or_else(|| anyhow!("unknown browser webview: {label}"))?;
            match action {
                HistoryAction::Back => view.widget.go_back(),
                HistoryAction::Forward => view.widget.go_forward(),
                HistoryAction::Reload => view.widget.reload(),
                HistoryAction::HardReload => view.widget.reload_bypass_cache(),
            }
            Ok(())
        })
    }

    fn close(&self, label: &str) -> Result<()> {
        let label = label.to_string();
        self.on_main(move |host| host.close_on_main(&label))
    }

    fn focus(&self, label: &str) -> Result<()> {
        let label = label.to_string();
        self.on_main(move |_| {
            let view =
                view_of(&label).ok_or_else(|| anyhow!("unknown browser webview: {label}"))?;
            view.widget.grab_focus();
            Ok(())
        })
    }

    fn focus_host(&self) -> Result<()> {
        self.on_main(|_| {
            let parts = host_parts().ok_or_else(|| anyhow!("the host webview is not wrapped"))?;
            parts.widget.grab_focus();
            Ok(())
        })
    }

    fn window_active(&self) -> bool {
        self.app
            .get_webview_window("main")
            .is_some_and(|window| !window.is_minimized().unwrap_or(false))
    }
}
