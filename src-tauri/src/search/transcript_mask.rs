/// The masked form of a message, with each run of white space turned into one space.
pub(crate) fn mask(_text: &str) -> anyhow::Result<String> {
    Ok(String::new())
}

#[cfg(test)]
#[path = "transcript_mask_tests.rs"]
mod tests;
