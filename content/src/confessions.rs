//! The confessions and catechisms, and the index of the verses they cite.
use crate::{CODES, Output, Verses, raw, raw_text, text::*};
use fancy_regex::{Captures, Regex};
use roxmltree::{Document, Node};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

const OSIS: [&str; 66] = [
    "Gen", "Exod", "Lev", "Num", "Deut", "Josh", "Judg", "Ruth", "1Sam", "2Sam", "1Kgs", "2Kgs", "1Chr", "2Chr",
    "Ezra", "Neh", "Esth", "Job", "Ps", "Prov", "Eccl", "Song", "Isa", "Jer", "Lam", "Ezek", "Dan", "Hos", "Joel",
    "Amos", "Obad", "Jonah", "Mic", "Nah", "Hab", "Zeph", "Hag", "Zech", "Mal", "Matt", "Mark", "Luke", "John",
    "Acts", "Rom", "1Cor", "2Cor", "Gal", "Eph", "Phil", "Col", "1Thess", "2Thess", "1Tim", "2Tim", "Titus", "Phlm",
    "Heb", "Jas", "1Pet", "2Pet", "1John", "2John", "3John", "Jude", "Rev",
];
pub const BOOK_NAMES: [&str; 66] = [
    "Genesis", "Exodus", "Leviticus", "Numbers", "Deuteronomy", "Joshua", "Judges", "Ruth", "1 Samuel", "2 Samuel",
    "1 Kings", "2 Kings", "1 Chronicles", "2 Chronicles", "Ezra", "Nehemiah", "Esther", "Job", "Psalm", "Proverbs",
    "Ecclesiastes", "Song", "Isaiah", "Jeremiah", "Lamentations", "Ezekiel", "Daniel", "Hosea", "Joel", "Amos",
    "Obadiah", "Jonah", "Micah", "Nahum", "Habakkuk", "Zephaniah", "Haggai", "Zechariah", "Malachi", "Matthew", "Mark",
    "Luke", "John", "Acts", "Romans", "1 Corinthians", "2 Corinthians", "Galatians", "Ephesians", "Philippians",
    "Colossians", "1 Thessalonians", "2 Thessalonians", "1 Timothy", "2 Timothy", "Titus", "Philemon", "Hebrews",
    "James", "1 Peter", "2 Peter", "1 John", "2 John", "3 John", "Jude", "Revelation",
];

fn osis(book: &str) -> Option<&'static str> {
    OSIS.iter().position(|o| *o == book).map(|i| BOOK_NAMES[i])
}

/// Plain misprints in the digital copies. Old spellings are left alone.
const MISPRINTS: [(&str, &str, &str); 23] = [
    ("heidelberg", "great commandmen;", "great commandment;"),
    ("heidelberg", "thon", "thou"),
    ("heidelberg", "unto ns", "unto us"),
    ("heidelberg", "teach ns", "teach us"),
    ("heidelberg", "maintain arid promote", "maintain and promote"),
    ("heidelberg", "idolatry].)", "idolatry]."),
    ("belgic", "by Mm", "by him"),
    ("belgic", "npon", "upon"),
    ("belgic", "tbeir", "their"),
    ("belgic", "sonls", "souls"),
    ("belgic", "Jesns", "Jesus"),
    ("belgic", "theii", "their"),
    ("belgic", "Prov. viii. 12, 22", "Proverbs 8:12, 22"),
    ("belgic", "Act. xiv. 16,. 17", "Acts 14:16, 17"),
    ("belgic", "Eph. ii. 8, 9, 10", "Ephesians 2:8, 9, 10"),
    ("belgic", "Jud. 8 et 10", "Jude 1:8, 10"),
    ("larger", "comesthbut", "cometh but"),
    ("baptist", "Phillippians", "Philippians"),
    ("baptist", "decreeto", "decree to"),
    ("baptist", "Righteousnnss", "Righteousness"),
    ("baptist", "justication", "justification"),
    ("baptist", "New Tement", "New Testament"),
    ("baptist", "Consciencey", "Conscience"),
];

struct Section {
    title: String,
    group: Option<&'static str>,
    text: String,
    notes: Option<Vec<String>>,
}

fn dump(out: &mut Output, name: &str, notes_title: Option<&str>, mut sections: Vec<Section>) {
    for (_, wrong, right) in MISPRINTS.iter().filter(|(work, ..)| *work == name) {
        let pattern = re(&format!(r"(?<!\w){}(?!\w)", fancy_regex::escape(wrong)));
        for s in &mut sections {
            s.title = sub(&pattern, &s.title, right);
            s.text = sub(&pattern, &s.text, right);
            for note in s.notes.iter_mut().flatten() {
                *note = sub(&pattern, note, right);
            }
        }
    }
    let sections: Vec<Value> = sections
        .into_iter()
        .map(|s| {
            let mut map = Map::new();
            map.insert("title".into(), s.title.into());
            if let Some(group) = s.group {
                map.insert("group".into(), group.into());
            }
            map.insert("text".into(), s.text.into());
            if let Some(notes) = s.notes {
                map.insert("notes".into(), notes.into());
            }
            Value::Object(map)
        })
        .collect();
    let mut book = Map::new();
    if let Some(title) = notes_title {
        book.insert("notesTitle".into(), title.into());
    }
    book.insert("sections".into(), sections.into());
    out.dump(format!("books/{name}"), Value::Object(book));
}

/// "Rom.11.36-Rom.11.38,Ps.73" -> "Romans 11:36–38; Psalm 73", which the app turns into links.
fn osis_text(refs: &str) -> String {
    let one = |reference: &str| {
        let (first, last) = reference.trim().split_once('-').unwrap_or((reference.trim(), ""));
        let mut start = first.split('.');
        let book = start.next().expect("book");
        let start: Vec<&str> = start.collect();
        let name = osis(book).unwrap_or_else(|| panic!("unknown book in {reference}"));
        let mut text = format!("{name} {}", start.join(":"));
        if !last.is_empty() {
            let mut end = last.split('.');
            assert_eq!(end.next(), Some(book), "{reference}");
            let end: Vec<&str> = end.collect();
            let same_chapter = end[..end.len() - 1] == start[..start.len() - 1];
            text += "–";
            text += &if same_chapter { end[end.len() - 1].to_owned() } else { end.join(":") };
        }
        text
    };
    refs.split(',').map(one).collect::<Vec<_>>().join("; ")
}

fn proofs(item: &Value, label: &str) -> Vec<String> {
    let mut proofs: Vec<&Value> = item["Proofs"].as_array().into_iter().flatten().collect();
    proofs.sort_by_key(|p| p["Id"].as_i64());
    proofs
        .iter()
        .map(|p| {
            let refs = p["References"].as_array().expect("references").iter();
            let refs: Vec<String> = refs.map(|r| osis_text(r.as_str().expect("reference"))).collect();
            format!("{label} [{}] {}", p["Id"], refs.join("; "))
        })
        .collect()
}

fn creeds_json(file: &str) -> Vec<Value> {
    let mut data: Value = serde_json::from_slice(&raw(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    match data["Data"].take() {
        Value::Array(items) => items,
        _ => panic!("{file}: no Data"),
    }
}

/// A string, or a number as text.
fn plain(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

fn either<'v>(item: &'v Value, first: &str, second: &str) -> &'v str {
    item[first].as_str().filter(|s| !s.is_empty()).or(item[second].as_str()).expect("text")
}

/// A confession in chapters and numbered sections.
fn build_chapters(out: &mut Output, file: &str, name: &str, count: usize) {
    let chapters = creeds_json(file);
    let numbers: Vec<String> = chapters.iter().map(|c| plain(&c["Chapter"])).collect();
    assert_eq!(numbers, (1..=count).map(|n| n.to_string()).collect::<Vec<_>>(), "{file}");
    let sections = chapters
        .iter()
        .map(|c| {
            let parts = c["Sections"].as_array().expect("sections");
            let text = |x: &Value| format!("{}. {}", plain(&x["Section"]), either(x, "ContentWithProofs", "Content"));
            Section {
                title: format!("{}. {}", plain(&c["Chapter"]), plain(&c["Title"])),
                group: None,
                text: parts.iter().map(text).collect::<Vec<_>>().join("\n\n"),
                notes: Some(
                    parts.iter().flat_map(|x| proofs(x, &format!("Section {}", plain(&x["Section"])))).collect(),
                ),
            }
        })
        .collect();
    dump(out, name, Some("Scripture proofs"), sections);
}

/// A catechism, ten questions to a page.
fn build_questions(out: &mut Output, file: &str, name: &str, count: usize) {
    let items = creeds_json(file);
    let numbers: Vec<String> = items.iter().map(|q| plain(&q["Number"])).collect();
    assert_eq!(numbers, (1..=count).map(|n| n.to_string()).collect::<Vec<_>>(), "{file}");
    let sections = items
        .chunks(10)
        .map(|page| {
            let text = |q: &Value| {
                format!(
                    "Q. {}. {}\n\nA. {}",
                    plain(&q["Number"]),
                    plain(&q["Question"]),
                    either(q, "AnswerWithProofs", "Answer")
                )
            };
            Section {
                title: format!("Questions {}–{}", plain(&page[0]["Number"]), plain(&page[page.len() - 1]["Number"])),
                group: None,
                text: page.iter().map(text).collect::<Vec<_>>().join("\n\n"),
                notes: Some(page.iter().flat_map(|q| proofs(q, &format!("Q. {}", plain(&q["Number"])))).collect()),
            }
        })
        .collect();
    dump(out, name, Some("Scripture proofs"), sections);
}

// ---------------------------------------------------------------- Schaff

/// CCEL's edition of Schaff's third volume.
struct Schaff {
    source: String,
    text: SchaffText,
}

struct SchaffText {
    comma: Regex,
    target: Regex,
    full: Regex,
    verse: Regex,
    whole: Regex,
    before_stop: Regex,
}

impl SchaffText {
    /// "Rom. iii. 19" -> "Romans 3:19". The tag gives the book; its chapter is not always right.
    fn reference(&self, node: Node) -> String {
        let all: String = node.descendants().filter(Node::is_text).filter_map(|n| n.text()).collect();
        let printed = words(&all);
        let verses = |text: &str| sub(&self.comma, text, ", ").trim_matches([',', ' ']).to_owned();
        let Some(target) = find(&self.target, node.attribute("osisRef").unwrap_or("")) else { return printed };
        let Some(book) = osis(group(&target, 1)) else { return printed };
        let bare = printed.trim_end_matches(['.', ' ']);
        if let Some(full) = find(&self.full, bare) {
            return format!("{book} {}:{}", roman(group(&full, 1)), verses(group(&full, 2)));
        }
        if let Some(verse) = find(&self.verse, bare) {
            return format!("{book} {}:{}", group(&target, 2), verses(group(&verse, 1)));
        }
        match find(&self.whole, bare) {
            Some(whole) => format!("{book} {}", roman(group(&whole, 1))),
            None => printed.clone(),
        }
    }

    /// Text of a node. Footnotes go into `notes`, leaving a number, or are dropped.
    fn text(&self, node: Node, notes: &mut Option<&mut Vec<String>>) -> String {
        let mut raw = String::new();
        self.walk(node, notes, &mut raw);
        sub(&self.before_stop, &words(&raw.replace('\u{ad}', "")), "$1")
    }

    fn walk(&self, node: Node, notes: &mut Option<&mut Vec<String>>, out: &mut String) {
        for child in node.children() {
            if child.is_text() {
                out.push_str(child.text().unwrap_or(""));
            } else if child.has_tag_name("note") {
                if let Some(notes) = notes {
                    notes.push(self.text(child, &mut None));
                    *out += &format!(" [{}]", notes.len());
                }
            } else if child.has_tag_name("scripRef") {
                *out += &self.reference(child);
            } else if child.is_element() {
                self.walk(child, notes, out);
            }
        }
    }
}

struct Row<'a, 'd> {
    original: Node<'a, 'd>,
    english: Node<'a, 'd>,
    heading: bool,
    continues: bool,
}

fn rows<'a, 'd>(part: &'a Document<'d>) -> Vec<Row<'a, 'd>> {
    part.descendants()
        .filter(|n| n.has_tag_name("tr"))
        .filter_map(|row| {
            let cells: Vec<Node> = row.children().filter(|n| n.has_tag_name("td")).collect();
            let [original, english] = cells[..] else { return None };
            let style = english.attribute("style").unwrap_or("");
            Some(Row {
                original,
                english,
                heading: style.contains("text-align:center"),
                continues: !style.contains("text-indent"),
            })
        })
        .collect()
}

impl Schaff {
    fn new() -> Self {
        Self {
            source: raw_text("schaff-creeds-3.xml"),
            text: SchaffText {
                comma: re(r"\s*,\s*"),
                target: re(r"^Bible:(\w+)\.(\d+)"),
                full: re(r"(?:^|\s)([ivxlc]+)[.,:]? (\d[\d, –-]*)$"),
                verse: re(r"^(?:vers?|Jude?)\. (\d[\d, –-]*)$"),
                whole: re(r"\s([ivxl]+)$"),
                before_stop: re(r" ([;,.:?])"),
            },
        }
    }

    /// One confession, as XML.
    fn part(&self, id: &str) -> Document<'_> {
        let at = self.source.find(&format!("id=\"{id}\">")).unwrap_or_else(|| panic!("Schaff: no {id}"));
        let start = self.source[..at].rfind("<div2").expect("start of the part");
        let end = start + self.source[start..].find("</div2>").expect("end of the part") + "</div2>".len();
        Document::parse(&self.source[start..end]).unwrap_or_else(|e| panic!("Schaff {id}: {e}"))
    }

    fn build_heidelberg(&self, out: &mut Output) {
        #[derive(Default)]
        struct Question {
            question: Vec<String>,
            answer: Vec<String>,
            notes: Vec<String>,
        }
        let part = self.part("iv.vi");
        let heading = re(r"^\(?Question ?(\d+)\.");
        let mut questions: BTreeMap<u32, Question> = BTreeMap::new();
        let (mut number, mut answering) = (0, false);
        for row in rows(&part) {
            let mut found = Vec::new();
            let text = self.text.text(row.english, &mut Some(&mut found));
            if row.heading {
                if let Some(q) = find(&heading, &text) {
                    number = group(&q, 1).parse().expect("question number");
                    answering = false;
                    questions.insert(number, Question::default());
                } else if text.starts_with("Answer") {
                    answering = true;
                }
            } else if !text.is_empty() && number > 0 {
                let q = questions.get_mut(&number).expect("question");
                let paras = if answering { &mut q.answer } else { &mut q.question };
                join(paras, text, row.continues);
            }
            if number > 0 {
                questions.get_mut(&number).expect("question").notes.extend(found);
            }
        }
        assert!(questions.keys().copied().eq(1..130), "Heidelberg should have 129 questions");
        assert!(
            questions.values().all(|q| !q.question.is_empty() && !q.answer.is_empty()),
            "Heidelberg: empty question or answer"
        );
        let sections = LORDS_DAYS
            .iter()
            .enumerate()
            .map(|(i, &first)| {
                let after = LORDS_DAYS.get(i + 1).copied().unwrap_or(130);
                let days: Vec<(u32, &Question)> = (first..after).map(|n| (n, &questions[&n])).collect();
                let (plural, last) =
                    if days.len() > 1 { ("s", format!("–{}", after - 1)) } else { ("", String::new()) };
                let text = |(n, q): &(u32, &Question)| {
                    format!("Q. {n}. {}\n\nA. {}", q.question.join(" "), q.answer.join("\n\n"))
                };
                Section {
                    title: format!("Lord's Day {} (Question{plural} {first}{last})", i + 1),
                    group: Some(match first {
                        0..3 => "Introduction",
                        3..12 => "Part 1: Man's misery",
                        12..86 => "Part 2: Man's redemption",
                        _ => "Part 3: Thankfulness",
                    }),
                    text: days.iter().map(text).collect::<Vec<_>>().join("\n\n"),
                    notes: Some(
                        days.iter()
                            .flat_map(|(n, q)| {
                                q.notes.iter().enumerate().map(move |(i, note)| format!("Q. {n} [{}] {note}", i + 1))
                            })
                            .collect(),
                    ),
                }
            })
            .collect();
        dump(out, "heidelberg", None, sections);
    }

    fn build_belgic(&self, out: &mut Output) {
        #[derive(Default)]
        struct Article {
            number: u32,
            title: Vec<String>,
            paras: Vec<String>,
            proofs: Vec<String>,
            notes: Vec<String>,
        }
        let part = self.part("iv.viii");
        let heading = re(r"^Art\. ([IVXL]+)\.$");
        let mut articles: Vec<Article> = Vec::new();
        for row in rows(&part) {
            let mut found = Vec::new();
            let text = self.text.text(row.english, &mut Some(&mut found));
            let article = if row.heading { find(&heading, &text) } else { None };
            if let Some(article) = article {
                articles.push(Article { number: roman(group(&article, 1)), ..Default::default() });
            } else if let Some(current) = articles.last_mut() {
                if row.heading && current.paras.is_empty() {
                    current.title.push(text);
                } else if !text.is_empty() {
                    join(&mut current.paras, text, row.continues);
                }
            }
            if let Some(current) = articles.last_mut() {
                // The proof texts hang on the French column; keep the references, not the French remarks.
                for note in row.original.descendants().filter(|n| n.has_tag_name("note")) {
                    let refs = note.descendants().filter(|n| n.has_tag_name("scripRef"));
                    current.proofs.extend(refs.map(|r| self.text.reference(r)));
                }
                current.notes.extend(found);
            }
        }
        assert!(articles.iter().map(|a| a.number).eq(1..38), "Belgic should have 37 articles");
        let misread = re(r"\bOP\b");
        let sections = articles
            .into_iter()
            .map(|a| {
                // Misprints in the source's scan.
                let title = sub(&misread, &a.title.join(" "), "OF")
                    .replace(" PROM ", " FROM ")
                    .replace("CHRIST' ", "CHRIST'S ");
                assert!(!title.is_empty() && !a.paras.is_empty(), "Belgic article {} is empty", a.number);
                let mut proofs: Vec<String> = Vec::new();
                for proof in a.proofs {
                    if !proofs.contains(&proof) {
                        proofs.push(proof);
                    }
                }
                let mut notes = vec![proofs.join("; ")];
                notes.retain(|n| !n.is_empty());
                notes.extend(numbered(a.notes));
                Section {
                    title: format!("{}. {}", a.number, title_case(title.trim_end_matches('.'))),
                    group: None,
                    text: a.paras.join("\n\n"),
                    notes: Some(notes),
                }
            })
            .collect();
        dump(out, "belgic", Some("Scripture proofs and notes"), sections);
    }

    fn build_dort(&self, out: &mut Output) {
        let part = self.part("iv.xvi");
        let head = re(r"HEADS? OF DOCTRINE\.$");
        let article = re(r"^A[re]t\. ([IVXL]+)\. ");
        let mut sections: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
        let mut counts: Vec<u32> = Vec::new();
        for p in part.descendants().filter(|n| n.has_tag_name("p")) {
            let mut unused = Vec::new();
            let text = self.text.text(p, &mut Some(sections.last_mut().map_or(&mut unused, |s| &mut s.2)));
            if is_match(&head, &text) {
                sections.push((title_case(text.trim_end_matches('.')), Vec::new(), Vec::new()));
                counts.push(0);
                continue;
            }
            if text == "Conclusion." && !sections.is_empty() {
                sections.push(("Conclusion".into(), Vec::new(), Vec::new()));
                continue;
            }
            let Some((title, paras, _)) = sections.last_mut().filter(|_| !text.is_empty()) else { continue };
            if paras.is_empty() && title != "Conclusion" && text.starts_with("Of ") {
                *title += &format!(": {}", text.trim_end_matches('.'));
                continue;
            }
            paras.push(match find(&article, &text) {
                Some(m) => {
                    let count = counts.last_mut().expect("a head of doctrine");
                    *count += 1;
                    assert_eq!(roman(group(&m, 1)), *count, "Dort: {text}");
                    format!("Article {count}. {}", &text[m.get(0).expect("match").end()..])
                }
                None => text,
            });
        }
        assert_eq!(counts, [18, 9, 17, 15], "Dort articles");
        let sections = sections
            .into_iter()
            .map(|(title, paras, notes)| Section {
                title,
                group: None,
                text: paras.join("\n\n"),
                notes: Some(numbered(notes)),
            })
            .collect();
        dump(out, "dort", None, sections);
    }
}

fn join(paras: &mut Vec<String>, text: String, continues: bool) {
    match paras.last_mut() {
        Some(last) if continues => {
            last.push(' ');
            last.push_str(&text);
        }
        _ => paras.push(text),
    }
}

fn numbered(notes: Vec<String>) -> Vec<String> {
    notes.into_iter().enumerate().map(|(i, n)| format!("[{}] {n}", i + 1)).collect()
}

const LORDS_DAYS: [u32; 52] = [
    1, 3, 6, 9, 12, 16, 20, 24, 26, 27, 29, 31, 33, 35, 37, 40, 45, 46, 50, 53, 54, 57, 59, 62, 65, 69, 72, 75, 78, 80,
    83, 86, 88, 92, 96, 99, 101, 103, 104, 105, 108, 110, 112, 113, 116, 120, 122, 123, 124, 125, 126, 127,
];

// ---------------------------------------------------------------- Thirty-Nine Articles

fn build_articles(out: &mut Output) {
    let page = raw_text("articles-1863.html");
    let page = sub(&re(r"(?s)<(style|script)\b.*?</\1>"), &page, "");
    let page = sub(&re(r"</(?:p|li|td|tr|div|h\d|dd)>|<br[^>]*>"), &page, "\n");
    // Attribute values may hold markup of their own, so skip over quoted strings.
    let page = sub(&re(r#"<(?:[^>"']|"[^"]*"|'[^']*')*>"#), &page, "");
    let page = html_escape::decode_html_entities(&page).replace('\u{200b}', "");
    let lines: Vec<String> = page.split('\n').map(words).filter(|l| !l.is_empty()).collect();
    let position = |text: &str| lines.iter().position(|l| l == text).unwrap_or_else(|| panic!("Articles: no {text}"));
    let (begin, end) = (position("His Majesty's Declaration."), position("A Table of the Articles."));

    let drop_capitals = re(r"^[A-Z]{2,}(?=[ ,])");
    let head = re(r"^([IVXL]+)\. (.+?)\.?$");
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for line in &lines[begin..end] {
        let upper = line.chars().any(char::is_uppercase) && !line.chars().any(char::is_lowercase);
        let line = if upper { title_case(line) } else { line.clone() };
        let line =
            drop_capitals.replace(&line, |m: &Captures| capital(&m[0].to_lowercase())).into_owned();
        match find(&head, &line) {
            Some(m) if line.chars().count() < 130 => {
                let title = group(&m, 2).replace("Unworthincss", "Unworthiness");
                sections.push((format!("{}. {title}", roman(group(&m, 1))), Vec::new()));
            }
            _ if line == "His Majesty's Declaration." || line == "The Ratification." => {
                sections.push((line.trim_end_matches('.').to_owned(), Vec::new()));
            }
            _ => sections.last_mut().expect("a heading first").1.push(line),
        }
    }
    let numbers = sections[1..sections.len() - 1].iter().map(|(title, _)| title.split('.').next().unwrap_or("").parse());
    assert!(numbers.eq((1..40).map(Ok::<u32, std::num::ParseIntError>)), "Articles are out of order");
    let mut sections: Vec<Section> = sections
        .into_iter()
        .map(|(title, lines)| {
            let (mut text, mut previous) = (String::new(), 0);
            for line in lines {
                // Keep the lists of books and homilies as lines.
                let length = line.chars().count();
                if !text.is_empty() {
                    text += if length < 80 && previous < 80 { "\n" } else { "\n\n" };
                }
                text += &line;
                previous = length;
            }
            Section { title, group: None, text, notes: None }
        })
        .collect();
    // The transcription repeats part of Article 26 where the page turns.
    let article = &mut sections[26];
    let repeat =
        re(r"(?s)diminished from such as (chief authority in the Ministration.*?diminished from such as )");
    let repeated = find(&repeat, &article.text).map(|m| group(&m, 1).to_owned());
    assert!(article.title.starts_with("26."), "Article 26 has changed");
    article.text = article.text.replacen(&repeated.expect("Article 26 has changed"), "", 1);
    assert_eq!(article.text.matches("we may use their Ministry").count(), 1);
    dump(out, "articles", None, sections);
}

// ---------------------------------------------------------------- Citations

struct Citations {
    reference: Regex,
    listed: Regex,
}

impl Citations {
    /// Every (chapter, verse) in "19–20", "26, 27", "19–2:3" or, with nothing listed, the whole chapter.
    fn verses(&self, book: &BTreeMap<u32, std::collections::BTreeSet<u32>>, chapter: u32, listed: &str) -> Vec<(u32, u32)> {
        let one_chapter = listed.is_empty() && !book.contains_key(&chapter) && book.len() == 1; // "2 John 8"
        let whole = |c: u32| book.get(&c).into_iter().flatten().map(move |v| (c, *v));
        if listed.is_empty() && !one_chapter {
            return whole(chapter).collect();
        }
        let (chapter, listed) = if one_chapter { (1, chapter.to_string()) } else { (chapter, listed.to_owned()) };
        let mut out = Vec::new();
        let mut last: Option<(u32, u32)> = None;
        for m in find_all(&self.listed, &listed) {
            let number = |i| group(&m, i).parse::<u32>().ok();
            let here = (number(2).unwrap_or(last.map_or(chapter, |l| l.0)), number(3).expect("verse"));
            match last {
                Some(from) if matches!(group(&m, 1), "–" | "-") => {
                    out.extend((from.0..=here.0).flat_map(whole).filter(|p| from < *p && *p <= here));
                }
                _ if book.get(&here.0).is_some_and(|c| c.contains(&here.1)) => out.push(here),
                _ => {}
            }
            last = Some(here);
        }
        out
    }
}

/// An index from verse to confession: cited/<BOOK>, {chapter: {verse: [[work, section, label, paragraph,
/// text to mark]]}}. Returns the number of references found in each work.
fn build_citations(out: &mut Output, works: &[&str], verses: &Verses) -> HashMap<String, u32> {
    let mut names = BOOK_NAMES.to_vec();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let citations = Citations {
        reference: re(&format!(
            r"(?<!\w)({}) (\d+)(?!\w)(?::(\d+(?:(?:, ?|–|-)\d+(?::\d+)?(?![\w:]))*))?",
            names.join("|")
        )),
        listed: re(r"(^|, ?|–|-)(?:(\d+):)?(\d+)"),
    };
    let proof = re(r"^(Section|Q\.) (\d+) (\[\d+\]) ");
    let heading = re(r"^(?:Article \d+(?=\.)|Q\. \d+(?=\.))");
    let blank = re(r"\n\n+");
    let mut index: HashMap<&str, Vec<(u32, Vec<(u32, Vec<Value>)>)>> = HashMap::new();
    let mut counts = HashMap::new();
    for work in works {
        let sections = out.0[&format!("books/{work}")]["sections"].as_array().expect("sections").clone();
        for (i, section) in sections.iter().enumerate() {
            let paras = split(&blank, section["text"].as_str().expect("text"));
            // The text holding references, a label, the paragraph and the text to mark.
            let mut found: Vec<(String, String, usize, String)> = Vec::new();
            for note in section["notes"].as_array().into_iter().flatten() {
                let note = note.as_str().expect("note");
                let Some(m) = find(&proof, note) else {
                    found.push((note.to_owned(), String::new(), 0, String::new()));
                    continue;
                };
                let (kind, number, mark) = (group(&m, 1), group(&m, 2), group(&m, 3));
                let opening = if kind == "Section" { format!("{number}. ") } else { format!("Q. {number}. ") };
                let start = paras.iter().position(|p| p.starts_with(&opening));
                let place = start.and_then(|s| (s..paras.len()).find(|n| paras[*n].contains(mark)));
                let place = place.unwrap_or_else(|| panic!("{work}: no place for {note}"));
                let rest = &note[m.get(0).expect("match").end()..];
                found.push((rest.to_owned(), format!("{kind} {number}"), place, mark.to_owned()));
            }
            let mut label = String::new();
            for (n, text) in paras.iter().enumerate() {
                if let Some(m) = find(&heading, text) {
                    label = group(&m, 0).to_owned();
                }
                // In running text only a chapter and verse is surely a reference.
                for m in find_all(&citations.reference, text).iter().filter(|m| m.get(3).is_some()) {
                    found.push((group(m, 0).to_owned(), label.clone(), n, group(m, 0).to_owned()));
                }
            }
            for (text, label, para, mark) in &found {
                for m in find_all(&citations.reference, text) {
                    *counts.entry((*work).to_owned()).or_insert(0) += 1;
                    let book = BOOK_NAMES.iter().position(|b| *b == group(&m, 1)).expect("book");
                    let chapter = group(&m, 2).parse().expect("chapter");
                    let cited = citations.verses(&verses[CODES[book]], chapter, group(&m, 3));
                    if cited.is_empty() {
                        println!("{work}, {}: no such verse, {}", plain(&section["title"]), group(&m, 0));
                    }
                    for (chapter, verse) in cited {
                        let chapters = index.entry(CODES[book]).or_default();
                        let places = entry(entry(chapters, chapter), verse);
                        let place = json!([work, i, label, para, mark]);
                        if !places.contains(&place) {
                            places.push(place);
                        }
                    }
                }
            }
        }
    }
    for code in CODES {
        let chapters: Map<String, Value> = index
            .remove(code)
            .unwrap_or_default()
            .into_iter()
            .map(|(c, verses)| {
                (c.to_string(), Value::Object(verses.into_iter().map(|(v, p)| (v.to_string(), p.into())).collect()))
            })
            .collect();
        out.dump(format!("cited/{code}"), Value::Object(chapters));
    }
    counts
}

/// The value for `key` in a list kept in the order its keys first appeared.
fn entry<T: Default>(list: &mut Vec<(u32, T)>, key: u32) -> &mut T {
    let i = list.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
        list.push((key, T::default()));
        list.len() - 1
    });
    &mut list[i].1
}

/// Builds the confessions and returns their manifest entries.
pub fn build(out: &mut Output, verses: &Verses) -> Vec<Value> {
    build_articles(out);
    let schaff = Schaff::new();
    schaff.build_heidelberg(out);
    schaff.build_belgic(out);
    schaff.build_dort(out);
    build_chapters(out, "westminster-confession.json", "westminster", 33);
    build_questions(out, "westminster-larger.json", "larger", 196);
    build_questions(out, "westminster-shorter.json", "shorter", 107);
    build_chapters(out, "baptist-1689.json", "baptist", 32);

    const SCHAFF: &str = "Public domain. Source: Philip Schaff, The Creeds of Christendom, vol. 3, from the Christian Classics Ethereal Library (ccel.org).";
    const CREEDS: &str = "Public domain. Source: Creeds.json (github.com/NonlinearFruit/Creeds.json).";
    let dort = format!("{SCHAFF} This English version leaves out the Preface and the Rejection of Errors.");
    let works = [
        ("belgic", "Belgic Confession", "Guido de Brès", "1561", SCHAFF),
        ("heidelberg", "Heidelberg Catechism", "Zacharias Ursinus and others", "1563", SCHAFF),
        ("articles", "Thirty-Nine Articles", "Church of England", "1571",
         "Public domain. Text of the 1863 Book of Common Prayer, transcribed by Wikisource (en.wikisource.org), CC BY-SA 4.0, with small corrections."),
        ("dort", "Canons of Dort", "Synod of Dort", "1619", &dort),
        ("westminster", "Westminster Confession of Faith", "Westminster Assembly", "1647", CREEDS),
        ("larger", "Westminster Larger Catechism", "Westminster Assembly", "1647", CREEDS),
        ("shorter", "Westminster Shorter Catechism", "Westminster Assembly", "1647", CREEDS),
        ("baptist", "Second London Baptist Confession (1689)", "Particular Baptists", "1677, adopted 1689", CREEDS),
    ];
    let counts = build_citations(out, &works.map(|w| w.0), verses);
    works
        .iter()
        .map(|(id, title, author, year, licence)| {
            json!({"id": id, "group": "Confessions and catechisms", "title": title, "author": author, "year": year,
                "licence": licence, "cites": counts.get(*id).copied().unwrap_or(0)})
        })
        .collect()
}
