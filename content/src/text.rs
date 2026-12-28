//! Small helpers shared by the converters.
use fancy_regex::{Captures, Regex, RegexBuilder};

pub fn re(pattern: &str) -> Regex {
    // The default limit is too low for lazy matches over a whole book.
    RegexBuilder::new(pattern).backtrack_limit(100_000_000).build().unwrap_or_else(|e| panic!("{pattern}: {e}"))
}

pub fn find<'t>(re: &Regex, text: &'t str) -> Option<Captures<'t>> {
    re.captures(text).expect("regex")
}

pub fn find_all<'t>(re: &Regex, text: &'t str) -> Vec<Captures<'t>> {
    re.captures_iter(text).map(|c| c.expect("regex")).collect()
}

pub fn is_match(re: &Regex, text: &str) -> bool {
    re.is_match(text).expect("regex")
}

pub fn sub(re: &Regex, text: &str, with: &str) -> String {
    re.replace_all(text, with).into_owned()
}

/// Group `i`, or "" if it took no part in the match.
pub fn group<'t>(m: &Captures<'t>, i: usize) -> &'t str {
    m.get(i).map_or("", |g| g.as_str())
}

pub fn split<'t>(re: &Regex, text: &'t str) -> Vec<&'t str> {
    let mut parts = Vec::new();
    let mut last = 0;
    for m in find_all(re, text) {
        let whole = m.get(0).expect("whole match");
        parts.push(&text[last..whole.start()]);
        last = whole.end();
    }
    parts.push(&text[last..]);
    parts
}

pub fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Undo hard wrapping: blank lines separate paragraphs.
pub fn reflow(block: &str) -> String {
    let parts = split(&re(r"\n\s*\n"), block);
    parts.into_iter().map(words).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
}

pub fn roman(s: &str) -> u32 {
    let values: Vec<i32> = s
        .chars()
        .map(|c| match c.to_ascii_uppercase() {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            _ => panic!("not a Roman numeral: {s}"),
        })
        .collect();
    let total: i32 =
        values.iter().enumerate().map(|(i, v)| if values.get(i + 1).is_some_and(|n| n > v) { -v } else { *v }).sum();
    total as u32
}

pub fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

pub fn title_case(s: &str) -> String {
    const SMALL: [&str; 17] = [
        "a", "an", "and", "as", "at", "be", "by", "for", "from", "in", "is", "it", "of", "on", "or", "the", "to",
    ];
    let lower = s.to_lowercase();
    lower
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| if i > 0 && (SMALL.contains(&w) || w == "with") { w.to_owned() } else { capital(w) })
        .collect::<Vec<_>>()
        .join(" ")
}
