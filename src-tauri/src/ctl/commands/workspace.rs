use serde_json::Value;

use crate::ctl::CtlError;
use crate::mcp::DaemonContext;

pub fn list(_ctx: &DaemonContext) -> Result<Value, CtlError> {
    unimplemented!("agent-control-foundation 6.5: workspaces as {{id, name, repo_path, is_git}}")
}
