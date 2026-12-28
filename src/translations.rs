//! The reader's own translations: XML files kept on this device, never part of the app.
use crate::{
    library::{self, Chapter, Chapters, Kind, Paragraph},
    store,
};
use regex::Regex;
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex},
};

/// The versions built in: id, label, folder in the pack, notice.
pub const BUILT_IN: [(&str, &str, &str, &str); 2] = [
    ("kjv", "KJV", "kjv", "King James Version."),
    ("web", "WEB British", "bible", "World English Bible, British Edition. Public domain."),
];

pub struct Translation {
    pub notice: String,
    books: HashMap<&'static str, Arc<Chapters>>,
}

impl Translation {
    pub fn book(&self, code: &str) -> Arc<Chapters> {
        self.books.get(code).cloned().unwrap_or_default()
    }
}

static OPENED: LazyLock<Mutex<HashMap<String, Arc<Translation>>>> = LazyLock::new(Mutex::default);

pub fn folder() -> PathBuf {
    store::folder().join("translations")
}

/// A plain XML file name inside the folder; anything that could leave it is refused.
fn file(name: &str) -> io::Result<PathBuf> {
    if name.starts_with('.') || name.contains(['/', '\\']) || !name.to_lowercase().ends_with(".xml") {
        return Err(io::Error::other(format!("not a translation file name: {name}")));
    }
    let folder = folder();
    fs::create_dir_all(&folder)?;
    Ok(folder.join(name))
}

pub fn list() -> Vec<String> {
    let entries = fs::read_dir(folder()).into_iter().flatten().flatten();
    let mut names: Vec<String> =
        entries.filter_map(|e| e.file_name().into_string().ok()).filter(|name| file(name).is_ok()).collect();
    names.sort();
    names
}

pub fn save(name: &str, text: &str) -> io::Result<()> {
    fs::write(file(name)?, text)?;
    forget();
    Ok(())
}

pub fn remove(name: &str) -> io::Result<()> {
    fs::remove_file(file(name)?)?;
    forget();
    Ok(())
}

/// Read the files afresh next time.
pub fn forget() {
    OPENED.lock().expect("translations").clear();
}

/// "EnglishNIVBible.xml" is shown as "NIV".
pub fn label(version: &str) -> String {
    static EXTENSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.xml$").expect("extension"));
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^english[ _-]*").expect("before"));
    static AFTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[ _-]*bible$").expect("after"));
    if let Some(built_in) = BUILT_IN.iter().find(|b| b.0 == version) {
        return built_in.1.to_owned();
    }
    let name = EXTENSION.replace(version, "");
    let name = BEFORE.replace(&name, "");
    let name = AFTER.replace(&name, "");
    if name.is_empty() { version.to_owned() } else { name.into_owned() }
}

/// `<bible><testament><book number><chapter number><verse number>`. Books are numbered 1–66.
pub fn parse(text: &str) -> Option<Translation> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^(?:[A-Z0-9 ,;:?'’"“”()-]{6,}(?:\.["”]?|\?["”])\s*)+"#).expect("title")
    });
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text.trim_start_matches('\u{feff}'), options).ok()?;
    let root = doc.root_element();
    let notice = ["status", "translation"].iter().find_map(|a| root.attribute(*a).filter(|v| !v.is_empty()));
    let number = |node: &roxmltree::Node| node.attribute("number").and_then(|n| n.trim().parse::<u32>().ok());
    let mut books: HashMap<&'static str, Chapters> = HashMap::new();
    for book in doc.descendants().filter(|n| n.has_tag_name("book")) {
        let Some(code) = number(&book).and_then(|n| library::books().get((n as usize).checked_sub(1)?)) else {
            continue;
        };
        for node in book.descendants().filter(|n| n.has_tag_name("chapter")) {
            // No paragraphs of its own; `lay_out` borrows the WEB's.
            let mut heading = None;
            let mut runs = Vec::new();
            for verse_node in node.descendants().filter(|n| n.has_tag_name("verse")) {
                let verse = number(&verse_node).unwrap_or(0);
                let body: String = verse_node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
                let mut body = body.trim();
                // Empty or "***" stands for a verse the translation leaves out.
                if verse == 0 || body.is_empty() || body == "***" {
                    continue;
                }
                // Some files run psalm titles into verse 1 in capitals.
                if code.id == "PSA" && verse == 1 && let Some(title) = TITLE.find(body) {
                    heading = Some(title.as_str().trim().to_owned());
                    body = &body[title.end()..];
                }
                runs.push((verse, body.to_owned()));
            }
            let mut paragraphs = Vec::new();
            paragraphs.extend(heading.map(|h| Paragraph { kind: Kind::Heading, level: 0, runs: vec![(0, h)] }));
            paragraphs.push(Paragraph { kind: Kind::Prose, level: 0, runs });
            let Some(chapter) = number(&node) else { continue };
            books.entry(&code.id).or_default().insert(chapter, Chapter { paragraphs, notes: Vec::new() });
        }
    }
    if books.is_empty() {
        return None;
    }
    let books = books.into_iter().map(|(code, chapters)| (code, Arc::new(lay_out_book(code, chapters)))).collect();
    Some(Translation { notice: notice.unwrap_or_default().to_owned(), books })
}

fn lay_out_book(code: &str, chapters: Chapters) -> Chapters {
    let guide = library::bible("bible", code);
    chapters.into_iter().map(|(n, chapter)| (n, lay_out(chapter, guide.get(&n)))).collect()
}

/// Break a verse-only chapter into paragraphs and poetry lines where the WEB does.
fn lay_out(chapter: Chapter, guide: Option<&Chapter>) -> Chapter {
    let mut starts: BTreeMap<u32, (Kind, u32)> = BTreeMap::new();
    for para in guide.into_iter().flat_map(|g| &g.paragraphs).filter(|p| p.kind != Kind::Heading) {
        for (i, (verse, _)) in para.runs.iter().enumerate() {
            if i == 0 || para.kind == Kind::Poetry {
                starts.entry(*verse).or_insert((para.kind, para.level));
            }
        }
    }
    let mut out = Vec::new();
    for para in chapter.paragraphs {
        if para.kind == Kind::Heading {
            out.push(para);
            continue;
        }
        for (i, run) in para.runs.into_iter().enumerate() {
            let start = starts.get(&run.0);
            if i == 0 || start.is_some() {
                let (kind, level) = start.copied().unwrap_or((Kind::Prose, 0));
                out.push(Paragraph { kind, level, runs: Vec::new() });
            }
            out.last_mut().expect("a paragraph").runs.push(run);
        }
    }
    Chapter { paragraphs: out, notes: chapter.notes }
}

fn open(name: &str) -> Arc<Translation> {
    if let Some(found) = OPENED.lock().expect("translations").get(name) {
        return found.clone();
    }
    let text = file(name).and_then(fs::read_to_string).unwrap_or_default();
    let empty = || Translation { notice: format!("{} could not be read.", label(name)), books: HashMap::new() };
    let translation = Arc::new(parse(&text).unwrap_or_else(empty));
    OPENED.lock().expect("translations").insert(name.to_owned(), translation.clone());
    translation
}

pub fn notice(version: &str) -> String {
    BUILT_IN.iter().find(|b| b.0 == version).map_or_else(|| open(version).notice.clone(), |b| b.3.to_owned())
}

pub fn bible_book(version: &str, book: &str) -> Arc<Chapters> {
    match BUILT_IN.iter().find(|b| b.0 == version) {
        Some(built_in) => library::bible(built_in.2, book),
        None => open(version).book(book),
    }
}
