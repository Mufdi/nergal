# Evidence: browser-child-webview

## Gate 1.2 (2026-12-15): PASS

Run on a debug build of branch HEAD `0d3d81c0` plus a throwaway probe, never committed. Setup: tauri `unstable` and `gtk = "0.18"` (`Cargo.lock` kept tauri 2.11.1), Vite on port 1420, the binary launched with an isolated scratch HOME and XDG dirs so no real user state was touched. X11, WebKitGTK 2.50.

- (a) Wrap in `setup`: the host webview's parent is a `GtkBox` inside the config-created `GtkApplicationWindow`. Removed from the box, put in a `gtk::Overlay`, and the overlay packed back with expand and fill. The app renders normally.
- (b) `Window::add_child` from `app.get_window("main")` inside one `run_on_main_thread` closure, `focused(false)`, remote `https://example.com/`: returns in 2-4 ms and the page load finishes in about 225 ms. After `add_child` the child's parent is the `GtkBox`; reparented into a `gtk::Fixed` overlay child (`set_overlay_pass_through`) at 500,120 600x450 it renders at that rect over the host. The host keeps keyboard focus right after `add_child`, after placement and 4 s later; real keys (xdotool) reach the host key-press handler, never the child.
- (c) Edge resize: under `unstable` without a handler, dragging the right edge by 200 px leaves the width unchanged (loss confirmed, design D12). Control: the installed release build without `unstable` resizes. With a host `button-press-event` handler (x within 8 px of the right edge, `toplevel()` downcast to `gtk::Window`, `begin_resize_drag(East, ...)`, propagation stopped) the resize works again.
- `with_webview` plus `recv_timeout` from the main thread runs inline and does not deadlock.
- The `WebviewWindow::as_ref().window()` fallback was not needed.
