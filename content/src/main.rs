//! `cargo run --release -p content -- fetch` downloads the sources into content-raw/;
//! `cargo run --release -p content -- build` converts them into data/.
mod bible;
mod books;
mod commentaries;
mod confessions;
mod fetch;
mod prayer_book;
mod text;

use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

pub const CODES: [&str; 66] = [
    "GEN", "EXO", "LEV", "NUM", "DEU", "JOS", "JDG", "RUT", "1SA", "2SA", "1KI", "2KI", "1CH", "2CH", "EZR", "NEH",
    "EST", "JOB", "PSA", "PRO", "ECC", "SNG", "ISA", "JER", "LAM", "EZK", "DAN", "HOS", "JOL", "AMO", "OBA", "JON",
    "MIC", "NAM", "HAB", "ZEP", "HAG", "ZEC", "MAL", "MAT", "MRK", "LUK", "JHN", "ACT", "ROM", "1CO", "2CO", "GAL",
    "EPH", "PHP", "COL", "1TH", "2TH", "1TI", "2TI", "TIT", "PHM", "HEB", "JAS", "1PE", "2PE", "1JN", "2JN", "3JN",
    "JUD", "REV",
];

/// Book -> chapter -> the verses the KJV has in it.
pub type Verses = HashMap<&'static str, BTreeMap<u32, BTreeSet<u32>>>;

/// Everything built so far: path without ".json" -> JSON text, in the order the app's archive keeps it.
#[derive(Default)]
pub struct Output(pub BTreeMap<String, Value>);

impl Output {
    pub fn dump(&mut self, path: impl Into<String>, value: Value) {
        self.0.insert(path.into(), value);
    }
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("content/ has a parent").to_path_buf()
}

pub fn raw(name: &str) -> Vec<u8> {
    let path = root().join("content-raw").join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}. Run the fetch command first.", path.display()))
}

pub fn raw_text(name: &str) -> String {
    let text = String::from_utf8(raw(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text)
}

fn build() {
    let mut out = Output::default();
    // "bible" is the WEB, whose book names and paragraph layout the app also relies on.
    let books = bible::build(&mut out, "webbe_usfm.zip", "eng-webbe", "bible");
    bible::build(&mut out, "kjv_usfm.zip", "eng-kjv2006", "kjv");
    let (mut commentaries, mut profiles) = commentaries::build(&mut out);
    books::build_luther(&mut out);
    commentaries.push(json!({"id": "luther", "group": "Commentaries", "title": "Luther on Galatians",
        "licence": "Public domain. Tr. Theodore Graebner. Source: Project Gutenberg.", "books": ["GAL"]}));
    let verses = bible::kjv_verses(&out);
    books::build_institutes(&mut out, &verses);
    println!("Knox: {} sections", books::build_knox(&mut out));
    profiles.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
    out.dump("books/profiles", json!({"sections": profiles}));
    // The app shows the groups in the order they first appear here.
    let mut library = vec![prayer_book::build(&mut out)];
    library.extend(confessions::build(&mut out, &verses));
    library.extend([
        json!({"id": "institutes", "group": "Theology", "title": "Institutes of the Christian Religion",
            "author": "John Calvin", "year": "1559",
            "licence": "John Calvin, tr. John Allen. Public domain. Source: Project Gutenberg."}),
        json!({"id": "luther", "group": "Theology", "title": "Commentary on Galatians",
            "author": "Martin Luther", "year": "1535",
            "licence": "Tr. Theodore Graebner. Public domain. Source: Project Gutenberg."}),
        json!({"id": "knox", "group": "Church history", "title": "History of the Reformation in Scotland",
            "author": "John Knox", "year": "1559–1566",
            "licence": "John Knox, ed. Cuthbert Lennox, with the Confession and Book of Discipline. Public domain in the USA. Source: Project Gutenberg."}),
        json!({"id": "profiles", "group": "Reference", "title": "People and Places",
            "author": "Tyndale House", "year": "",
            "licence": "Tyndale Open Study Notes © Tyndale House Publishers. CC BY-SA 4.0."}),
    ]);
    let counts = (books.len(), commentaries.len(), library.len());
    out.dump("manifest", json!({"books": books, "commentaries": commentaries, "library": library}));
    let (size, packed) = write(&out);
    println!(
        "built {} Bible books, {} commentaries, {} library works, {} MB ({} MB packed)",
        counts.0,
        counts.1,
        counts.2,
        size / 1_000_000,
        packed / 1_000_000
    );
}

/// Write data/json/ (to read and compare) and data/content.pack (which the app embeds).
///
/// The pack is a little-endian u32, that many bytes of JSON index {path: [offset, length, unpacked length]},
/// then the Brotli-compressed files.
fn write(out: &Output) -> (usize, usize) {
    let data = root().join("data");
    if data.exists() {
        fs::remove_dir_all(&data).expect("clear data/");
    }
    let files: Vec<(&String, String)> = out.0.iter().map(|(path, value)| (path, value.to_string())).collect();
    for (path, text) in &files {
        let path = data.join("json").join(format!("{path}.json"));
        fs::create_dir_all(path.parent().expect("inside data/")).expect("create folder");
        fs::write(path, text).expect("write JSON");
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut packed: Vec<(usize, Vec<u8>)> = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((_, text)) = files.get(i) else { return done };
                let params = brotli::enc::BrotliEncoderParams { quality: 9, lgwin: 22, ..Default::default() };
                let mut bytes = Vec::new();
                brotli::BrotliCompress(&mut text.as_bytes(), &mut bytes, &params).expect("compress");
                done.push((i, bytes));
            }
        };
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        handles.into_iter().flat_map(|h| h.join().expect("compression thread")).collect()
    });
    packed.sort_by_key(|(i, _)| *i);
    let mut index = serde_json::Map::new();
    let mut body = Vec::new();
    for (i, bytes) in packed {
        index.insert(files[i].0.clone(), json!([body.len(), bytes.len(), files[i].1.len()]));
        body.extend(bytes);
    }
    let index = Value::Object(index).to_string();
    let mut pack = (index.len() as u32).to_le_bytes().to_vec();
    pack.extend(index.as_bytes());
    pack.extend(body);
    fs::write(data.join("content.pack"), &pack).expect("write content.pack");
    (files.iter().map(|(_, text)| text.len()).sum(), pack.len())
}

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("fetch") => fetch::run(),
        Some("build") => build(),
        _ => {
            eprintln!("usage: content fetch | build");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
