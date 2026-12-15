use crate::ctl::CtlError;

pub fn validate_ref(_name: &str) -> Result<(), CtlError> {
    Err(CtlError::new(
        "not_implemented",
        "ref validation is not built yet",
    ))
}

#[cfg(test)]
#[path = "refs_tests.rs"]
mod tests;
