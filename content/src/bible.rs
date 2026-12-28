//! The KJV and WEB, from USFM.
use crate::{CODES, Output, Verses, raw, text::*};
use fancy_regex::{Captures, Regex};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, io::Read, sync::LazyLock};

macro_rules! regexes { ($($name:ident = $pattern:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| re($pattern));)* } }

regexes! {
    FOOTNOTE = r"\\f\s+\S\s(.*?)\\f\*";
    FOOTNOTE_REF = r"\\fr\s+\S+";
    FOOTNOTE_TAG = r"\\\+?[a-z]+\d*\*?";
    CROSS_REF = r"\\x\s.*?\\x\*";
    WORD = r"\\\+?w\s+([^|\\]*)(?:\|[^\\]*)?\\\+?w\*";
    TAG = r"\\\+?[a-z]+\d*(\*|\s)";
    SPACES = r"[ \t]+";
    LINE = r"^\\([a-z]+)(\d*)\s?(.*)";
    VERSE = r"^(\d+)\S*\s?(.*)";
}

struct Paragraph {
    kind: &'static str,
    level: u32,
    runs: Vec<(u32, String)>,
}

#[derive(Default)]
struct Chapter {
    paragraphs: Vec<Paragraph>,
    notes: Vec<(u32, String)>,
}

fn clean_inline(s: &str, notes: &mut Vec<(u32, String)>, verse: u32) -> String {
    let s = FOOTNOTE.replace_all(s, |m: &Captures| {
        let body = sub(&FOOTNOTE_REF, &m[1], "");
        notes.push((verse, words(&sub(&FOOTNOTE_TAG, &body, ""))));
        String::new()
    });
    let s = sub(&CROSS_REF, &s, "");
    let s = sub(&WORD, &s, "$1");
    let s = sub(&TAG, &s, "");
    sub(&SPACES, &s, " ")
}

/// Add text to the open paragraph, starting one if there is none.
fn add(chapter: &mut Chapter, open: &mut bool, style: (&'static str, u32), verse: u32, s: &str) {
    let s = clean_inline(s, &mut chapter.notes, verse);
    let s = s.trim();
    if s.is_empty() {
        return;
    }
    if !*open {
        chapter.paragraphs.push(Paragraph { kind: style.0, level: style.1, runs: Vec::new() });
        *open = true;
    }
    let runs = &mut chapter.paragraphs.last_mut().expect("open paragraph").runs;
    match runs.last_mut() {
        Some((v, text)) if *v == verse => {
            text.push(' ');
            text.push_str(s);
        }
        _ => runs.push((verse, s.to_owned())),
    }
}

fn parse_usfm(text: &str) -> (String, Value) {
    let mut name = String::new();
    let mut chapters: Vec<(String, Chapter)> = Vec::new();
    let (mut open, mut verse, mut style) = (false, 0, ("p", 0));
    // A footnote may wrap over lines; join continuation lines to their marker.
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        match lines.last_mut() {
            Some(last) if !line.starts_with('\\') => {
                last.push(' ');
                last.push_str(line);
            }
            _ => lines.push(line.to_owned()),
        }
    }
    for line in &lines {
        let Some(m) = find(&LINE, line) else { continue };
        let (tag, num, rest) = (group(&m, 1), group(&m, 2), group(&m, 3));
        if tag == "h" {
            name = rest.trim().to_owned();
            continue;
        }
        if tag == "c" {
            (verse, open, style) = (0, false, ("p", 0));
            chapters.push((rest.trim().to_owned(), Chapter::default()));
            continue;
        }
        let Some((_, chapter)) = chapters.last_mut() else { continue };
        match tag {
            "v" => {
                let vm = find(&VERSE, rest).unwrap_or_else(|| panic!("verse number: {line}"));
                verse = group(&vm, 1).parse().expect("verse number");
                add(chapter, &mut open, style, verse, group(&vm, 2));
            }
            "p" | "m" | "pi" | "mi" | "nb" | "pc" | "pmo" | "q" | "qr" | "qc" | "li" => {
                let level = num.parse().unwrap_or(u32::from(matches!(tag, "q" | "pi" | "li")));
                style = (if tag.starts_with('q') { "q" } else { "p" }, level);
                open = false;
                if !rest.trim().is_empty() {
                    add(chapter, &mut open, style, verse, rest);
                }
            }
            "s" | "ms" | "sp" | "d" | "qa" => {
                let title = clean_inline(rest, &mut chapter.notes, verse);
                if !title.trim().is_empty() {
                    chapter.paragraphs.push(Paragraph { kind: "h", level: 0, runs: vec![(0, title.trim().to_owned())] });
                }
                open = false;
            }
            "b" => open = false,
            // An inline marker at the start of a line, e.g. \wj or \w.
            _ => add(chapter, &mut open, style, verse, line),
        }
    }
    let chapters: Map<String, Value> = chapters
        .into_iter()
        .map(|(number, c)| {
            let paragraphs: Vec<Value> =
                c.paragraphs.into_iter().map(|p| json!({"k": p.kind, "l": p.level, "r": p.runs})).collect();
            (number, json!({"p": paragraphs, "n": c.notes}))
        })
        .collect();
    (name, Value::Object(chapters))
}

pub fn build(out: &mut Output, archive: &str, edition: &str, folder: &str) -> Vec<Value> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(raw(archive))).expect("read zip");
    let member = re(&format!(r"^\d+-([0-9A-Z]{{3}}){edition}\.usfm$"));
    let mut books = HashMap::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).expect("zip entry");
        let file_name = file.name().expect("file name").into_owned();
        let Some(m) = find(&member, &file_name) else { continue };
        let code = group(&m, 1);
        if !CODES.contains(&code) {
            continue;
        }
        let mut text = String::new();
        file.read_to_string(&mut text).expect("USFM is UTF-8");
        // The KJV marks its paragraphs with a pilcrow as well as with USFM.
        let (name, chapters) = parse_usfm(&text.trim_start_matches('\u{feff}').replace("¶ ", ""));
        let count = chapters.as_object().map_or(0, |c| c.len());
        out.dump(format!("{folder}/{code}"), chapters);
        books.insert(code.to_owned(), json!({"id": code, "name": name, "chapters": count}));
    }
    CODES.iter().map(|c| books.remove(*c).unwrap_or_else(|| panic!("missing book: {c}"))).collect()
}

pub fn kjv_verses(out: &Output) -> Verses {
    let mut found = Verses::new();
    for code in CODES {
        let chapters = out.0[&format!("kjv/{code}")].as_object().expect("chapters");
        let book = found.entry(code).or_default();
        for (number, chapter) in chapters {
            let runs = chapter["p"].as_array().expect("paragraphs").iter().flat_map(|p| p["r"].as_array().expect("runs"));
            let verses = runs.filter_map(|r| r[0].as_u64()).filter(|v| *v > 0).map(|v| v as u32).collect();
            book.insert(number.parse().expect("chapter number"), verses);
        }
    }
    found
}
