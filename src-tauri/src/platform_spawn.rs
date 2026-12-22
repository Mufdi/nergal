//! Cross-platform subprocess helpers.
//!
//! On Windows a GUI app has no attached console, so every background (non-PTY)
//! child spawned without `CREATE_NO_WINDOW` allocates a fresh console window
//! that flashes on screen — periodic pollers (git status, agent health checks)
//! strobe a `cmd` window every few seconds. POSIX has no analog; the helpers are
//! no-ops off Windows. PTY children are exempt: ConPTY owns their console.

use std::ffi::OsString;
use std::path::Path;

use tauri_plugin_opener::OpenerExt;

/// `CREATE_NO_WINDOW` (winbase.h) — run the child without allocating a console.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Suppress the console window of a background child process on Windows.
/// Chainable mid-builder: `Command::new("git").no_window().args(..)`.
pub trait NoWindow {
    fn no_window(&mut self) -> &mut Self;
}

impl NoWindow for std::process::Command {
    fn no_window(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(CREATE_NO_WINDOW);
        }
        self
    }
}

impl NoWindow for tokio::process::Command {
    fn no_window(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            self.creation_flags(CREATE_NO_WINDOW);
        }
        self
    }
}

/// Spawn a fire-and-forget child and reap it on a detached thread. Dropping a
/// `Child` without `wait()` leaves a zombie per spawn on unix for the app's
/// whole lifetime (BUG-40).
pub trait SpawnReaped {
    fn spawn_reaped(&mut self) -> std::io::Result<u32>;
}

impl SpawnReaped for std::process::Command {
    fn spawn_reaped(&mut self) -> std::io::Result<u32> {
        let mut child = self.spawn()?;
        let pid = child.id();
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(pid)
    }
}

/// The command that opens `dir` in the default app of `inode/directory`, or
/// `None` when there is no such app.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn folder_launch(app_id: Option<&str>, dir: &Path) -> Option<(String, Vec<OsString>)> {
    let args = vec![OsString::from(app_id?), dir.as_os_str().to_owned()];
    Some(("gtk-launch".to_string(), args))
}

/// Resolve the default application id for a MIME type via `xdg-mime`, or
/// `None` when no handler is registered (empty output) / the query fails.
#[cfg(target_os = "linux")]
pub(crate) fn default_app_for_mime(mime: &str) -> Option<String> {
    let out = std::process::Command::new("xdg-mime")
        .args(["query", "default", mime])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let app = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!app.is_empty()).then_some(app)
}

/// Shows the contents of `dir` in the file manager. Blocks on Linux: keep it off the main thread.
pub(crate) fn open_folder(app: &tauri::AppHandle, dir: &Path) -> Result<(), String> {
    // `xdg-open` can follow the host's `file:` scheme handler instead of the folder's app.
    #[cfg(target_os = "linux")]
    if let Some((program, args)) =
        folder_launch(default_app_for_mime("inode/directory").as_deref(), dir)
        && std::process::Command::new(program)
            .args(args)
            .spawn_reaped()
            .is_ok()
    {
        return Ok(());
    }
    app.opener()
        .open_path(dir.to_string_lossy().as_ref(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::{SpawnReaped, folder_launch};
    use std::ffi::OsString;
    use std::path::Path;
    use std::time::{Duration, Instant};

    #[test]
    fn spawn_reaped_leaves_no_zombie() {
        let pid = std::process::Command::new("true").spawn_reaped().unwrap() as libc::pid_t;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let mut status = 0;
            // SAFETY: plain waitpid probe on a pid this process spawned.
            let r = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
            let reaped =
                r == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD);
            if reaped {
                return;
            }
            assert!(Instant::now() < deadline, "child {pid} was never reaped");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn folder_launch_passes_the_app_id_and_the_folder_as_separate_arguments() {
        let app = "org.gnome.Nautilus.desktop";
        let launch = |dir: &str| {
            Some((
                "gtk-launch".to_string(),
                vec![OsString::from(app), OsString::from(dir)],
            ))
        };
        let cases = [
            (Some(app), "/data/recovery", launch("/data/recovery")),
            (Some(app), "/data/my copies", launch("/data/my copies")),
            (Some(app), "/data/-recovery", launch("/data/-recovery")),
            (None, "/data/recovery", None),
        ];
        for (app_id, dir, expected) in cases {
            assert_eq!(folder_launch(app_id, Path::new(dir)), expected, "{dir}");
        }
    }
}
