//! The built-in texts. `data/content.pack` (made by the `content` tool) is embedded in the app and
//! unpacked a file at a time.
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    any::Any,
    collections::{BTreeMap, HashMap},
    io::Read,
    sync::{Arc, LazyLock, Mutex},
};

static PACK: &[u8] = include_bytes!("../data/content.pack");

static INDEX: LazyLock<(HashMap<String, (usize, usize, usize)>, &[u8])> = LazyLock::new(|| {
    let (length, rest) = PACK.split_first_chunk::<4>().expect("content.pack is empty");
    let (index, body) = rest.split_at(u32::from_le_bytes(*length) as usize);
    (serde_json::from_slice(index).expect("content.pack has a bad index"), body)
});

#[derive(Deserialize)]
pub struct Book {
    pub id: String,
    pub name: String,
    pub chapters: u32,
}

#[derive(Deserialize)]
pub struct Commentary {
    pub id: String,
    pub group: String,
    pub title: String,
    pub licence: String,
    pub books: Vec<String>,
}

#[derive(Deserialize)]
pub struct Work {
    pub id: String,
    pub group: String,
    pub title: String,
    pub author: String,
    pub year: String,
    pub licence: String,
    /// How many references a confession gives; `None` for other works.
    pub cites: Option<u32>,
}

#[derive(Deserialize)]
pub struct Manifest {
    pub books: Vec<Book>,
    pub commentaries: Vec<Commentary>,
    pub library: Vec<Work>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Kind {
    #[serde(rename = "p")]
    Prose,
    #[serde(rename = "q")]
    Poetry,
    #[serde(rename = "h")]
    Heading,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Paragraph {
    #[serde(rename = "k")]
    pub kind: Kind,
    #[serde(rename = "l")]
    pub level: u32,
    /// Runs of text, each with its verse. A verse can have runs in several paragraphs.
    #[serde(rename = "r")]
    pub runs: Vec<(u32, String)>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Chapter {
    #[serde(rename = "p")]
    pub paragraphs: Vec<Paragraph>,
    #[serde(rename = "n")]
    pub notes: Vec<(u32, String)>,
}

impl Chapter {
    /// The verses in the order they appear, with their text.
    pub fn verses(&self) -> Vec<(u32, String)> {
        let mut verses: Vec<(u32, String)> = Vec::new();
        let mut places: HashMap<u32, usize> = HashMap::new();
        for (verse, text) in self.paragraphs.iter().filter(|p| p.kind != Kind::Heading).flat_map(|p| &p.runs) {
            match places.get(verse) {
                Some(&i) => {
                    verses[i].1.push(' ');
                    verses[i].1.push_str(text);
                }
                None => {
                    places.insert(*verse, verses.len());
                    verses.push((*verse, text.clone()));
                }
            }
        }
        verses
    }

    pub fn verse_text(&self, verse: u32) -> String {
        self.verses().into_iter().find(|(v, _)| *v == verse).map(|(_, text)| text).unwrap_or_default()
    }
}

pub type Chapters = BTreeMap<u32, Chapter>;

#[derive(Deserialize)]
pub struct CommentaryChapter {
    #[serde(rename = "i")]
    pub intro: String,
    /// A note covers its verse up to the next note.
    #[serde(rename = "v")]
    pub notes: Vec<(u32, String)>,
}

#[derive(Deserialize)]
pub struct CommentaryBook {
    #[serde(rename = "i")]
    pub intro: String,
    #[serde(rename = "c")]
    pub chapters: BTreeMap<u32, CommentaryChapter>,
}

#[derive(Deserialize)]
pub struct Section {
    pub title: String,
    pub group: Option<String>,
    pub text: String,
    /// Lettering, by where it starts and ends in the text: 1 for red, 2 for italic and 4 for bold, added together.
    #[serde(default)]
    pub marks: Vec<(usize, usize, u8)>,
    #[serde(default)]
    pub notes: Vec<String>,
    /// The Bible chapter it comments on.
    #[serde(rename = "ref")]
    pub passage: Option<(String, u32)>,
}

#[derive(Deserialize)]
pub struct LibraryBook {
    #[serde(rename = "notesTitle")]
    pub notes_title: Option<String>,
    pub sections: Vec<Section>,
}

/// Where a confession cites a verse: work, section, label, paragraph, text to mark.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Citation(pub String, pub usize, pub String, pub usize, pub String);

pub type Citations = BTreeMap<u32, BTreeMap<u32, Vec<Citation>>>;

type Cache = Mutex<HashMap<String, Arc<dyn Any + Send + Sync>>>;
static CACHE: LazyLock<Cache> = LazyLock::new(Cache::default);

pub fn unpack(path: &str) -> Vec<u8> {
    let (index, body) = &*INDEX;
    let (start, length, size) = *index.get(path).unwrap_or_else(|| panic!("content.pack has no {path}"));
    let mut bytes = Vec::with_capacity(size);
    brotli_decompressor::Decompressor::new(&body[start..start + length], 1 << 16)
        .read_to_end(&mut bytes)
        .unwrap_or_else(|e| panic!("{path}: {e}"));
    bytes
}

/// One file of the pack, parsed and kept.
fn load<T: DeserializeOwned + Send + Sync + 'static>(path: &str) -> Arc<T> {
    if let Some(found) = CACHE.lock().expect("cache").get(path) {
        return found.clone().downcast().expect("one type for each path");
    }
    let value: T = serde_json::from_slice(&unpack(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let value = Arc::new(value);
    CACHE.lock().expect("cache").insert(path.to_owned(), value.clone());
    value
}

pub static MANIFEST: LazyLock<Manifest> =
    LazyLock::new(|| serde_json::from_slice(&unpack("manifest")).expect("manifest"));

pub fn books() -> &'static [Book] {
    &MANIFEST.books
}

pub fn book(id: &str) -> &'static Book {
    books().iter().find(|b| b.id == id).unwrap_or(&books()[0])
}

pub fn is_book(id: &str) -> bool {
    books().iter().any(|b| b.id == id)
}

pub fn commentary(id: &str) -> Option<&'static Commentary> {
    MANIFEST.commentaries.iter().find(|c| c.id == id)
}

pub fn work(id: &str) -> Option<&'static Work> {
    MANIFEST.library.iter().find(|w| w.id == id)
}

/// `folder` is "kjv" or "bible" (the WEB).
pub fn bible(folder: &str, book: &str) -> Arc<Chapters> {
    load(&format!("{folder}/{book}"))
}

pub fn notes(commentary: &str, book: &str) -> Arc<CommentaryBook> {
    load(&format!("comm/{commentary}/{book}"))
}

pub fn library_book(work: &str) -> Arc<LibraryBook> {
    load(&format!("books/{work}"))
}

pub fn citations(book: &str) -> Arc<Citations> {
    load(&format!("cited/{book}"))
}

/// "John 3:16"; leave out the verse with 0.
pub fn ref_name(id: &str, chapter: u32, verse: u32) -> String {
    let name = &book(id).name;
    if verse > 0 { format!("{name} {chapter}:{verse}") } else { format!("{name} {chapter}") }
}

/// Items by group, in the order the groups first appear.
pub fn by_group<T>(items: impl Iterator<Item = T>, group: impl Fn(&T) -> &str) -> Vec<(String, Vec<T>)> {
    let mut groups: Vec<(String, Vec<T>)> = Vec::new();
    for item in items {
        match groups.iter().position(|(name, _)| name == group(&item)) {
            Some(i) => groups[i].1.push(item),
            None => groups.push((group(&item).to_owned(), vec![item])),
        }
    }
    groups
}

/// Blank lines, however many, separate paragraphs.
pub fn paragraphs(text: &str) -> impl Iterator<Item = &str> {
    static GAP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new("\n\n+").expect("gap"));
    GAP.split(text)
}
