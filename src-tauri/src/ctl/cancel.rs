use tokio::sync::watch;

pub struct CancelSource {
    tx: watch::Sender<bool>,
}

pub struct CancelToken {
    rx: Option<watch::Receiver<bool>>,
}

pub fn channel() -> (CancelSource, CancelToken) {
    let (tx, rx) = watch::channel(false);
    (CancelSource { tx }, CancelToken { rx: Some(rx) })
}

impl CancelSource {
    pub fn cancel(&self) {
        self.tx.send_replace(true);
    }
}

impl CancelToken {
    pub fn never() -> Self {
        Self { rx: None }
    }

    /// A dropped source is not a cancellation: only an explicit `cancel()` completes it.
    pub async fn cancelled(&mut self) {
        let Some(rx) = self.rx.as_mut() else {
            std::future::pending::<()>().await;
            return;
        };
        if rx.wait_for(|fired| *fired).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[cfg(test)]
#[path = "cancel_tests.rs"]
mod tests;
