use super::host::HostError;

const DOCUMENT_GONE: &str = "Completion handler for function call is no longer reachable";
const MESSAGE_LIMIT: usize = 4096;

/// A page exception reaches the engine as `Error: <message>`, so only the engine's own bare text
/// is a vanished document. Matching a substring would let a page that throws that sentence turn
/// its script error into "the page navigated". The message is cut because the page chooses its
/// length.
pub fn classify_failure(message: &str) -> HostError {
    if message.trim() == DOCUMENT_GONE {
        HostError::DocumentGone
    } else {
        HostError::Engine(cut(message))
    }
}

fn cut(message: &str) -> String {
    if message.len() <= MESSAGE_LIMIT {
        return message.to_string();
    }
    let end = (0..=MESSAGE_LIMIT)
        .rev()
        .find(|index| message.is_char_boundary(*index))
        .unwrap_or(0);
    message[..end].to_string()
}
