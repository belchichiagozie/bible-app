//! What each panel shows, as blocks of text for `Doc`.
use crate::{
    app::Action,
    doc::{Block, Body, Goto, Ink, Span, Style},
    find,
    library::{self, Chapter, Citation, Kind, Paragraph, ref_name},
    plan::{Day, Passage, Plan},
    refs::{self, Piece},
    search::{At, Results},
    store::{Marks, State},
    translations,
};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

/// Above this many results, each book's results start folded up.
const OPEN_RESULTS: usize = 60;

#[derive(Default)]
pub struct Content {
    pub blocks: Vec<Block>,
    pub open: Vec<bool>,
    pub goto: Option<Goto>,
}

impl Content {
    fn push(&mut self, block: Block) {
        self.blocks.push(block);
    }
    fn new_fold(&mut self, open: bool) -> usize {
        self.open.push(open);
        self.open.len() - 1
    }
}

fn muted(text: impl Into<String>) -> Block {
    Block::line(text, Style::muted()).gap(0.0, 0.6)
}

fn spans(pieces: Vec<Piece>, style: &Style) -> Vec<Span> {
    pieces
        .into_iter()
        .map(|p| match p.to {
            Some(to) => Span::new(p.text, style.clone().link()).on(Action::Go(to)),
            None => Span::new(p.text, style.clone()),
        })
        .collect()
}

fn prose(text: &str) -> Vec<Block> {
    lettered(text, &[])
}

/// Prose with some of it in red, italic or bold.
fn lettered(text: &str, marks: &[(usize, usize, u8)]) -> Vec<Block> {
    let paragraph = |p: &str| {
        let start = p.as_ptr() as usize - text.as_ptr() as usize;
        let mut pieces = spans(refs::linkify(p), &Style::text());
        if !marks.is_empty() {
            pieces = letter(pieces, start, marks);
        }
        let mut block = Block::text(pieces).gap(0.0, 0.8).leading(1.65);
        block.source = true;
        block
    };
    if text.is_empty() { Vec::new() } else { library::paragraphs(text).map(paragraph).collect() }
}

/// Divide spans that begin at `start` of a text where its lettering changes.
fn letter(pieces: Vec<Span>, start: usize, marks: &[(usize, usize, u8)]) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = start;
    for piece in pieces {
        let end = at + piece.text.len();
        let mut from = at;
        while from < end {
            let next = &marks[marks.partition_point(|m| m.1 <= from)..];
            let (to, kind) = match next.first() {
                Some(m) if m.0 <= from => (m.1.min(end), m.2),
                Some(m) => (m.0.min(end), 0),
                None => (end, 0),
            };
            let mut span = piece.clone();
            span.text = piece.text[from - at..to - at].to_owned();
            if kind & 1 > 0 && span.action.is_none() {
                span.style.ink = Ink::Rubric;
            }
            span.style.italic |= kind & 2 > 0;
            span.style.bold |= kind & 4 > 0;
            out.push(span);
            from = to;
        }
        at = end;
    }
    out
}

fn cross_references(text: &str, book: &'static str, chapter: u32) -> Vec<Block> {
    let mut pieces = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            pieces.push(Piece { text: "\n".into(), to: None });
        }
        pieces.extend(refs::tsk_line(line, book, chapter));
    }
    let mut block = Block::text(spans(pieces, &Style::text())).gap(0.0, 0.8).leading(1.65);
    block.source = true;
    vec![block]
}

// ---------------------------------------------------------- reader

fn mark_key(state: &State, verse: u32) -> String {
    format!("{}.{}.{verse}", state.book, state.chapter)
}

/// Verses outside `passage` are greyed.
fn scripture(
    paragraphs: &[Paragraph], version: &str, state: &State, marks: &Marks, passage: Option<&Passage>,
) -> Vec<Block> {
    let mut seen = Vec::new();
    let mut after_poetry = false;
    paragraphs
        .iter()
        .map(|para| {
            if para.kind == Kind::Heading {
                after_poetry = false;
                let style = Style { italic: true, bold: true, scale: 1.05, ..Style::text() };
                return Block::line(&para.runs[0].1, style).gap(1.0, 0.4);
            }
            let mut spans = Vec::new();
            for (verse, text) in &para.runs {
                let mark = marks.get(&mark_key(state, *verse));
                let outside = passage.is_some_and(|p| !p.has(state.chapter, *verse));
                let style = Style {
                    highlight: mark.map(|m| m.hl.clone()).unwrap_or_default(),
                    underline: *verse > 0 && *verse == state.verse,
                    ink: if outside { Ink::Muted } else { Ink::Text },
                    ..Style::text()
                };
                let tap = Action::Tap { verse: *verse, version: version.to_owned() };
                let on = |span: Span| if *verse > 0 { span.on(tap.clone()) } else { span };
                if *verse > 0 && !seen.contains(verse) {
                    seen.push(*verse);
                    let noted = mark.is_some_and(|m| !m.note.is_empty());
                    let number = format!("{verse}{}\u{2009}", if noted { " ✏" } else { "" });
                    let raised = Style { raised: true, underline: false, ..style.clone() };
                    let raised = if outside { raised } else { raised.ink(Ink::Accent) };
                    spans.push(on(Span::new(number, raised)));
                }
                spans.push(on(Span::new(text, style)));
                spans.push(Span::new(" ", Style::text()));
            }
            let poetry = para.kind == Kind::Poetry;
            let above = if after_poetry && !poetry { 0.8 } else { 0.0 };
            after_poetry = poetry;
            let mut block = Block::text(spans).gap(above, if poetry { 0.0 } else { 0.8 }).leading(1.7);
            if poetry {
                block.indent = if para.level == 2 { 3.0 } else { 1.5 };
            }
            block
        })
        .collect()
}

/// Split a chapter into verse -> paragraphs. A heading goes with the verse after it, or the one before
/// when it closes the chapter (the KJV's notes on where a letter was written).
fn by_verse(chapter: &Chapter) -> BTreeMap<u32, Vec<Paragraph>> {
    let mut verses: BTreeMap<u32, Vec<Paragraph>> = BTreeMap::new();
    let mut headings = Vec::new();
    let mut last = None;
    for para in &chapter.paragraphs {
        if para.kind == Kind::Heading {
            headings.push(para.clone());
            continue;
        }
        for run in &para.runs {
            let parts = verses.entry(run.0).or_default();
            parts.append(&mut headings);
            parts.push(Paragraph { runs: vec![run.clone()], ..*para });
            last = Some(run.0);
        }
    }
    if let Some(parts) = last.and_then(|v| verses.get_mut(&v)) {
        parts.append(&mut headings);
    }
    verses
}

pub fn versions(state: &State) -> Vec<String> {
    [&state.version, &state.second].into_iter().filter(|v| !v.is_empty()).cloned().collect()
}

/// The open chapter. `passage` is the day's reading that is being read, if any.
pub fn reader(state: &State, marks: &Marks, passage: Option<&Passage>) -> Content {
    let passage = passage.filter(|p| p.reaches(&state.book, state.chapter));
    let versions = versions(state);
    let books: Vec<_> = versions.iter().map(|v| translations::bible_book(v, &state.book)).collect();
    let chapters: Vec<Option<&Chapter>> = books.iter().map(|b| b.get(&state.chapter)).collect();
    let comparing = versions.len() > 1;
    let mut out = Content::default();
    let title = Style { scale: 1.5, ..Style::text().bold() };
    out.push(Block::line(ref_name(&state.book, state.chapter, 0), title).gap(0.0, if passage.is_some() { 0.3 } else { 1.0 }));
    if let Some(passage) = passage {
        let (small, gap) = (Style::muted(), Span::new("   ", Style::muted()));
        let clear = Span::new("Show the whole chapter", small.clone().link()).on(Action::WholeChapter);
        out.push(Block::text(vec![Span::new(format!("Reading: {}", passage.label), small), gap, clear]).gap(0.0, 1.0));
    }
    if chapters.iter().all(Option::is_none) {
        out.push(muted(if comparing {
            "Neither translation includes this chapter."
        } else {
            "This translation does not include this chapter."
        }));
        return out;
    }
    if comparing {
        let columns: Vec<_> = chapters.iter().map(|c| c.map(by_verse).unwrap_or_default()).collect();
        let mut verses: Vec<u32> = columns.iter().flat_map(|c| c.keys().copied()).collect();
        verses.sort();
        verses.dedup();
        for verse in verses {
            let cell = |(version, column): (&String, &BTreeMap<u32, Vec<Paragraph>>)| {
                let mut blocks = match column.get(&verse) {
                    Some(parts) => scripture(parts, version, state, marks, passage),
                    None => vec![muted("Not in this translation")],
                };
                for block in &mut blocks {
                    (block.above, block.below) = (0.0, 0.0);
                }
                (translations::label(version), blocks)
            };
            let cells = versions.iter().zip(&columns).map(cell).collect();
            out.push(Block::new(Body::Columns(cells)).gap(0.0, 0.6).tag(format!("verse {verse}")));
        }
    } else if let Some(chapter) = chapters[0] {
        out.blocks.extend(scripture(&chapter.paragraphs, &versions[0], state, marks, passage));
    }
    if passage.is_some_and(|p| p.reaches(&state.book, state.chapter + 1)) {
        let next = format!("The reading goes on in {} ›", ref_name(&state.book, state.chapter + 1, 0));
        out.push(Block::text(vec![Span::new(next, Style::ui(15.0).link()).on(Action::NextChapter)]).gap(1.0, 0.0));
    }
    let small = || Style { scale: 0.72, ..Style::text().ink(Ink::Muted) };
    let rule = || Block::new(Body::Rule).gap(1.4, 0.4);
    for (version, chapter) in versions.iter().zip(&chapters) {
        let notes = chapter.map(|c| c.notes.as_slice()).unwrap_or_default();
        if notes.is_empty() {
            continue;
        }
        out.push(rule());
        if comparing {
            out.push(Block::line(translations::label(version), small().bold()));
        }
        for (verse, text) in notes {
            let number = if *verse > 0 { format!("{verse} ") } else { String::new() };
            out.push(Block::line(format!("{number}{text}"), small()).leading(1.2));
        }
    }
    out.push(rule());
    for version in &versions {
        out.push(Block::line(translations::notice(version), small()));
    }
    out.goto = Some(verse_place(&out.blocks, state.verse).unwrap_or(Goto::Offset(0.0)));
    out
}

fn verse_place(blocks: &[Block], verse: u32) -> Option<Goto> {
    if verse == 0 {
        return None;
    }
    let tag = format!("verse {verse}");
    for (i, block) in blocks.iter().enumerate() {
        if block.tag == tag {
            return Some(Goto::Text(i, 0));
        }
        let Body::Text(spans) = &block.body else { continue };
        let mut at = 0;
        for span in spans {
            if matches!(&span.action, Some(Action::Tap { verse: v, .. }) if *v == verse) {
                return Some(Goto::Text(i, at));
            }
            at += span.text.len();
        }
    }
    None
}

// ---------------------------------------------------------- commentary

/// The confessions that cite the chosen verse, folded up.
fn citations(out: &mut Content, state: &State, bar: Option<bool>) -> Vec<Block> {
    let index = library::citations(&state.book);
    let places = index.get(&state.chapter).and_then(|c| c.get(&state.verse));
    let Some(places) = places.filter(|_| state.verse > 0) else { return Vec::new() };
    let mut unique: Vec<&Citation> = Vec::new();
    for place in places {
        if !unique.iter().any(|p| (&p.0, p.1, &p.2) == (&place.0, place.1, &place.2)) {
            unique.push(place);
        }
    }
    let fold = out.new_fold(false);
    let heading = format!("Cited in the confessions ({})", unique.len());
    let mut blocks = vec![Block::new(Body::Fold(fold, heading)).gap(0.0, 0.4)];
    for work in library::MANIFEST.library.iter().filter(|w| unique.iter().any(|p| p.0 == w.id)) {
        let sections = &library::library_book(&work.id).sections;
        blocks.push(Block::line(&work.title, Style::ui(14.0).bold()).gap(0.3, 0.2).fold(fold));
        for place in unique.iter().filter(|p| p.0 == work.id) {
            let title = &sections[place.1].title;
            let label = if place.2.is_empty() { title.clone() } else { format!("{title}, {}", place.2) };
            let link = Span::new(label, Style::ui(14.0).link()).on(Action::Cite((*place).clone()));
            blocks.push(Block::text(vec![link]).gap(0.0, 0.35).fold(fold));
        }
    }
    let titles = |covered: bool| {
        let works = library::MANIFEST.library.iter().filter(|w| w.cites.is_some_and(|n| (n > 0) == covered));
        works.map(|w| w.title.as_str()).collect::<Vec<_>>().join(", ")
    };
    blocks.push(
        muted(format!(
            "Covers the references in: {}. The app’s copies of these give no references, so they may also draw on this verse: {}.",
            titles(true),
            titles(false)
        ))
        .gap(0.2, 0.8)
        .fold(fold),
    );
    for block in &mut blocks {
        block.bar = bar;
    }
    blocks
}

/// The page, and where each part of it is for a search result to open.
pub fn commentary(state: &State) -> (Content, Vec<(At, Range<usize>)>) {
    let mut out = Content::default();
    let mut places = Vec::new();
    let Some(resource) = library::commentary(&state.commentary) else { return (out, places) };
    let book = library::book(&state.book);
    out.goto = Some(Goto::Offset(0.0));
    if !resource.books.contains(&state.book) {
        out.blocks = citations(&mut out, state, None);
        out.push(muted(format!("{} has no notes on {}.", resource.title, book.name)));
        return (out, places);
    }
    let data = library::notes(&resource.id, &state.book);
    let chapter = data.chapters.get(&state.chapter);
    let entries = chapter.map(|c| c.notes.as_slice()).unwrap_or_default();
    // A note covers its verse up to the next note.
    let active = entries.iter().rev().find(|(v, _)| *v <= state.verse).map(|(v, _)| *v).filter(|_| state.verse > 0);
    let guide = library::bible("bible", &state.book);
    let runs = guide.get(&state.chapter).into_iter().flat_map(|c| &c.paragraphs).flat_map(|p| &p.runs);
    let verse_count = runs.map(|r| r.0).max().unwrap_or(0);

    if active.is_none() {
        let cited = citations(&mut out, state, None);
        out.blocks.extend(cited);
    }
    let intros = [
        (At::BookIntro, format!("Introduction to {}", book.name), data.intro.as_str(), state.chapter == 1 && state.verse == 0),
        (At::ChapterIntro, "Chapter introduction".to_owned(), chapter.map_or("", |c| c.intro.as_str()), false),
    ];
    for (at, title, text, open) in intros {
        if text.is_empty() {
            continue;
        }
        let fold = out.new_fold(open);
        out.push(Block::new(Body::Fold(fold, title)).gap(0.0, 0.5));
        let start = out.blocks.len();
        out.blocks.extend(prose(text).into_iter().map(|b| b.fold(fold)));
        places.push((at, start..out.blocks.len()));
    }
    let mut cited = active.is_some();
    for (i, (verse, text)) in entries.iter().enumerate() {
        let end = entries.get(i + 1).map_or(verse_count, |next| next.0.saturating_sub(1));
        let label = match verse {
            0 => "Overview".to_owned(),
            _ if end > *verse => format!("Verses {verse}–{end}"),
            _ => format!("Verse {verse}"),
        };
        let on = active == Some(*verse);
        let mut heading = Block::line(label, Style::ui(13.0).bold().ink(Ink::Accent)).gap(0.0, 0.3).tag(format!("entry {i}"));
        heading.bar = Some(on);
        out.push(heading);
        if on && cited {
            cited = false;
            let blocks = citations(&mut out, state, Some(true));
            out.blocks.extend(blocks);
            out.goto = Some(Goto::Block(format!("entry {i}")));
        }
        let start = out.blocks.len();
        let blocks = if resource.id == "tsk" { cross_references(text, &book.id, state.chapter) } else { prose(text) };
        out.blocks.extend(blocks);
        for block in &mut out.blocks[start..] {
            block.bar = Some(on);
        }
        places.push((At::Entry(i), start..out.blocks.len()));
    }
    if entries.is_empty() {
        out.push(muted("No notes on this chapter."));
    }
    out.push(muted(&resource.licence).gap(1.0, 0.0));
    (out, places)
}

// ---------------------------------------------------------- library

pub fn shelf(find: &str) -> Content {
    let find = find.to_lowercase();
    let words: Vec<&str> = find.split_whitespace().collect();
    let found = library::MANIFEST.library.iter().filter(|w| {
        let text = format!("{} {} {}", w.title, w.author, w.group).to_lowercase();
        words.iter().all(|word| text.contains(word))
    });
    let mut out = Content::default();
    for (group, works) in library::by_group(found, |w| &w.group) {
        out.push(Block::line(group, Style::ui(15.0).bold()).gap(0.7, 0.5));
        for work in works {
            let about = [&work.author, &work.year].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>();
            let spans = vec![
                Span::new(&work.title, Style::ui(15.0).bold().ink(Ink::Accent)),
                Span::new(format!("\n{}", about.join(", ")), Style::ui(13.0).ink(Ink::Muted)),
            ];
            out.push(Block::new(Body::Card(spans, Action::OpenWork(work.id.clone()))).gap(0.0, 0.45));
        }
    }
    if out.blocks.is_empty() {
        out.push(muted("No book matches that."));
    }
    out
}

/// The page, and the block its text starts at.
pub fn work(id: &str, index: usize) -> (Content, usize) {
    let mut out = Content::default();
    let (Some(about), data) = (library::work(id), library::library_book(id)) else { return (out, 0) };
    let section = &data.sections[index];
    let names = [&about.title, &about.author].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>();
    out.push(muted(names.join(", ")));
    let heading = Style { italic: true, scale: 1.1, ..Style::text().bold() };
    let mut title = Block::line(&section.title, heading).gap(0.2, 0.6);
    title.source = true;
    out.push(title);
    if let Some((book, chapter)) = &section.passage {
        let to = refs::Ref { book: &library::book(book).id, chapter: *chapter, verse: 0 };
        out.push(Block::new(Body::Buttons(vec![("Open passage".into(), true, Action::Go(to))])).gap(0.0, 0.6));
    }
    let start = out.blocks.len();
    out.blocks.extend(lettered(&section.text, &section.marks));
    if !section.notes.is_empty() {
        let fold = out.new_fold(false);
        let title = data.notes_title.clone().unwrap_or("Footnotes".into());
        out.push(Block::new(Body::Fold(fold, title)).gap(0.4, 0.4));
        out.blocks.extend(section.notes.iter().flat_map(|n| prose(n)).map(|b| b.fold(fold)));
    }
    let turns = vec![
        ("‹ Previous".to_owned(), index > 0, Action::Turn(false)),
        ("Next ›".to_owned(), index + 1 < data.sections.len(), Action::Turn(true)),
    ];
    out.push(Block::new(Body::Buttons(turns)).gap(0.6, 0.8));
    out.push(muted(&about.licence));
    out.goto = Some(Goto::Offset(0.0));
    (out, start)
}

// ---------------------------------------------------------- reading plans

/// What stands under a day's readings: where they come from, or why there are none.
pub fn plan(plans: &[Plan], day: Day) -> Content {
    let mut out = Content::default();
    let mut covering = false;
    for plan in plans.iter().filter(|p| p.days.contains_key(&day)).take(1) {
        covering = true;
        out.push(Block::line(&plan.title, Style::muted().bold()).gap(1.0, 0.2));
        out.push(muted(&plan.notice));
    }
    if plans.is_empty() {
        out.push(muted("Add a reading plan to see each day’s readings here. It is a text file, added in the same way as a translation."));
    } else if !covering {
        out.push(muted("There are no readings for this day."));
        for plan in plans {
            let Some((first, last)) = plan.days.keys().next().zip(plan.days.keys().last()) else { continue };
            out.push(muted(format!("{} runs from {} to {}.", plan.title, first.long(), last.long())));
            let link = Span::new("Go to its first day", Style::ui(15.0).link()).on(Action::Day(*first));
            out.push(Block::text(vec![link]).gap(0.0, 1.0));
        }
    }
    out
}

// ---------------------------------------------------------- notes & search

pub fn notes(marks: &Marks) -> Content {
    let mut out = Content::default();
    let mut items: Vec<(usize, u32, u32, &crate::store::Mark)> = marks
        .iter()
        .filter_map(|(key, mark)| {
            let mut parts = key.split('.');
            let code = parts.next()?;
            let book = library::books().iter().position(|b| b.id == code)?;
            Some((book, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, mark))
        })
        .collect();
    items.sort_by_key(|(book, chapter, verse, _)| (*book, *chapter, *verse));
    for (book, chapter, verse, mark) in items {
        let book = &library::books()[book].id;
        let text = if mark.note.is_empty() { "(highlight)" } else { &mark.note };
        let mut title = Style::ui(15.0).bold().ink(Ink::Accent);
        title.highlight = mark.hl.clone();
        let spans = vec![
            Span::new(ref_name(book, chapter, verse), title),
            Span::new(format!(" {text}"), Style::ui(15.0)),
        ];
        out.push(Block::new(Body::Card(spans, Action::Go(refs::Ref { book, chapter, verse }))).gap(0.0, 0.45));
    }
    if out.blocks.is_empty() {
        out.push(muted("Tap a verse to highlight it or write a note."));
    }
    out
}

pub fn message(text: &str) -> Content {
    Content { blocks: vec![muted(text)], ..Default::default() }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn results(results: &Arc<Results>) -> Content {
    if results.terms.is_empty() {
        return message("Type a word to search for.");
    }
    let mut out = Content { goto: Some(Goto::Offset(0.0)), ..Default::default() };
    let quoted = find::has_quotes(&results.query);
    let query = if quoted { results.query.clone() } else { format!("“{}”", results.query) };
    let tip = if results.terms.len() > 1 && !quoted {
        " Put quotation marks round words to find them as a phrase."
    } else {
        ""
    };
    let plural = if results.total == 1 { "" } else { "s" };
    out.push(muted(format!("{} result{plural} for {query}.{tip}", thousands(results.total))));
    let single = results.groups.len() == 1;
    for (group, hits) in &results.groups {
        let fold = (!single).then(|| out.new_fold(results.total <= OPEN_RESULTS));
        if let Some(fold) = fold {
            let title = format!("{group} ({})", thousands(hits.len()));
            out.push(Block::new(Body::Fold(fold, title)).gap(0.0, 0.4));
        }
        for hit in hits {
            let spans = vec![
                Span::new(&hit.title, Style::ui(15.0).bold().ink(Ink::Accent)),
                Span::new(format!(" {}", hit.text), Style::ui(15.0)),
            ];
            let mut card = Block::new(Body::Card(spans, Action::Open(hit.target.clone()))).gap(0.0, 0.45);
            card.fold = fold;
            out.push(card);
        }
    }
    out
}
