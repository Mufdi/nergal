//! Layer 1 of the credential filters of the transcript search: every rule finds its parts in the
//! original text, and one step replaces their union, so no rule can eat the marker of another.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use anyhow::anyhow;
use regex::Regex;

const MASK: &str = "***";
const SEPARATORS: [char; 6] = ['=', ':', '!', '+', '?', '>'];
const WORD: &str =
    "(?:password|passwd|passphrase|pass|pwd|secret|token|key|credentials|credential)";
const SCHEME: &str = "(?:bearer|basic|token|digest|negotiate|ntlm)";
const SCHEME_CHAIN: usize = 4;
const GAP: &str = r"(?:\s|\\\r?\n)";
/// What Markdown and code put between a name and its separator: emphasis, code marks, the close
/// of a quoted key and of an index.
const CLOSING: &str = r#"(?:\\*["']|[*_`\]])"#;

struct Rules {
    name: Regex,
    flag: Regex,
    secret_flag_value: Regex,
    user: Regex,
    header: Regex,
    bearer: Regex,
    scheme: Regex,
    lone_scheme: Regex,
    opening_quote: Regex,
    address: Regex,
    prefix: Regex,
    jwt: Regex,
    slack: Regex,
    run: Regex,
    key_begin: Regex,
    key_end: Regex,
}

impl Rules {
    fn compile() -> Result<Self, regex::Error> {
        let name_tail = r"(?:[0-9_.-][\w.-]*)?";
        let separator = r"[!+?>]*[=:][=:!+?>]*";
        Ok(Self {
            name: Regex::new(&format!(
                "(?i){WORD}{name_tail}((?:{CLOSING}|{GAP})*){separator}"
            ))?,
            flag: Regex::new(&format!(
                r"(?i)--?[\w.-]*{WORD}{name_tail}({CLOSING}*)(?:=|{GAP}+)"
            ))?,
            secret_flag_value: Regex::new(&format!(r"(?i)^--?[\w.-]*{WORD}{name_tail}(?:$|=|\s)"))?,
            user: Regex::new(&format!(
                r"(?:--user|-[A-Za-z0-9]*u)({CLOSING}*)(?:=|{GAP}+)|-u"
            ))?,
            header: Regex::new(&format!(
                "(?i)authorization((?:{CLOSING}|{GAP})*){separator}"
            ))?,
            bearer: Regex::new(&format!(r"(?i)(?-u:\b)bearer{GAP}+"))?,
            scheme: Regex::new(&format!(r"(?i)^{SCHEME}{GAP}+"))?,
            lone_scheme: Regex::new(&format!("(?i)^{SCHEME}$"))?,
            opening_quote: Regex::new(r#"^\$?(\\*)(["'`])"#)?,
            address: Regex::new(r"[A-Za-z][A-Za-z0-9+.-]*://([^/?#\s]*)@")?,
            prefix: Regex::new(
                r"(?:lin_api_|lin_oauth_|sk-|sk_live_|sk_test_|ghp_|gho_|ghs_|ghu_|ghr_|github_pat_|glpat-|xoxa-|xoxb-|xoxp-|xoxr-|npm_|sbp_|AKIA|AIza|ya29\.|xsmtpsib-|dop_v1_|doo_v1_|dor_v1_|shpat_|shpca_|shppa_|shpss_|hvs\.|rk_live_|rk_test_|AGE-SECRET-KEY-|pk_[0-9]+_)[A-Za-z0-9_-]+|SG\.[A-Za-z0-9_-][A-Za-z0-9_.-]*|hf_[A-Za-z0-9]{20,}|pypi-[A-Za-z0-9_-]{20,}",
            )?,
            jwt: Regex::new(r"eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*")?,
            slack: Regex::new(r#"hooks\.slack\.com/services/([^\s"']+)"#)?,
            run: Regex::new(r"[A-Za-z0-9_+-]{32,}=*")?,
            key_begin: Regex::new(r"-----BEGIN[^-\r\n]*PRIVATE KEY[^-\r\n]*-----")?,
            key_end: Regex::new(r"-----END[^-\r\n]*-----")?,
        })
    }
}

static RULES: LazyLock<Result<Rules, regex::Error>> = LazyLock::new(Rules::compile);

/// Positions that end a value, found once per message: a scan from each marker would be
/// quadratic on a message full of markers.
struct Ends<'a> {
    text: &'a str,
    spaces: Vec<usize>,
    colons: Vec<usize>,
    /// (quote, backslashes before it) -> (end of the quoted content, position of the quote).
    quotes: HashMap<(u8, usize), Vec<(usize, usize)>>,
}

impl<'a> Ends<'a> {
    fn of(text: &'a str) -> Self {
        let mut spaces = Vec::new();
        let mut colons = Vec::new();
        let mut quotes: HashMap<(u8, usize), Vec<(usize, usize)>> = HashMap::new();
        let mut slashes = 0usize;
        for (at, c) in text.char_indices() {
            if c.is_whitespace() && !(slashes > 0 && matches!(c, ' ' | '\t')) {
                spaces.push(at);
            }
            if c == ':' {
                colons.push(at);
            }
            if matches!(c, '"' | '\'' | '`') {
                quotes
                    .entry((c as u8, slashes))
                    .or_default()
                    .push((at - slashes, at));
            }
            slashes = if c == '\\' { slashes + 1 } else { 0 };
        }
        Self {
            text,
            spaces,
            colons,
            quotes,
        }
    }

    fn rest(&self, at: usize) -> &'a str {
        self.text.get(at..).unwrap_or_default()
    }

    fn unquoted(&self, from: usize) -> usize {
        let next = self.spaces.partition_point(|&s| s < from);
        self.spaces.get(next).copied().unwrap_or(self.text.len())
    }

    fn holds_a_colon(&self, span: &Range<usize>) -> bool {
        let next = self.colons.partition_point(|&at| at < span.start);
        self.colons.get(next).is_some_and(|&at| at < span.end)
    }

    /// Where the content ends when a quote of this form closes at or after `from`.
    fn closing(&self, quote: u8, slashes: usize, from: usize) -> usize {
        self.quotes
            .get(&(quote, slashes))
            .and_then(|list| list.get(list.partition_point(|&(_, at)| at < from)))
            .map_or(self.text.len(), |&(end, _)| end.max(from))
    }
}

fn quoted(rules: &Rules, ends: &Ends<'_>, from: usize) -> Option<Range<usize>> {
    let opening = rules.opening_quote.captures(ends.rest(from))?;
    let quote = *opening.get(2)?.as_str().as_bytes().first()?;
    let start = from + opening.get(0)?.end();
    let end = ends.closing(quote, opening.get(1)?.len(), start);
    // A shell reads backticks as a command, and what is joined to it belongs to the same word.
    Some(
        start..if quote == b'`' {
            ends.unquoted(end)
        } else {
            end
        },
    )
}

/// The value as it stands after the separator, with its markup: the rules that skip markup can
/// stop earlier than white space, and this span keeps what they leave.
fn with_markup(ends: &Ends<'_>, marker_end: usize, from: usize) -> Option<Range<usize>> {
    let tail = ends.rest(marker_end);
    let start = marker_end + tail.len() - tail.trim_start().len();
    let span = start..ends.unquoted(start);
    let word = ends.text.get(span.clone())?;
    let diverges = start < from || word.starts_with('`');
    (diverges && !word.chars().all(is_markup)).then_some(span)
}

fn is_markup(c: char) -> bool {
    matches!(c, '*' | '_' | '`')
}

fn value(rules: &Rules, ends: &Ends<'_>, from: usize) -> Range<usize> {
    if let Some(found) = quoted(rules, ends, from) {
        return found;
    }
    let mut at = from;
    // Bounded: each marker of a long chain of scheme words would walk the whole chain.
    for _ in 0..SCHEME_CHAIN {
        let Some(scheme) = rules.scheme.find(ends.rest(at)) else {
            break;
        };
        at += scheme.end();
        if let Some(found) = quoted(rules, ends, at) {
            return from..found.end;
        }
    }
    from..ends.unquoted(at)
}

/// The quote directly before the name, header or flag that holds `marker`, when there is one.
fn quote_before(text: &str, marker: usize, floor: usize) -> Option<(u8, usize)> {
    let head = text.get(floor..marker)?;
    let head = head.trim_end_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'));
    let quote = head
        .chars()
        .next_back()
        .filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let before = head.strip_suffix(quote)?;
    let slashes = before.len() - before.trim_end_matches('\\').len();
    Some((quote as u8, slashes))
}

/// Where the value begins after a marker: past emphasis, white space and the code marks that close
/// around the name. A code mark directly before the value stays, it is the quote of the value.
fn skip_markup(text: &str, from: usize) -> usize {
    let mut rest = text.get(from..).unwrap_or_default().chars().peekable();
    let mut at = from;
    while let Some(c) = rest.next() {
        let next = rest.peek().copied();
        let markup = match c {
            '*' | '_' => true,
            '\\' => matches!(next, Some('\n' | '\r')),
            '`' => next.is_none_or(|n| n.is_whitespace() || matches!(n, '`' | '*' | '_')),
            _ => c.is_whitespace(),
        };
        if !markup {
            break;
        }
        at += c.len_utf8();
    }
    at
}

fn open_quote(
    text: &str,
    marker: usize,
    floor: usize,
    closing: Option<regex::Match<'_>>,
) -> Option<(u8, usize)> {
    quote_before(text, marker, floor)
        .filter(|&(quote, _)| closing.is_none_or(|run| !run.as_str().contains(char::from(quote))))
}

fn stretched(ends: &Ends<'_>, found: Range<usize>, quote: Option<(u8, usize)>) -> Range<usize> {
    let Some((quote, slashes)) = quote else {
        return found;
    };
    let end = ends.closing(quote, slashes, found.start);
    found.start..found.end.max(end)
}

fn follows_a_word(text: &str, at: usize) -> bool {
    text.get(..at)
        .and_then(|head| head.chars().next_back())
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
}

fn named_spans(rules: &Rules, ends: &Ends<'_>, spans: &mut Vec<Range<usize>>) {
    for (marker, is_flag) in [(&rules.name, false), (&rules.flag, true)] {
        let mut floor = 0;
        for found in marker.captures_iter(ends.text) {
            let Some(all) = found.get(0) else { continue };
            let previous = floor;
            floor = all.end();
            if is_flag && follows_a_word(ends.text, all.start()) {
                continue;
            }
            let from = skip_markup(ends.text, all.end());
            if rules.secret_flag_value.is_match(ends.rest(from)) {
                continue;
            }
            let quote = open_quote(ends.text, all.start(), previous, found.get(1));
            spans.push(stretched(ends, value(rules, ends, from), quote));
            spans.extend(with_markup(ends, all.end(), from));
        }
    }
}

fn user_spans(rules: &Rules, ends: &Ends<'_>, spans: &mut Vec<Range<usize>>) {
    let mut floor = 0;
    for found in rules.user.captures_iter(ends.text) {
        let Some(all) = found.get(0) else { continue };
        let previous = floor;
        floor = all.end();
        if follows_a_word(ends.text, all.start()) {
            continue;
        }
        let quote = open_quote(ends.text, all.start(), previous, found.get(1));
        let from = skip_markup(ends.text, all.end());
        let span = stretched(ends, value(rules, ends, from), quote);
        if ends.holds_a_colon(&span) {
            spans.push(span);
        }
    }
}

fn header_spans(rules: &Rules, ends: &Ends<'_>, spans: &mut Vec<Range<usize>>) {
    let mut floor = 0;
    for found in rules.header.captures_iter(ends.text) {
        let Some(all) = found.get(0) else { continue };
        let previous = floor;
        floor = all.end();
        let quote = open_quote(ends.text, all.start(), previous, found.get(1));
        let from = skip_markup(ends.text, all.end());
        let span = if let Some(inside) = quoted(rules, ends, from) {
            let scheme = rules.scheme.find(ends.rest(inside.start));
            let word = ends.text.get(inside.clone()).unwrap_or_default();
            let backticks = ends.rest(from).starts_with('`');
            if ends.unquoted(inside.start) >= inside.end
                && (backticks || rules.lone_scheme.is_match(word))
            {
                let next = skip_markup(ends.text, ends.unquoted(inside.end));
                spans.push(value(rules, ends, next));
            }
            let start = inside.start + scheme.map_or(0, |s| s.end());
            stretched(ends, start..inside.end, quote)
        } else if let Some(scheme) = rules.scheme.find(ends.rest(from)) {
            stretched(ends, value(rules, ends, from + scheme.end()), quote)
        } else {
            let first = ends.unquoted(from);
            let tail = ends.rest(first);
            let second = first + tail.len() - tail.trim_start().len();
            stretched(ends, from..ends.unquoted(second), quote)
        };
        spans.push(span);
    }
    for found in rules.bearer.find_iter(ends.text) {
        spans.push(value(rules, ends, skip_markup(ends.text, found.end())));
    }
}

fn shaped_spans(rules: &Rules, text: &str, spans: &mut Vec<Range<usize>>) {
    for found in rules.address.captures_iter(text) {
        spans.extend(found.get(1).map(|userinfo| userinfo.range()));
    }
    spans.extend(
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
    spans.extend(rules.jwt.find_iter(text).map(|m| m.range()));
    for found in rules.slack.captures_iter(text) {
        spans.extend(found.get(1).map(|path| path.range()));
    }
    spans.extend(
        rules
            .run
            .find_iter(text)
            .filter(|m| {
                let run = m.as_str();
                run.chars().any(|c| c.is_ascii_uppercase())
                    && run.chars().any(|c| c.is_ascii_lowercase())
                    && run.chars().any(|c| c.is_ascii_digit())
            })
            .map(|m| m.range()),
    );
    let ends: Vec<Range<usize>> = rules.key_end.find_iter(text).map(|m| m.range()).collect();
    for begin in rules.key_begin.find_iter(text) {
        let next = ends.partition_point(|end| end.start < begin.end());
        let end = ends.get(next).map_or(text.len(), |end| end.end);
        spans.push(begin.start()..end);
    }
}

/// The masked form of a message, with each run of white space turned into one space.
pub(crate) fn mask(text: &str) -> anyhow::Result<String> {
    let rules = RULES
        .as_ref()
        .map_err(|_| anyhow!("the credential mask is not available"))?;
    let ends = Ends::of(text);
    let mut spans = Vec::new();
    named_spans(rules, &ends, &mut spans);
    user_spans(rules, &ends, &mut spans);
    header_spans(rules, &ends, &mut spans);
    shaped_spans(rules, text, &mut spans);
    for shared in crate::ctl::redact::shape_value_spans(text) {
        let Some(found) = text.get(shared.clone()) else {
            continue;
        };
        let value = found.trim_start_matches(SEPARATORS);
        // Emphasis that closes around a name is not a value: the own rules take the word after it.
        if !value.chars().all(is_markup) {
            spans.push(shared.end - value.len()..shared.end);
        }
    }
    spans.retain(|span| span.start < span.end);
    spans.sort_by_key(|span| span.start);

    let mut merged: Vec<Range<usize>> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.start <= last.end => last.end = last.end.max(span.end),
            _ => merged.push(span),
        }
    }
    let lost = || anyhow!("the credential mask lost its place");
    let mut masked = String::with_capacity(text.len());
    let mut at = 0;
    for span in merged {
        masked.push_str(text.get(at..span.start).ok_or_else(lost)?);
        masked.push_str(MASK);
        at = span.end;
    }
    masked.push_str(text.get(at..).ok_or_else(lost)?);
    Ok(masked.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
#[path = "transcript_mask_tests.rs"]
mod tests;
