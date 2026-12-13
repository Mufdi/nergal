use tokio::sync::watch;

pub struct CancelSource {
    _tx: watch::Sender<bool>,
}

pub struct CancelToken {
    _rx: Option<watch::Receiver<bool>>,
}

pub fn channel() -> (CancelSource, CancelToken) {
    let (tx, rx) = watch::channel(false);
    (CancelSource { _tx: tx }, CancelToken { _rx: Some(rx) })
}

impl CancelSource {
    pub fn cancel(&self) {
        unimplemented!("agent-control-foundation 4.4: fire the token")
    }
}

impl CancelToken {
    pub fn never() -> Self {
        Self { _rx: None }
    }

    pub async fn cancelled(&mut self) {
        unimplemented!(
            "agent-control-foundation 4.4: complete when the source fires, never for never()"
        )
    }
}

#[cfg(test)]
#[path = "cancel_tests.rs"]
mod tests;
