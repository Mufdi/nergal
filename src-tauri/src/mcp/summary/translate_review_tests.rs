use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Semaphore;

use super::{TranslateEnv, TranslateError, translate_with};
use crate::agents::{HeadlessOutput, HeadlessPrintCommand};
use crate::config::{Config, SummaryBackend, SummaryConfig};

/// The config changes between the first read and every later one, as when the user edits
/// Settings while a request waits.
struct Env {
    before: Config,
    after: Config,
    reads: AtomicUsize,
    slots: Semaphore,
    calls: Mutex<Vec<SummaryConfig>>,
}

impl Env {
    fn new(before: Config, after: Config) -> Self {
        Env {
            before,
            after,
            reads: AtomicUsize::new(0),
            slots: Semaphore::new(2),
            calls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl TranslateEnv for Env {
    fn config(&self) -> Config {
        match self.reads.fetch_add(1, Ordering::SeqCst) {
            0 => self.before.clone(),
            _ => self.after.clone(),
        }
    }

    fn session_project(&self, _session_id: &str) -> Option<PathBuf> {
        Some(std::env::temp_dir())
    }

    fn default_agent_command(&self, _cfg: &Config) -> Option<HeadlessPrintCommand> {
        Some(HeadlessPrintCommand {
            binary: "claude".into(),
            args: vec!["-p".into()],
            output: HeadlessOutput::Stdout,
        })
    }

    fn api_key(&self) -> anyhow::Result<Option<String>> {
        Ok(Some("k".into()))
    }

    fn slots(&self) -> &Semaphore {
        &self.slots
    }

    async fn call(
        &self,
        cfg: &SummaryConfig,
        _agent_cmd: Option<HeadlessPrintCommand>,
        _instruction: &str,
        _text: &str,
    ) -> anyhow::Result<String> {
        self.calls.lock().unwrap().push(cfg.clone());
        Ok(r#"{"1":"Hola"}"#.into())
    }
}

fn config(backend: SummaryBackend) -> Config {
    let mut cfg = Config::default();
    cfg.summary.backend = backend;
    cfg
}

fn api(url: &str) -> Config {
    let mut cfg = config(SummaryBackend::ApiKey);
    cfg.summary.api_base_url = Some(url.into());
    cfg.summary.api_model = Some("m".into());
    cfg
}

/// Sends one request while both slots are taken, then frees them.
async fn after_a_wait(env: &Env, id: &str) -> Result<Vec<Option<String>>, TranslateError> {
    let taken = env.slots.acquire_many(2).await.unwrap();
    let passages = ["Hello".to_string()];
    let request = translate_with(env, id, "S1", "Spanish", &passages);
    let release = async {
        while env.reads.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(env.calls.lock().unwrap().is_empty());
        drop(taken);
    };
    let (result, ()) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(request, release)
    })
    .await
    .expect("the request never ended");
    result
}

#[tokio::test]
async fn consent_withdrawn_while_a_request_waits() {
    let on = config(SummaryBackend::AgentCli);
    let mut project_off = on.clone();
    project_off.summary.disabled_projects =
        vec![Config::canonicalize_project_path(&std::env::temp_dir())];
    for (reason, after) in [
        ("off", config(SummaryBackend::Off)),
        ("project_off", project_off),
    ] {
        let env = Env::new(on.clone(), after);

        let result = after_a_wait(&env, &format!("withdrawn-{reason}")).await;

        assert_eq!(env.calls.lock().unwrap().len(), 0, "{reason}");
        assert_eq!(result.map_err(|e| e.code), Err(reason));
        assert_eq!(env.slots.available_permits(), 2, "{reason}");
    }
}

#[tokio::test]
async fn another_api_address_after_the_wait_is_the_one_that_gets_the_call() {
    let env = Env::new(api("http://old.invalid"), api("http://new.invalid"));

    after_a_wait(&env, "moved").await.unwrap();

    let urls: Vec<Option<String>> = env
        .calls
        .lock()
        .unwrap()
        .iter()
        .map(|cfg| cfg.api_base_url.clone())
        .collect();
    assert_eq!(urls, [Some("http://new.invalid".to_string())]);
}
