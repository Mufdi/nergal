use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Semaphore;

use crate::ctl::CtlError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    Local,
    Network,
}

pub const READ_LIMIT: Duration = Duration::from_secs(60);

pub struct Pools {
    pub local: Arc<Semaphore>,
    pub network: Arc<Semaphore>,
}

impl Pools {
    pub fn new(local: usize, network: usize) -> Self {
        Self {
            local: Arc::new(Semaphore::new(local)),
            network: Arc::new(Semaphore::new(network)),
        }
    }

    pub fn production() -> Self {
        Self::new(8, 4)
    }
}

fn not_implemented() -> CtlError {
    CtlError::new("not_implemented", "blocking runner is not built yet")
}

pub async fn run_read_with<T: Send + 'static>(
    _sem: Arc<Semaphore>,
    _limit: Duration,
    _work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    Err(not_implemented())
}

pub async fn run_read<T: Send + 'static>(
    _pools: &Pools,
    _pool: Pool,
    _cwd: Option<&Path>,
    _work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    Err(not_implemented())
}

pub async fn run_effect<T: Send + 'static>(
    _cwd: Option<&Path>,
    _work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    Err(not_implemented())
}

pub fn cut_text(text: &str, _limit: usize) -> (String, bool) {
    (text.to_string(), false)
}

#[cfg(test)]
#[path = "blocking_tests.rs"]
mod tests;
