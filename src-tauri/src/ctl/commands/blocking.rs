use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;

use crate::ctl::CtlError;
use crate::worktree::read_run::ReadDeadline;
use crate::worktree::{EnvView, NoPrompt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    Local,
    Network,
}

pub const READ_LIMIT: Duration = Duration::from_secs(60);

pub struct Pools {
    pub local: Arc<Semaphore>,
    pub network: Arc<Semaphore>,
    pub read_limit: Duration,
}

impl Pools {
    pub fn new(local: usize, network: usize) -> Self {
        Self {
            local: Arc::new(Semaphore::new(local)),
            network: Arc::new(Semaphore::new(network)),
            read_limit: READ_LIMIT,
        }
    }

    pub fn with_read_limit(mut self, limit: Duration) -> Self {
        self.read_limit = limit;
        self
    }

    pub fn production() -> Self {
        Self::new(8, 4)
    }
}

fn timeout_error() -> CtlError {
    CtlError::new(
        "command_timeout",
        "the command did not finish in time; part of its work may still be running",
    )
}

fn work_failed(message: String) -> CtlError {
    CtlError::new("failed", message)
}

fn internal(what: &str) -> CtlError {
    CtlError::new("internal", format!("{what} ended unexpectedly"))
}

pub async fn run_read_with<T: Send + 'static>(
    sem: Arc<Semaphore>,
    limit: Duration,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    let deadline = Instant::now() + limit;
    let call = async move {
        let permit = sem
            .acquire_owned()
            .await
            .map_err(|_| internal("the read pool"))?;
        let (joined, cut) = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let read = ReadDeadline::install(deadline);
            let out = work();
            (out, read.was_cut())
        })
        .await
        .map_err(|_| internal("the read"))?;
        if cut {
            return Err(match joined {
                // This one names the call that hung.
                Err(message) if message.contains("timed out") => {
                    CtlError::new("command_timeout", message)
                }
                _ => timeout_error(),
            });
        }
        joined.map_err(work_failed)
    };
    tokio::time::timeout(limit, call)
        .await
        .map_err(|_| timeout_error())?
}

pub async fn run_read<T: Send + 'static>(
    pools: &Pools,
    pool: Pool,
    cwd: Option<&Path>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    let sem = match pool {
        Pool::Local => pools.local.clone(),
        Pool::Network => pools.network.clone(),
    };
    let cwd = cwd.map(Path::to_path_buf);
    run_read_with(sem, pools.read_limit, move || {
        let _guard = NoPrompt::for_read(cwd.as_deref(), &EnvView::process());
        work()
    })
    .await
}

pub async fn run_effect<T: Send + 'static>(
    cwd: Option<&Path>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    let cwd = cwd.map(Path::to_path_buf);
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _guard = NoPrompt::for_cwd(cwd.as_deref(), &EnvView::process());
        let _ = tx.send(work());
    });
    rx.await
        .map_err(|_| internal("the command"))?
        .map_err(work_failed)
}

pub fn cut_text(text: &str, limit: usize) -> (String, bool) {
    if text.len() <= limit {
        return (text.to_string(), false);
    }
    let mut end = limit;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_string(), true)
}

#[cfg(test)]
#[path = "blocking_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "blocking_read_git_tests.rs"]
mod read_git_tests;

#[cfg(all(test, unix))]
#[path = "blocking_kill_tests.rs"]
mod kill_tests;
