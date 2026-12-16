use tauri::AppHandle;

use super::host::{EngineCall, EngineValue, HostError};

pub async fn call(
    _app: &AppHandle,
    _label: &str,
    _call: EngineCall,
) -> Result<EngineValue, HostError> {
    Err(HostError::Unavailable(
        "the agent browser tools are not available on this platform".into(),
    ))
}
