use serde_json::Value;

use crate::ctl::host::CtlHost;

pub fn emit_domain(
    _host: &dyn CtlHost,
    _domain: &str,
    _session_id: Option<&str>,
    _workspace_id: Option<&str>,
    _extra: Option<Value>,
) {
}

#[cfg(test)]
#[path = "domain_tests.rs"]
mod domain_tests;
