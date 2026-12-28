//! Luther, Calvin's Institutes and Knox, from Project Gutenberg.
use crate::{CODES, Output, Verses, confessions::BOOK_NAMES, raw_text, text::*};
use fancy_regex::{Captures, Regex};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

fn gutenberg_body(file: &str) -> String {
    let text = raw_text(file).replace("\r\n", "\n");
    let start = re(r"(?m)^\*\*\* START OF.*$").find(&text).expect("regex").expect("start marker").end();
    let end = re(r"(?m)^\*\*\* END OF.*$").find(&text).expect("regex").expect("end marker").start();
    text[start..end].to_owned()
}

fn at(m: &Captures) -> (usize, usize) {
    let whole = m.get(0).expect("whole match");
    (whole.start(), whole.end())
}

/// Each heading with the text from its start and from its end up to the next heading.
fn chunks<'t>(heads: &[Captures<'t>], text: &'t str) -> Vec<(&'t str, &'t str)> {
    (0..heads.len())
        .map(|i| {
            let end = heads.get(i + 1).map_or(text.len(), |next| at(next).0);
            let (from, after) = at(&heads[i]);
            (&text[from..end], &text[after..end])
        })
        .collect()
}

pub fn build_luther(out: &mut Output) {
    let body = gutenberg_body("luther-galatians.txt");
    let heads = find_all(&re(r"(?m)^CHAPTER ([1-6])\s*$"), &body);
    assert_eq!(heads.len(), 6, "Galatians should have six chapters");
    let preface = reflow(&body[body.find("PREFACE").expect("preface")..at(&heads[0]).0]);
    let mut sections = vec![json!({"title": "Preface", "text": preface})];
    let mut chapters = serde_json::Map::new();
    let verse = re(r"(?m)^  VERSE (\d+)");
    for (head, (_, chunk)) in heads.iter().zip(chunks(&heads, &body)) {
        let n: u32 = group(head, 1).parse().expect("chapter");
        sections.push(json!({"title": format!("Galatians {n}"), "text": reflow(chunk), "ref": ["GAL", n]}));
        let verses = find_all(&verse, chunk);
        let mut grouped: BTreeMap<u32, String> = BTreeMap::new();
        for (v, (text, _)) in verses.iter().zip(chunks(&verses, chunk)) {
            let entry = grouped.entry(group(v, 1).parse().expect("verse")).or_default();
            let text = reflow(text);
            if !entry.is_empty() && !text.is_empty() {
                entry.push_str("\n\n");
            }
            entry.push_str(&text);
        }
        let verses: Vec<Value> = grouped.into_iter().map(|(v, text)| json!([v, text])).collect();
        chapters.insert(n.to_string(), json!({"i": "", "v": verses}));
    }
    out.dump("comm/luther/GAL", json!({"i": preface, "c": chapters}));
    out.dump("books/luther", json!({"sections": sections}));
}

struct Chapter {
    book: u32,
    number: u32,
    title: String,
    text: String,
    notes: Vec<String>,
}

fn institutes_volume_1() -> Vec<Chapter> {
    let body = gutenberg_body("institutes-1.txt");
    let (main, notes) = body.split_once("\nFOOTNOTES\n").expect("footnotes");
    let mark = re(r"(?m)^ {1,6}(\d+) (?=\S)");
    let marks = find_all(&mark, notes);
    let footnotes: HashMap<&str, String> =
        marks.iter().zip(chunks(&marks, notes)).map(|(m, (_, text))| (group(m, 1), words(text))).collect();
    let heads = find_all(&re(r"(?m)^(?:BOOK ([IVX]+)\..*|Chapter ([IVXL]+)\. .*)$"), main);
    let used = re(r"\((\d+)\)");
    let (mut out, mut book) = (Vec::new(), 0);
    for (head, (chunk, _)) in heads.iter().zip(chunks(&heads, main)) {
        if head.get(1).is_some() {
            book = roman(group(head, 1));
            continue;
        }
        let (heading, rest) = chunk.split_once("\n\n").unwrap_or((chunk, ""));
        let heading = words(heading);
        let title = heading.split_once(". ").expect("chapter title").1.trim_end_matches('.').to_owned();
        let notes = find_all(&used, rest)
            .iter()
            .filter_map(|m| Some(format!("({}) {}", group(m, 1), footnotes.get(group(m, 1))?)))
            .collect();
        out.push(Chapter { book, number: roman(group(head, 2)), title, text: reflow(rest), notes });
    }
    out
}

fn institutes_volume_2() -> Vec<Chapter> {
    let body = gutenberg_body("institutes-2.txt");
    let main = &body[..body.find("END OF THE INSTITUTES.").expect("end of the text")];
    let note =
        re(r"(?ms)^Footnote (\d+):\n\n(.*?)(?=^Footnote \d+:|^ {20,}(?:CHAPTER|BOOK) |^ +INDEX|\z)");
    let footnotes: HashMap<&str, String> =
        find_all(&note, &body).iter().map(|m| (group(m, 1), words(group(m, 2)))).collect();
    let main = sub(&re(r"(?m)^Footnote \d+:\n\n(?:  .*\n|\n(?=  ))+"), main, "");
    let heads = find_all(&re(r"(?m)^ {20,}(?:BOOK ([IVX]+)\.|CHAPTER ([IVXL]+)\.)\s*$"), &main);
    let used = re(r"\[(\d+)\]");
    let (mut out, mut book) = (Vec::new(), 3);
    for (head, (_, chunk)) in heads.iter().zip(chunks(&heads, &main)) {
        if head.get(1).is_some() {
            book = roman(group(head, 1));
            continue;
        }
        let chunk = chunk.trim_start_matches('\n');
        let (heading, rest) = chunk.split_once("\n\n").unwrap_or((chunk, ""));
        let title = title_case(words(heading).trim_end_matches('.'));
        let notes = find_all(&used, rest)
            .iter()
            .filter_map(|m| Some(format!("[{}] {}", group(m, 1), footnotes.get(group(m, 1))?)))
            .collect();
        out.push(Chapter { book, number: roman(group(head, 2)), title, text: reflow(rest), notes });
    }
    out
}

/// The abbreviations in the Institutes' footnotes, which also cite Plato, Cicero, the Fathers and the
/// Apocrypha. One entry for each book, in order.
const OLD_BOOKS: &str = "Gen,Genesis|Exod,Ex,Exodus|Lev,Levit|Numb,Num|Deut|Josh,Joshua|Judg,Judges|Ruth|1 Sam|2 Sam|\
    1 Kings|2 Kings|1 Chron|2 Chron|Ezra|Neh|Esther|Job|Psalm,Ps|Prov|Eccles,Eccl|Cant|Isaiah,Isa,Is|Jer,Jerem,Jeremiah|\
    Lam|Ezek,Ezekiel|Dan,Daniel|Hos,Hosea|Joel|Amos|Obad|Jonah|Micah,Mic|Nah|Hab|Zeph|Hag,Haggai|Zech|Mal|Matt|Mark|\
    Luke|John|Acts|Rom|1 Cor|2 Cor|Gal|Ephes,Eph|Phil,Philip|Col|1 Thess,1 Thes|2 Thess,2 Thes|1 Tim|2 Tim|Titus,Tit|\
    Philem|Heb,Hebrews|James|1 Peter,1 Pet|2 Peter,2 Pet|1 John|2 John|3 John|Jude|Rev";
const OLD_PLACE: &str = r"([ivxlc]+)[.,:]? ?(\d+(?:(?:, ?|[-‐])\d+)*)";

struct OldRefs {
    books: HashMap<&'static str, usize>,
    reference: Regex,
    place: Regex,
    number: Regex,
}

impl OldRefs {
    fn new() -> Self {
        let books: HashMap<&str, usize> = OLD_BOOKS
            .split('|')
            .enumerate()
            .flat_map(|(i, names)| names.split(',').map(move |name| (name, i)))
            .collect();
        let mut names: Vec<&str> = books.keys().copied().collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        let reference =
            format!(r"(?<!\w)({})[.,]? {OLD_PLACE}(?:[;,.] {OLD_PLACE})*(?!\w)", names.join("|"));
        Self { books, reference: re(&reference), place: re(OLD_PLACE), number: re(r"\d+") }
    }

    /// "Ephes. ii. 12; iv. 3" -> "Ephesians 2:12; 4:3", if the KJV has every verse named.
    fn modernise(&self, text: &str, verses: &Verses) -> String {
        self.reference
            .replace_all(text, |m: &Captures| {
                let whole = &m[0];
                let book = self.books[&m[1]];
                let places: Vec<(u32, String)> = find_all(&self.place, &whole[m[1].len()..])
                    .iter()
                    .map(|p| (roman(group(p, 1)), group(p, 2).to_owned()))
                    .collect();
                let exists = places.iter().all(|(chapter, listed)| {
                    let known = verses[CODES[book]].get(chapter);
                    find_all(&self.number, listed)
                        .iter()
                        .all(|v| known.is_some_and(|k| k.contains(&group(v, 0).parse().expect("verse"))))
                });
                if !exists {
                    return whole.to_owned();
                }
                let places: Vec<String> = places.iter().map(|(c, v)| format!("{c}:{v}")).collect();
                format!("{} {}", BOOK_NAMES[book], places.join("; "))
            })
            .into_owned()
    }
}

pub fn build_institutes(out: &mut Output, verses: &Verses) {
    let old = OldRefs::new();
    let chapters: Vec<Chapter> = institutes_volume_1().into_iter().chain(institutes_volume_2()).collect();
    for (book, total) in [(1, 18), (2, 17), (3, 25), (4, 20)] {
        let numbers: Vec<u32> = chapters.iter().filter(|c| c.book == book).map(|c| c.number).collect();
        assert_eq!(numbers, (1..=total).collect::<Vec<u32>>(), "Institutes, book {book}");
    }
    let sections: Vec<Value> = chapters
        .iter()
        .map(|c| {
            let notes: Vec<String> = c.notes.iter().map(|n| old.modernise(n, verses)).collect();
            json!({"title": format!("{}.{} {}", c.book, c.number, c.title), "group": format!("Book {}", c.book),
                "text": c.text, "notes": notes})
        })
        .collect();
    out.dump("books/institutes", json!({"sections": sections}));
}

/// Split one part of Knox at its headings; footnotes are set apart.
fn knox_sections(part: &str, chunk: &str, heading: &Regex) -> Vec<Value> {
    let note = re(r"^\s+\[\d+\]");
    let marker = re(r"\[\d+\]");
    let mut sections = Vec::new();
    let (mut title, mut paras, mut notes) = (part.to_owned(), Vec::<String>::new(), Vec::<String>::new());
    let mut flush = |title: &str, paras: &mut Vec<String>, notes: &mut Vec<String>| {
        if !paras.is_empty() {
            sections.push(json!({"title": title, "group": part, "text": paras.join("\n\n"), "notes": *notes}));
            paras.clear();
            notes.clear();
        }
    };
    for block in split(&re(r"\n\s*\n"), chunk) {
        let flat = words(block).replace('_', "");
        if flat.is_empty() {
            continue;
        }
        if let Some(found) = find(heading, &flat) {
            flush(&title, &mut paras, &mut notes);
            title = sub(&marker, group(&found, 1), "").replace(".--", ", ").trim_matches([' ', '.']).to_owned();
        } else if is_match(&note, block.trim_matches('\n')) {
            notes.push(flat);
        } else {
            paras.push(flat);
        }
    }
    flush(&title, &mut paras, &mut notes);
    sections
}

pub fn build_knox(out: &mut Output) -> usize {
    let body = gutenberg_body("knox-history.txt");
    let marks = [
        ("Book First: 1422-1558", r"(?m)^BOOK FIRST\."),
        ("Book Second: 1558-1559", r"(?m)^BOOK SECOND\."),
        ("Book Third: 1559-1561", r"(?m)^BOOK THIRD\."),
        ("Book Fourth: 1561-1564", r"(?m)^BOOK FOURTH\."),
        ("Knox's Confession", r"(?m)^KNOX'S CONFESSION\.\["),
        ("The Book of Discipline", r"(?m)^THE BOOK OF DISCIPLINE\.\["),
        ("Glossary", r"(?m)^GLOSSARY$"),
        ("", r"(?m)^INDEX\.$"),
    ];
    let starts: Vec<(usize, usize)> = marks
        .iter()
        .map(|(_, pattern)| at(&find(&re(pattern), &body).unwrap_or_else(|| panic!("Knox: {pattern} not found"))))
        .collect();
    let mut sections = Vec::new();
    for (i, (part, _)) in marks[..marks.len() - 1].iter().enumerate() {
        let chunk = &body[starts[i].1..starts[i + 1].0];
        if *part == "Glossary" {
            let text = chunk.split('\n').map(words).collect::<Vec<_>>().join("\n");
            let text = sub(&re(r"\n{3,}"), &text, "\n\n");
            sections.push(
                json!({"title": "Glossary of Scots words", "group": part, "text": text.trim(), "notes": []}),
            );
            continue;
        }
        // Drop what is left of the part's own heading line.
        let chunk = chunk.split_once('\n').map_or("", |(_, rest)| rest);
        let heading = if part.starts_with("Book ") {
            r"^\[Sidenote: (.*)\]$"
        } else if *part == "Knox's Confession" {
            // Its headings read "Of God.--Cap. I."
            r"^((?:The Preface|.{3,160}--Cap\. [IVXL]+)\.)(?:\[\d+\])?$"
        } else {
            r"^((?:[IVXL]+\.|The Preface)[^.]{0,90}\.)(?:\[\d+\])?$"
        };
        sections.extend(knox_sections(part, chunk, &re(heading)));
    }
    let count = sections.len();
    out.dump("books/knox", json!({"sections": sections}));
    count
}
