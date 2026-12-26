use std::collections::HashMap;

use super::*;

/// `bm25` compares the words of the query with each other for every match, so 10 KB of text from
/// an agent would hold the database lock, and the window, for many seconds. Both limits are
/// needed: one word can hold many tokens (`a-a-a`).
const MAX_BYTES: usize = 1024;
const MAX_WORDS: usize = 32;

impl Database {
    /// `bm25` of every indexed summary that holds all the words of `query`, by
    /// session id. Lower is more relevant.
    pub fn session_summary_relevance(&self, query: &str) -> Result<HashMap<String, f64>> {
        let Some(expression) = match_expression(query) else {
            return Ok(HashMap::new());
        };
        let mut stmt = self.conn.prepare(
            "SELECT session_id, bm25(session_summaries_fts) FROM session_summaries_fts
             WHERE session_summaries_fts MATCH ?1",
        )?;
        let rows = stmt.query_map([expression], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Quoting keeps user text out of the FTS5 query syntax. Control characters
/// split words because a NUL ends the expression early. FTS5 drops punctuation, so a prefix mark
/// after `C++` would find every word that starts with `c`.
fn match_expression(query: &str) -> Option<String> {
    let mut words: Vec<&str> = Vec::new();
    for word in query[..query.floor_char_boundary(MAX_BYTES)]
        .split(|c: char| c.is_whitespace() || c.is_control())
    {
        if words.len() == MAX_WORDS {
            break;
        }
        if !word.is_empty() && !words.contains(&word) {
            words.push(word);
        }
    }
    let quoted: Vec<String> = words
        .iter()
        .map(|word| {
            let prefix = if word.ends_with(char::is_alphanumeric) {
                "*"
            } else {
                ""
            };
            format!("\"{}\"{prefix}", word.replace('"', "\"\""))
        })
        .collect();
    (!quoted.is_empty()).then(|| quoted.join(" "))
}
