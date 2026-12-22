use tauri::AppHandle;

use super::dialogs::DialogAnswer;
use super::host::{EngineCall, EngineValue, HostError, RawSnapshot, SnapshotRegion};

pub async fn call(
    _app: &AppHandle,
    _label: &str,
    _call: EngineCall,
) -> Result<EngineValue, HostError> {
    Err(HostError::Unavailable(
        "the agent browser tools are not available on this platform".into(),
    ))
}

pub async fn evaluate(
    _app: &AppHandle,
    _label: &str,
    _code: &str,
) -> Result<EngineValue, HostError> {
    Err(unavailable())
}

pub async fn snapshot(
    _app: &AppHandle,
    _label: &str,
    _region: SnapshotRegion,
) -> Result<RawSnapshot, HostError> {
    Err(unavailable())
}

pub fn dialog_answer(_app: &AppHandle, _id: u64, _answer: DialogAnswer) -> Result<(), HostError> {
    Err(unavailable())
}

pub fn forget_dialog(_app: &AppHandle, _id: u64) {}

fn unavailable() -> HostError {
    HostError::Unavailable("the agent browser tools are not available on this platform".into())
}
