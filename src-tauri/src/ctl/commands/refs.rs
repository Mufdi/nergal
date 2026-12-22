use crate::ctl::CtlError;

fn invalid(name: &str, why: &str) -> CtlError {
    CtlError::new(
        "invalid_args",
        format!("`{name}` is not a valid ref name: {why}"),
    )
}

/// Mirrors `git check-ref-format` so a hostile name is refused before any dialog is shown
/// and before it can reach a git argument list as an option.
pub fn validate_ref(name: &str) -> Result<(), CtlError> {
    if name.is_empty() {
        return Err(invalid(name, "it is empty"));
    }
    if name.starts_with('-') {
        return Err(invalid(name, "it starts with `-`"));
    }
    if name.ends_with('/') || name.ends_with('.') {
        return Err(invalid(name, "it ends with `/` or `.`"));
    }
    if name.contains("..") || name.contains("@{") || name.contains("//") {
        return Err(invalid(name, "it contains a forbidden sequence"));
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c))
    {
        return Err(invalid(name, "it contains a forbidden character"));
    }
    if name
        .split('/')
        .any(|part| part.starts_with('.') || part.ends_with(".lock"))
    {
        return Err(invalid(
            name,
            "a component starts with `.` or ends with `.lock`",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "refs_tests.rs"]
mod tests;
