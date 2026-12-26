//! Layer 2 of the credential filters: it withholds instead of masking, and shares no rule with
//! the mask, so that a wrong rule in one does not weaken the other.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use anyhow::anyhow;
use regex::Regex;

const NEAR_CHARS: usize = 40;
/// Longest secret word, so that a word that ends 40 characters away is still whole in the window.
const LONGEST_WORD: usize = "authorization".len();

struct Rules {
    prefix: Regex,
    slack: Regex,
    key_begin: Regex,
    key_end: Regex,
    run: Regex,
    word: Regex,
}

impl Rules {
    fn compile() -> Result<Self, regex::Error> {
        Ok(Self {
            prefix: Regex::new(
                r"lin_api_|lin_oauth_|sk-|sk_live_|sk_test_|ghp_|gho_|ghs_|ghu_|ghr_|github_pat_|glpat-|xoxa-|xoxb-|xoxp-|xoxr-|npm_|sbp_|AKIA|AIza|ya29\.|xsmtpsib-|dop_v1_|doo_v1_|dor_v1_|shpat_|shpca_|shppa_|shpss_|hvs\.[A-Za-z0-9_-]|SG\.[A-Za-z0-9_-]|rk_live_|rk_test_|AGE-SECRET-KEY-|pk_[0-9]+_[A-Za-z0-9]|hf_[A-Za-z0-9]{20}|pypi-[A-Za-z0-9_-]{20}",
            )?,
            slack: Regex::new(r"hooks\.slack\.com/services/[A-Za-z0-9_-]")?,
            key_begin: Regex::new(r"-----BEGIN[^-]*PRIVATE KEY[^-]*-----")?,
            key_end: Regex::new(r"-----END[^-]*-----")?,
            run: Regex::new(r"[A-Za-z0-9_+=-]{20,}")?,
            word: Regex::new(r"(?i)password|api[ _-]?key|secret|token|credential|authorization")?,
        })
    }
}

static RULES: LazyLock<Result<Rules, regex::Error>> = LazyLock::new(Rules::compile);

fn entropy(run: &str) -> f64 {
    let mut counts: HashMap<char, u32> = HashMap::new();
    for c in run.chars() {
        *counts.entry(c).or_default() += 1;
    }
    let length = run.chars().count() as f64;
    counts
        .values()
        .map(|&n| {
            let p = f64::from(n) / length;
            -p * p.log2()
        })
        .sum()
}

fn near_a_word(rules: &Rules, text: &str, found: &Range<usize>) -> bool {
    let reach = NEAR_CHARS + LONGEST_WORD;
    let low = text
        .get(..found.start)
        .and_then(|head| head.char_indices().rev().nth(reach - 1))
        .map_or(0, |(at, _)| at);
    let high = text
        .get(found.end..)
        .and_then(|tail| tail.char_indices().nth(reach))
        .map_or(text.len(), |(at, _)| found.end + at);
    text.get(low..high).is_some_and(|w| rules.word.is_match(w))
}

/// The credentials of a text without line breaks, each as the whole words that hold it.
pub(crate) fn inspect(text: &str) -> anyhow::Result<Vec<Range<usize>>> {
    let rules = RULES
        .as_ref()
        .map_err(|_| anyhow!("the credential detector is not available"))?;
    let mut found: Vec<Range<usize>> = Vec::new();
    found.extend(rules.slack.find_iter(text).map(|m| m.range()));
    found.extend(
        rules
            .prefix
            .find_iter(text)
            .filter(|m| {
                !text
                    .get(..m.start())
                    .and_then(|head| head.chars().next_back())
                    .is_some_and(char::is_alphanumeric)
            })
            .map(|m| m.range()),
    );
    let ends: Vec<Range<usize>> = rules.key_end.find_iter(text).map(|m| m.range()).collect();
    for begin in rules.key_begin.find_iter(text) {
        let next = ends.partition_point(|end| end.start < begin.end());
        let end = ends.get(next).map_or(text.len(), |end| end.end);
        found.push(begin.start()..end);
    }
    for run in rules.run.find_iter(text) {
        let value = run.as_str();
        if !value.chars().any(|c| c.is_ascii_alphabetic())
            || !value.chars().any(|c| c.is_ascii_digit())
        {
            continue;
        }
        let bits = entropy(value);
        if (value.len() >= 32 && bits >= 4.0)
            || (bits >= 3.5 && near_a_word(rules, text, &run.range()))
        {
            found.push(run.range());
        }
    }
    found.sort_by_key(|range| range.start);

    let spaces: Vec<usize> = text.match_indices(' ').map(|(at, _)| at).collect();
    let mut words: Vec<Range<usize>> = Vec::with_capacity(found.len());
    for range in found {
        let before = spaces.partition_point(|&s| s < range.start);
        let start = before
            .checked_sub(1)
            .and_then(|i| spaces.get(i))
            .map_or(0, |s| s + 1);
        let after = spaces.partition_point(|&s| s < range.end);
        let end = spaces.get(after).copied().unwrap_or(text.len());
        match words.last_mut() {
            Some(last) if start <= last.end => last.end = last.end.max(end),
            _ => words.push(start..end),
        }
    }
    Ok(words)
}

#[cfg(test)]
#[path = "transcript_detector_prefix_tests.rs"]
mod prefix_tests;
