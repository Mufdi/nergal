use super::host::HostError;

const DOCUMENT_GONE: &str = "Completion handler for function call is no longer reachable";

/// A page exception reaches the engine as `Error: <message>`, so only the engine's own bare text
/// is a vanished document. Matching a substring would let a page that throws that sentence turn
/// its script error into "the page navigated".
pub fn classify_failure(message: &str) -> HostError {
    if message.trim() == DOCUMENT_GONE {
        HostError::DocumentGone
    } else {
        HostError::Engine(message.to_string())
    }
}
