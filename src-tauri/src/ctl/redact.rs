use serde_json::Value;

pub fn args_summary(_command: &str, _args: &Value) -> String {
    unimplemented!(
        "agent-control-foundation 3.7: redact secret-looking names, cut long strings, cap 400"
    )
}

pub fn bounded_command(_name: &str) -> String {
    unimplemented!("agent-control-foundation 3.7: cut to 64 characters, escape control characters")
}

pub fn bounded_label(_label: &str) -> String {
    unimplemented!("agent-control-foundation 3.7: cut to 80 characters")
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
