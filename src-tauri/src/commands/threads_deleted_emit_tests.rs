use super::emit_threads_deleted;
use crate::mcp::delivery::{EmitHandle, SessionDelivery, SettleCallback};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
struct Recorder {
    events: Arc<Mutex<Vec<(String, Value)>>>,
}

impl SessionDelivery for Recorder {
    fn wake_idle(
        &self,
        _session_id: &str,
        _note: &str,
        _on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("recorder never pastes"))
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<crate::agents::state::OwnerKey> {
        None
    }

    fn emit(&self, event: &str, payload: Value) {
        self.events
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }

    fn emit_handle(&self) -> EmitHandle {
        let events = self.events.clone();
        Box::new(move |event, payload| {
            events.lock().unwrap().push((event.to_string(), payload));
        })
    }
}

#[test]
fn non_empty_ids_emit_one_threads_deleted_event() {
    let rec = Recorder::default();

    emit_threads_deleted(&rec, &["t1".to_string(), "t2".to_string()]);

    let events = rec.events.lock().unwrap().clone();
    assert_eq!(
        events,
        vec![(
            "crossmsg:threads-deleted".to_string(),
            json!({ "thread_ids": ["t1", "t2"] })
        )]
    );
}

#[test]
fn empty_ids_emit_nothing() {
    let rec = Recorder::default();

    emit_threads_deleted(&rec, &[]);

    assert!(rec.events.lock().unwrap().is_empty());
}
