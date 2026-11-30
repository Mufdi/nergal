use std::borrow::Cow;

pub(crate) const APC_BODY_CAP: usize = 96 * 1024 * 1024;

pub(crate) struct ApcGuard {
    cap: usize,
}

impl ApcGuard {
    pub(crate) fn new() -> Self {
        Self::with_cap(APC_BODY_CAP)
    }

    pub(crate) fn with_cap(cap: usize) -> Self {
        Self { cap }
    }

    pub(crate) fn guard<'a>(&mut self, bytes: &'a [u8]) -> Cow<'a, [u8]> {
        let _ = self.cap;
        Cow::Borrowed(bytes)
    }
}

#[cfg(test)]
#[path = "apc_guard_tests.rs"]
mod tests;
