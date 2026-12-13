use serde_json::Value;

pub fn validate(_schema: &Value, _args: &Value) -> Result<(), String> {
    unimplemented!(
        "agent-control-foundation 3.7: type, enum, required, properties, additionalProperties, minimum, maximum"
    )
}

#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
