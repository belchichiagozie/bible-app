//! Searching the Bible, a commentary or a library work.
use crate::{
    find::{self, Term},
    library::{self, ref_name},
    translations,
};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A place within a commentary's page on a chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    BookIntro,
    ChapterIntro,
    Entry(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Verse { book: &'static str, chapter: u32, verse: u32 },
    Note { commentary: String, book: &'static str, chapter: u32, verse: u32, at: At },
    Section { work: String, section: usize },
}

pub struct Hit {
    pub title: String,
    pub text: String,
    pub target: Target,
}

pub struct Results {
    pub query: String,
    pub terms: Vec<Term>,
    /// By Bible book, or by part of a library work.
    pub groups: Vec<(String, Vec<Hit>)>,
    pub total: usize,
}

/// `scope` is "bible", a commentary or a library work.
pub fn run(query: &str, scope: &str, version: &str) -> Results {
    let terms = find::parse(query);
    let mut groups = if terms.is_empty() {
        Vec::new()
    } else if scope == "bible" {
        // Open an XML translation once, before the threads ask for it.
        translations::notice(version);
        in_parallel(library::books().len(), |i| search_bible(i, version, &terms))
    } else if let Some(commentary) = library::commentary(scope) {
        in_parallel(commentary.books.len(), |i| search_notes(commentary, i, &terms))
    } else {
        search_work(scope, &terms)
    };
    groups.retain(|(_, hits)| !hits.is_empty());
    let total = groups.iter().map(|(_, hits)| hits.len()).sum();
    Results { query: query.to_owned(), terms, groups, total }
}

/// Do `count` jobs on several threads and return their results in order.
fn in_parallel<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count {
                    return done;
                }
                done.push((i, job(i)));
            }
        };
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        handles.into_iter().flat_map(|h| h.join().expect("search thread")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

fn search_bible(index: usize, version: &str, terms: &[Term]) -> (String, Vec<Hit>) {
    let book = &library::books()[index];
    let mut hits = Vec::new();
    for (&chapter, text) in translations::bible_book(version, &book.id).iter() {
        for (verse, text) in text.verses() {
            if find::matches(&text, terms) {
                let target = Target::Verse { book: &book.id, chapter, verse };
                hits.push(Hit { title: ref_name(&book.id, chapter, verse), text, target });
            }
        }
    }
    (book.name.clone(), hits)
}

fn search_notes(commentary: &library::Commentary, index: usize, terms: &[Term]) -> (String, Vec<Hit>) {
    let book = library::book(&commentary.books[index]);
    let data = library::notes(&commentary.id, &book.id);
    let mut hits = Vec::new();
    let mut check = |title: String, text: &str, chapter: u32, verse: u32, at: At| {
        if find::matches(text, terms) {
            let target =
                Target::Note { commentary: commentary.id.clone(), book: &book.id, chapter, verse, at };
            hits.push(Hit { title, text: find::snippet(text, terms), target });
        }
    };
    check(format!("Introduction to {}", book.name), &data.intro, 1, 0, At::BookIntro);
    for (&chapter, notes) in &data.chapters {
        check(format!("{}, introduction", ref_name(&book.id, chapter, 0)), &notes.intro, chapter, 0, At::ChapterIntro);
        for (i, (verse, text)) in notes.notes.iter().enumerate() {
            check(ref_name(&book.id, chapter, *verse), text, chapter, *verse, At::Entry(i));
        }
    }
    (book.name.clone(), hits)
}

fn search_work(work: &str, terms: &[Term]) -> Vec<(String, Vec<Hit>)> {
    let data = library::library_book(work);
    let hits = data.sections.iter().enumerate().filter_map(|(i, s)| {
        let text = std::iter::once(s.text.as_str()).chain(s.notes.iter().map(String::as_str));
        let text = text.collect::<Vec<_>>().join("\n");
        find::matches(&format!("{}\n{text}", s.title), terms).then(|| {
            let target = Target::Section { work: work.to_owned(), section: i };
            (s.group.clone().unwrap_or_default(), Hit { title: s.title.clone(), text: find::snippet(&text, terms), target })
        })
    });
    let groups = library::by_group(hits, |(group, _)| group);
    groups.into_iter().map(|(name, hits)| (name, hits.into_iter().map(|(_, hit)| hit).collect())).collect()
}
