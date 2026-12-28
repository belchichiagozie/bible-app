//! Matching a search query against text.
use regex::{Regex, RegexBuilder};
use std::{ops::Range, sync::LazyLock};

/// A word matches from its start, so "love" finds "loved" but "art" not "heart".
/// A phrase in quotation marks matches whole words, whatever punctuation or note numbers lie between.
#[derive(Clone)]
pub struct Term {
    body: Regex,
    phrase: bool,
}

/// What to mark: `best` is where the terms stand closest together, `all` every place worth marking.
#[derive(Default)]
pub struct Found {
    pub best: Vec<Range<usize>>,
    pub all: Vec<Range<usize>>,
}

static STARTS_WITH_LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}]").expect("letter"));

/// Translations differ over curly and straight quotation marks.
pub fn straighten(text: &str) -> String {
    text.replace(['‘', '’', 'ʼ'], "'").replace(['“', '”'], "\"")
}

pub fn parse(query: &str) -> Vec<Term> {
    static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"]+)"|([^\s"]+)"#).expect("part"));
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\p{L}\p{N}](?:\S*[\p{L}\p{N}])?").expect("word"));
    PART.captures_iter(&straighten(query))
        .filter_map(|m| {
            let phrase = m.get(1).is_some();
            let text = m.get(1).or(m.get(2))?.as_str();
            let words: Vec<String> =
                WORD.find_iter(text).map(|w| regex::escape(w.as_str()).replace('\'', "['‘’ʼ]")).collect();
            if words.is_empty() {
                return None;
            }
            let body = words.join(r"(?:[^\p{L}\p{N}]|\[[0-9]+\]|\([0-9]+\))+");
            let body = RegexBuilder::new(&body).case_insensitive(true).build().ok()?;
            Some(Term { body, phrase })
        })
        .collect()
}

impl Term {
    fn next(&self, text: &str, mut from: usize) -> Option<Range<usize>> {
        while let Some(m) = self.body.find_at(text, from) {
            let before = text[..m.start()].chars().next_back().map_or(0, char::len_utf8);
            let starts = !STARTS_WITH_LETTER.is_match(&text[m.start() - before..]) || before == 0;
            let ends = !self.phrase || !STARTS_WITH_LETTER.is_match(&text[m.end()..]);
            if starts && ends {
                return Some(m.range());
            }
            from = m.start() + text[m.start()..].chars().next().map_or(1, char::len_utf8);
        }
        None
    }
}

pub fn matches(text: &str, terms: &[Term]) -> bool {
    terms.iter().all(|t| t.next(text, 0).is_some())
}

pub fn locate(text: &str, terms: &[Term]) -> Found {
    let mut hits: Vec<(Range<usize>, usize)> = Vec::new();
    for (i, term) in terms.iter().enumerate() {
        let mut from = 0;
        while let Some(hit) = term.next(text, from) {
            from = hit.end;
            hits.push((hit, i));
        }
    }
    hits.sort_by_key(|(hit, _)| hit.start);
    let mut latest: Vec<Option<Range<usize>>> = vec![None; terms.len()];
    // Distances are in UTF-16 units rather than bytes, so that Greek does not count double.
    let (mut place, mut counted) = (0, 0);
    let mut starts: Vec<usize> = vec![0; terms.len()];
    let (mut best, mut width) = (Vec::new(), usize::MAX);
    for (hit, term) in &hits {
        place += text[counted..hit.start].encode_utf16().count();
        counted = hit.start;
        latest[*term] = Some(hit.clone());
        starts[*term] = place;
        let Some(now) = latest.iter().cloned().collect::<Option<Vec<_>>>() else { continue };
        let end = place + text[hit.clone()].encode_utf16().count();
        let span = end - starts.iter().min().copied().unwrap_or(place);
        if span < width {
            width = span;
            best = now;
        }
    }
    best.sort_by_key(|h| h.start);
    let all = if terms.len() > 1 { best.clone() } else { hits.into_iter().map(|(hit, _)| hit).collect() };
    Found { best, all }
}

/// About 180 characters around the best match.
pub fn snippet(text: &str, terms: &[Term]) -> String {
    let at = locate(text, terms).best.first().map_or(0, |h| h.start);
    let start = text[..at].char_indices().rev().nth(59).map_or(0, |(i, _)| i);
    let end = text[start..].char_indices().nth(180).map_or(text.len(), |(i, _)| start + i);
    let dots = |cut: bool| if cut { "…" } else { "" };
    format!("{}{}{}", dots(start > 0), &text[start..end], dots(end < text.len()))
}

pub fn has_quotes(query: &str) -> bool {
    query.contains(['"', '“', '”'])
}
