//! Fingerprints taken from the earlier JavaScript version: this one must find the same links, search
//! results and paragraphs. Each is [count, FNV-1a hash].
use serde::Deserialize;
use std::collections::BTreeMap;
use study_bible::{library, refs, search, translations};

type Prints = BTreeMap<String, (usize, u32)>;

#[derive(Deserialize)]
struct Golden {
    links: Prints,
    parse: BTreeMap<String, Option<String>>,
    search: Prints,
}

fn golden() -> Golden {
    serde_json::from_str(include_str!("same_as_before.json")).expect("same_as_before.json")
}

struct Hash(u32);

impl Hash {
    fn new() -> Self {
        Self(0x811c9dc5)
    }
    fn add(&mut self, text: &str) {
        for b in text.bytes() {
            self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x01000193);
        }
    }
}

fn compare(name: &str, expected: &Prints, found: impl Fn(&str) -> (usize, u32)) {
    let wrong: Vec<String> = expected
        .iter()
        .map(|(key, want)| (key, want, found(key)))
        .filter(|(_, want, got)| *want != got)
        .map(|(key, want, got)| format!("{key}: expected {want:?}, got {got:?}"))
        .collect();
    assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
}

fn add_pieces(hash: &mut Hash, count: &mut usize, pieces: Vec<refs::Piece>) {
    for piece in pieces {
        match piece.to {
            Some(to) => {
                *count += 1;
                hash.add(&format!("[{}>{}.{}.{}]", piece.text, to.book, to.chapter, to.verse));
            }
            None => hash.add(&piece.text),
        }
    }
}

fn add_prose(hash: &mut Hash, count: &mut usize, text: &str) {
    for paragraph in library::paragraphs(text) {
        add_pieces(hash, count, refs::linkify(paragraph));
        hash.add("\n");
    }
}

#[test]
fn links() {
    compare("links", &golden().links, |id| {
        let (mut hash, mut count) = (Hash::new(), 0);
        if let Some(work) = id.strip_prefix("book:") {
            for section in &library::library_book(work).sections {
                add_prose(&mut hash, &mut count, &section.text);
                section.notes.iter().for_each(|n| add_prose(&mut hash, &mut count, n));
            }
            return (count, hash.0);
        }
        for book in &library::commentary(id).expect("commentary").books {
            let data = library::notes(id, book);
            let here = library::book(book).id.as_str();
            add_prose(&mut hash, &mut count, &data.intro);
            for (&number, chapter) in &data.chapters {
                add_prose(&mut hash, &mut count, &chapter.intro);
                for (_, text) in &chapter.notes {
                    if id != "tsk" {
                        add_prose(&mut hash, &mut count, text);
                        continue;
                    }
                    for line in text.split('\n') {
                        add_pieces(&mut hash, &mut count, refs::tsk_line(line, here, number));
                        hash.add("\n");
                    }
                }
            }
        }
        (count, hash.0)
    });
}

#[test]
fn typed_references() {
    for (query, expected) in golden().parse {
        let found = refs::parse(&query).map(|r| format!("{}.{}.{}", r.book, r.chapter, r.verse));
        assert_eq!(found, expected, "{query}");
    }
}

#[test]
fn searches() {
    compare("searches", &golden().search, |key| {
        let mut parts = key.split('|');
        let mut part = || parts.next().expect("query|scope|version");
        let results = search::run(part(), part(), part());
        let mut hash = Hash::new();
        for hit in results.groups.iter().flat_map(|(_, hits)| hits) {
            hash.add(&format!("{} {}\n", hit.title, hit.text));
        }
        (results.total, hash.0)
    });
}

/// Set XML_PRINTS to a file of fingerprints and XML_FOLDER to the translations they came from.
#[test]
fn xml_translations() {
    let (Ok(prints), Ok(folder)) = (std::env::var("XML_PRINTS"), std::env::var("XML_FOLDER")) else { return };
    let prints: Prints = serde_json::from_slice(&std::fs::read(prints).expect("prints")).expect("prints");
    compare("translations", &prints, |file| {
        let text = std::fs::read_to_string(format!("{folder}/{file}")).expect("translation");
        let translation = translations::parse(&text).expect("a Bible");
        let (mut hash, mut count) = (Hash::new(), 0);
        hash.add(&translation.notice);
        for book in library::books() {
            for (n, chapter) in translation.book(&book.id).iter() {
                for p in &chapter.paragraphs {
                    let kind = match p.kind {
                        library::Kind::Prose => 'p',
                        library::Kind::Poetry => 'q',
                        library::Kind::Heading => 'h',
                    };
                    hash.add(&format!("{}{n}{kind}{}", book.id, p.level));
                    for (verse, text) in &p.runs {
                        hash.add(&format!("{verse}:{text}"));
                        count += 1;
                    }
                }
            }
        }
        (count, hash.0)
    });
}
