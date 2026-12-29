//! Bible references: typed in the search box, in prose, and in the Treasury of Scripture Knowledge.
use crate::library::{book, books};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ref {
    pub book: &'static str,
    pub chapter: u32,
    /// 0 for the whole chapter.
    pub verse: u32,
}

/// A stretch of text, linked if it is a reference.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    pub to: Option<Ref>,
}

fn plain(text: &str) -> Piece {
    Piece { text: text.to_owned(), to: None }
}

const ALIASES: [(&str, &str); 30] = [
    ("gen", "GEN"), ("exod", "EXO"), ("ex", "EXO"), ("deut", "DEU"), ("dt", "DEU"), ("ps", "PSA"), ("psalm", "PSA"),
    ("psa", "PSA"), ("prov", "PRO"), ("eccles", "ECC"), ("song", "SNG"), ("songofsongs", "SNG"), ("isa", "ISA"),
    ("ezek", "EZK"), ("mt", "MAT"), ("matt", "MAT"), ("mk", "MRK"), ("mark", "MRK"), ("lk", "LUK"), ("jn", "JHN"),
    ("john", "JHN"), ("phil", "PHP"), ("philem", "PHM"), ("jas", "JAS"), ("rev", "REV"), ("1jn", "1JN"),
    ("2jn", "2JN"), ("3jn", "3JN"), ("judg", "JDG"), ("revelations", "REV"),
];

fn squash(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

fn find_book(name: &str) -> Option<&'static str> {
    static NAMES: LazyLock<Vec<(String, String)>> =
        LazyLock::new(|| books().iter().map(|b| (squash(&b.id), squash(&b.name))).collect());
    let key = squash(name);
    if key.is_empty() {
        return None;
    }
    if let Some((_, id)) = ALIASES.iter().find(|(alias, _)| *alias == key) {
        return Some(id);
    }
    let by_id = NAMES.iter().position(|(id, _)| *id == key);
    let by_name = || if key.len() >= 2 { NAMES.iter().position(|(_, name)| name.starts_with(&key)) } else { None };
    by_id.or_else(by_name).map(|i| books()[i].id.as_str())
}

/// "John 3:16", "John 3v16", "jn 3 16", "1st John 1:9". Of a range or list, "Ps 23:1-3", the first verse.
pub fn parse(text: &str) -> Option<Ref> {
    static ORDINALS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
        [r"1st|first|i", r"2nd|second|ii", r"3rd|third|iii"]
            .map(|names| Regex::new(&format!(r"^(?i:{names})\s+([A-Za-z])")).expect("ordinal"))
    });
    static REF: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^((?:[1-3]\s*)?[A-Za-z][A-Za-z .]*?)\.?\s*([0-9]+)(?:(?:\s*[:.v]\s*|\s+)([0-9]+))?",
            r"(?:\s*[-‐–—,]\s*[0-9]+(?:\s*[:.v]\s*[0-9]+)?)*$"
        ))
        .expect("reference")
    });
    let mut text = text.trim().to_owned();
    for (i, ordinal) in ORDINALS.iter().enumerate() {
        text = ordinal.replace(&text, format!("{} $1", i + 1)).into_owned();
    }
    let m = REF.captures(&text)?;
    let id = find_book(&m[1])?;
    let first: u32 = m[2].parse().ok()?;
    let second = m.get(3).map(|v| v.as_str().parse::<u32>()).transpose().ok()?;
    let chapters = book(id).chapters;
    // One-chapter books are cited by verse alone, e.g. "Jude 3".
    if chapters == 1 && second.is_none() {
        return Some(Ref { book: id, chapter: 1, verse: first });
    }
    (1..=chapters).contains(&first).then(|| Ref { book: id, chapter: first, verse: second.unwrap_or(0) })
}

/// Turn "Rom 3:23" inside prose into links, and "5:12" too in "Rom 3:23; 5:12".
pub fn linkify(text: &str) -> Vec<Piece> {
    static REF: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?-u:\b)((?:[1-3]\s)?[A-Z][a-z]+\.?)\s([0-9]{1,3}):([0-9]{1,3})").expect("link")
    });
    let mut out = Vec::new();
    let (mut last, mut at) = (0, 0);
    while let Some(m) = REF.captures_at(text, at) {
        let whole = m.get(0).expect("whole match");
        at = whole.end();
        let name = &m[1];
        let mut found = parse(&format!("{name} {}:{}", &m[2], &m[3]));
        let (mut start, mut end) = (whole.start(), whole.end());
        while let Some(to) = found {
            if start > last {
                out.push(plain(&text[last..start]));
            }
            out.push(Piece { text: text[start..end].to_owned(), to: Some(to) });
            last = end;
            at = end;
            let Some(gap) = continuation(&text[end..]) else { break };
            start = end + gap.0;
            end += gap.1;
            found = parse(&format!("{name} {}", &text[start..end]));
        }
    }
    if last < text.len() || out.is_empty() {
        out.push(plain(&text[last..]));
    }
    out
}

/// In "-24, 26; 5:12 …" the place of "5:12", which carries on from the reference before.
fn continuation(rest: &str) -> Option<(usize, usize)> {
    let b = rest.as_bytes();
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = 0;
    loop {
        // "-24" or ", 26", but not ", 5:12"
        let dash = if rest[i..].starts_with('–') { '–'.len_utf8() } else { usize::from(b.get(i) == Some(&b'-')) };
        let from = if dash > 0 {
            i + dash
        } else if b.get(i) == Some(&b',') {
            i + 1 + rest[i + 1..].chars().next().filter(|c| c.is_whitespace()).map_or(0, char::len_utf8)
        } else {
            break;
        };
        let n = digits(from);
        if n == 0 || b.get(from + n) == Some(&b':') {
            break;
        }
        i = from + n;
    }
    if !matches!(b.get(i), Some(b';' | b',')) {
        return None;
    }
    let start = i + 1 + rest[i + 1..].chars().next().filter(|c| c.is_whitespace())?.len_utf8();
    let chapter = digits(start);
    if !(1..=3).contains(&chapter) || b.get(start + chapter) != Some(&b':') {
        return None;
    }
    let verse = digits(start + chapter + 1);
    (1..=3).contains(&verse).then_some((start, start + chapter + 1 + verse))
}

/// The Treasury abbreviates books its own way (`Jud` is Judges), and lets later references in a line
/// inherit the book: "Pr 8:22-24; 16:4; Mr 13:19".
const TSK_BOOKS: &str = "Ge Ex Le Nu De Jos Jud Ru 1Sa 2Sa 1Ki 2Ki 1Ch 2Ch Ezr Ne Es Job Ps Pr Ec So Isa Jer La Eze \
    Da Ho Joe Am Ob Jon Mic Na Hab Zep Hag Zec Mal Mt Mr Lu Joh Ac Ro 1Co 2Co Ga Eph Php Col 1Th 2Th 1Ti 2Ti Tit Phm \
    Heb Jas 1Pe 2Pe 1Jo 2Jo 3Jo Jude Re";

fn tsk_book(abbreviation: &str) -> Option<&'static str> {
    let abbreviation = if abbreviation == "Mk" { "Mr" } else { abbreviation };
    TSK_BOOKS.split_whitespace().position(|b| b == abbreviation).map(|i| books()[i].id.as_str())
}

pub fn tsk_line(line: &str, here: &'static str, chapter: u32) -> Vec<Piece> {
    static SEGMENT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(\s*)((?:[1-3])?[A-Z][a-z]+ )?([0-9]+)(?::([0-9]+))?([-,0-9:]*)(\s*)$").expect("segment")
    });
    static LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\*marg:)?\s*$").expect("label"));
    let parts: Vec<&str> = line.split(';').collect();
    let segments: Vec<_> = parts.iter().map(|p| SEGMENT.captures(p)).collect();
    // Margin labels and trailing separators may sit among the references; prose may not.
    let all_refs = segments.iter().zip(&parts).all(|(m, part)| match m {
        Some(m) => m.get(2).is_none_or(|b| tsk_book(b.as_str().trim()).is_some()),
        None => LABEL.is_match(part),
    });
    if !all_refs {
        return vec![plain(line)];
    }
    let mut out = Vec::new();
    let mut current = here;
    let text = |out: &mut Vec<Piece>, s: &str| {
        if !s.is_empty() {
            out.push(plain(s));
        }
    };
    for (i, (m, part)) in segments.iter().zip(&parts).enumerate() {
        if i > 0 {
            text(&mut out, ";");
        }
        let Some(m) = m else {
            text(&mut out, part);
            continue;
        };
        let group = |i: usize| m.get(i).map_or("", |g| g.as_str());
        if let Some(named) = tsk_book(group(2).trim()) {
            current = named;
        }
        let first = group(3).parse().unwrap_or(0);
        let second = group(4).parse().unwrap_or(0);
        let has_second = m.get(4).is_some();
        // A bare number is a verse: of this chapter, or of a one-chapter book.
        let to = Ref {
            book: current,
            chapter: if has_second { first } else if current == here { chapter } else { 1 },
            verse: if has_second { second } else { first },
        };
        let label =
            format!("{}{}{}{}{}", group(2), group(3), if has_second { ":" } else { "" }, group(4), group(5));
        text(&mut out, group(1));
        let valid = (1..=book(current).chapters).contains(&to.chapter);
        out.push(Piece { text: label, to: valid.then_some(to) });
        text(&mut out, group(6));
    }
    out
}
