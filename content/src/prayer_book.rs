//! The 1662 Book of Common Prayer, from Lynda M. Howell's web pages.
//!
//! The wording is kept as it is. The tables of lessons are written out as lists, with the names of books
//! that the columns leave to be understood. The five tables for working out the date of Easter are left out.
use crate::{Output, fetch::bcp_file, raw_text, text::*};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Where the web pages draw braces around lists, as lines: page, the paragraph's start, the same words set out.
const BRACED: [(&str, &str, &str); 7] = [
    ("info/tables/rules", "Septuagesima\n", "Septuagesima Sunday is Nine Weeks before Easter.\nSexagesima Sunday is Eight Weeks before Easter.\nQuinquagesima Sunday is Seven Weeks before Easter.\nQuadragesima Sunday is Six Weeks before Easter."),
    ("info/tables/rules", "Rogation Sunday\n", "Rogation Sunday is Five Weeks after Easter.\nAscension Day is Forty Days after Easter.\nWhitsunday is Seven Weeks after Easter.\nTrinity Sunday is Eight Weeks after Easter."),
    ("info/tables/rules", "All Sundays in the Year\n", ""),
    ("info/tables/rules", "The\nEvens\n", ""),
    ("info/tables/rules", "I. The Forty Days", "I. The Forty Days of Lent.\nII. The Ember-Days at the Four Seasons, being the Wednesday, Friday, and Saturday after the First Sunday in Lent, the Feast of Pentecost, September 14, and December 13.\nIII. The Three Rogation Days, being the Monday, Tuesday, and Wednesday, before Holy Thursday, or the Ascension of our Lord.\nIV. All the Fridays in the Year, except Christmas Day."),
    ("misc/kindred", "mother\n", ""),
    ("misc/kindred", "father\n", ""),
];

/// Kinds of lettering, added together.
const RED: u8 = 1;
const ITALIC: u8 = 2;
const BOLD: u8 = 4;

/// Slips in the web pages: page, wrong, right.
const MISPRINTS: [(&str, &str, &str); 2] = [
    ("state/accession", "mightily defend his.", "mightily defend him."),
    ("state/accession", "Be unto his, O Lord", "Be unto him, O Lord"),
];

#[derive(Default)]
struct Para {
    text: String,
    /// The lettering of each byte of the text.
    style: Vec<u8>,
    centred: bool,
    strong: bool,
    /// Whether it holds a named place, as the heading of each day does.
    named: bool,
}

impl Para {
    fn push(&mut self, c: char, style: u8) {
        let c = if c.is_whitespace() || c == '\u{a0}' { ' ' } else { c };
        if c == ' ' && (self.text.is_empty() || self.text.ends_with([' ', '\n'])) {
            return;
        }
        self.text.push(c);
        self.style.resize(self.text.len(), style);
    }

    fn line(&mut self) {
        self.trim();
        if !self.text.is_empty() {
            self.text.push('\n');
            self.style.push(0);
        }
    }

    fn trim(&mut self) {
        self.text.truncate(self.text.trim_end().len());
        self.style.truncate(self.text.len());
    }
}

/// Written so far, and what is open.
#[derive(Default)]
struct Reader {
    paras: Vec<Para>,
    para: Para,
    fonts: Vec<bool>,
    slanted: usize,
    strong: usize,
    centred: usize,
}

impl Reader {
    fn style(&self) -> u8 {
        let red = if self.fonts.contains(&true) { RED } else { 0 };
        red | if self.slanted > 0 { ITALIC } else { 0 }
    }

    fn write(&mut self, text: &str) {
        let style = self.style();
        for c in text.chars() {
            if !c.is_whitespace() && c != '\u{a0}' {
                if self.para.text.is_empty() {
                    (self.para.centred, self.para.strong) = (self.centred > 0, true);
                }
                self.para.strong &= self.strong > 0;
            }
            self.para.push(c, style);
        }
    }

    fn end(&mut self) {
        self.para.trim();
        let mut para = std::mem::take(&mut self.para);
        if para.text.is_empty() {
            self.para.named = para.named;
            return;
        }
        if para.centred && !para.style.iter().any(|s| s & RED > 0) {
            para.style.iter_mut().for_each(|s| *s |= BOLD);
        }
        self.paras.push(para);
    }

    fn tag(&mut self, tag: &str) {
        let name = tag.split(|c: char| c.is_whitespace()).next().unwrap_or("").to_lowercase();
        let step = |n: &mut usize, open: bool| *n = if open { *n + 1 } else { n.saturating_sub(1) };
        let open = !name.starts_with('/');
        match name.trim_start_matches('/') {
            "p" | "hr" | "table" | "ul" | "ol" | "multicol" => self.end(),
            "center" | "h2" | "h3" => {
                self.end();
                step(&mut self.centred, open);
            }
            "br" | "tr" | "li" => self.para.line(),
            "td" | "th" => self.write(" "),
            "font" if open => self.fonts.push(tag.to_lowercase().contains("red")),
            "font" => drop(self.fonts.pop()),
            "em" | "i" | "cite" => step(&mut self.slanted, open),
            "strong" | "b" => step(&mut self.strong, open),
            "a" if open => self.para.named |= attribute(tag, "name").is_some(),
            // The first letter of a prayer is a picture.
            "img" => {
                let letter = attribute(tag, "alt").unwrap_or_default();
                let letter = html_escape::decode_html_entities(&letter);
                assert!((1..=2).contains(&letter.len()), "picture: {tag}");
                self.write(&letter);
            }
            "a" | "nobr" | "wbr" | "body" | "html" => {}
            other => panic!("prayer book: <{other}>"),
        }
    }
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    find(&re(&format!(r#"(?i)\b{name}\s*=\s*"([^"]*)""#)), tag).map(|m| group(&m, 1).to_owned())
}

/// A page's text, without its comments and the row of buttons at its foot.
fn page(name: &str) -> String {
    let html = sub(&re(r"(?s)<!--.*?-->"), &raw_text(&bcp_file(name)), "");
    let start = re(r"(?i)<body[^>]*>").find(&html).expect("regex").expect("body").end();
    let buttons = html.find("images/buttons").unwrap_or_else(|| panic!("{name}: no buttons"));
    let end = html[..buttons].to_lowercase().rfind("<strong>").expect("start of the buttons");
    let mut html = html[start..end].to_owned();
    for (_, wrong, right) in MISPRINTS.iter().filter(|m| m.0 == name) {
        assert_eq!(html.matches(wrong).count(), 1, "{name}: {wrong}");
        html = html.replace(wrong, right);
    }
    html
}

fn read(html: &str) -> Vec<Para> {
    let mut reader = Reader::default();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        reader.write(&html_escape::decode_html_entities(&fix_dashes(&rest[..at])));
        let end = at + rest[at..].find('>').expect("end of tag");
        reader.tag(&rest[at + 1..end]);
        rest = &rest[end + 1..];
    }
    reader.write(&html_escape::decode_html_entities(&fix_dashes(rest)));
    reader.end();
    reader.paras
}

/// The pages number these as Windows does.
fn fix_dashes(text: &str) -> String {
    text.replace("&#151;", "—").replace("&#148;", "”")
}

fn section(title: &str, group: &str, paras: &[Para]) -> Value {
    let (mut text, mut marks) = (String::new(), Vec::<(usize, usize, u8)>::new());
    for para in paras {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        for (i, style) in para.style.iter().enumerate().filter(|(_, s)| **s > 0) {
            let at = text.len() + i;
            match marks.last_mut() {
                Some(last) if last.1 == at && last.2 == *style => last.1 += 1,
                _ => marks.push((at, at + 1, *style)),
            }
        }
        text.push_str(&para.text);
    }
    assert!(!text.is_empty(), "{title} is empty");
    json!({"title": title, "group": group, "text": text, "marks": marks})
}

// ---------------------------------------------------------- tables of lessons

struct Cell {
    text: String,
}

/// The cells of each row. A lesson such as "2:4", under "Genesis 1:1", becomes "Genesis 2:4".
fn rows(html: &str) -> Vec<Vec<Cell>> {
    let cell = re(r"(?is)<t([dh])([^>]*)>(.*?)(?=</?t[dhr]\b|</table|\z)");
    let link = re(r#"(?is)<a\b([^>]*)>(.*?)</a>"#);
    let span = re(r"(?i)colspan\s*=\s*(\d+)");
    let named = re(r"^(?:[1-3] )?[A-Z][A-Za-z.]*(?: of [A-Za-z ]+?)?(?= \d|$)");
    // "2Peter 1" and "Wisdom1" want a space.
    let joined = re(r"\b([1-3])(?=[A-Z][a-z])|(?<=[a-z]|[a-z]\.)(?=\d)");
    let searched = re(r"^(.+?) \d");
    let garbled = re(r"(\d+:\d+):1-");
    let mut books: HashMap<usize, String> = HashMap::new();
    let mut out = Vec::new();
    for row in split(&re(r"(?i)<tr\b[^>]*>"), html).into_iter().skip(1) {
        let mut cells = Vec::new();
        let mut column = 0;
        for m in find_all(&cell, row) {
            let width = find(&span, group(&m, 2)).map_or(1, |s| group(&s, 1).parse().expect("span"));
            let mut text = String::new();
            let mut last = 0;
            let body = group(&m, 3);
            for a in find_all(&link, body) {
                let whole = a.get(0).expect("match");
                text.push_str(&body[last..whole.start()]);
                last = whole.end();
                // A few are garbled, as "14:24:1-47" for "14:24-47".
                let label = sub(&garbled, &plain(group(&a, 2)), "$1-").replace('+', " ").replace("-999", "");
                let label = sub(&joined, &label, "$1 ");
                let search = attribute(group(&a, 1), "href").and_then(|h| Some(h.split_once("search=")?.1.replace('+', " ")));
                if label.starts_with(|c: char| c.is_ascii_digit()) && !is_match(&named, &label) {
                    let book = search.as_ref().and_then(|s| Some(group(&find(&searched, s)?, 1).to_owned()));
                    // The Apocrypha has no such link, so the column says which book.
                    if let Some(book) = book.or_else(|| books.get(&column).cloned()) {
                        // "Titus 2:11-3:7" and "6 & 7:1" go on in the same book.
                        if !plain(&text).ends_with(['-', '&', ',']) {
                            text.push_str(&format!("{book} "));
                        }
                        books.insert(column, book);
                    }
                } else if let Some(m) = find(&named, &label) {
                    books.insert(column, group(&m, 0).to_owned());
                }
                text.push_str(&label);
            }
            text.push_str(&body[last..]);
            cells.push(Cell { text: sub(&joined, &plain(&text), "$1 ") });
            column += width;
        }
        out.push(cells);
    }
    out
}

fn plain(html: &str) -> String {
    let text = sub(&re(r"(?i)<br\s*/?>"), html, " ");
    let text = sub(&re(r"(?s)<[^>]*>"), &text, "");
    words(&html_escape::decode_html_entities(&fix_dashes(&text)).replace('\u{a0}', " "))
}

/// A table of lessons as a list: a day, then its lessons for each service.
fn lessons(name: &str, html: &str) -> Vec<Para> {
    let table = html.to_lowercase().find("<table").expect("table");
    let mut out = read(&html[..table]);
    let end = html.to_lowercase().rfind("</table>").expect("end of table");
    let mut misplaced = name == "info/cal_1922/advent";
    let services = |t: &str| t.ends_with("Evensong") || matches!(t, "Morning Prayer" | "Evening Prayer" | "Mattins");
    let mut current = Vec::<String>::new();
    for mut row in rows(&html[table..end]) {
        // Two lessons of the first Wednesday in Advent have changed places: Isaiah, Isaiah, Mark, James.
        if misplaced && row.len() == 5 && row[2].text == "Isaiah 8:16-9:7" {
            row.swap(2, 3);
            misplaced = false;
        }
        let filled: Vec<&str> = row.iter().map(|c| c.text.as_str()).filter(|t| !t.is_empty()).collect();
        if filled.is_empty() || filled.iter().all(|t| t.ends_with(" Lesson")) {
            continue;
        }
        let mut para = Para::default();
        let mut write = |text: &str, style: u8| {
            for c in text.chars() {
                if c == '\n' { para.line() } else { para.push(c, style) }
            }
        };
        if filled.iter().filter(|t| services(t)).count() > 1 {
            current = filled.iter().filter(|t| services(t)).map(|t| (*t).to_owned()).collect();
            write(&filled.into_iter().filter(|t| !services(t)).collect::<Vec<_>>().join(" "), BOLD);
        } else {
            // The first cells name the day. The old calendar has the golden number, date, letter and feast.
            let days = if name.starts_with("info/cal_1871") { row.len().saturating_sub(4) } else { 1 };
            let (day, rest) = row.split_at(days);
            let texts = |cells: &[Cell]| -> Vec<String> {
                let text = |c: &Cell| if c.text == "”" { "or".to_owned() } else { c.text.clone() };
                cells.iter().map(text).filter(|t| !t.is_empty()).collect()
            };
            write(&texts(day).join(" · "), BOLD);
            let each = if name.starts_with("info/cal") && !name.ends_with("fixed") { 2 } else { 1 };
            let known = match rest.len() {
                0 => true,
                n if name.starts_with("info/cal") => n == each * current.len(),
                n => matches!(n, 1 | 2 | 4),
            };
            assert!(known, "{name}: {}", filled.join(" | "));
            let mut rest = rest;
            for (i, service) in current.iter().enumerate() {
                // Whatever is left belongs to the last service.
                let take = if i + 1 == current.len() { rest.len() } else { each.min(rest.len()) };
                let listed = texts(&rest[..take]);
                rest = &rest[take..];
                if !listed.is_empty() {
                    write("\n", 0);
                    write(&format!("{service}:"), ITALIC);
                    write(&format!(" {}", listed.join("; ").replace("; or; ", " or ")), 0);
                }
            }
        }
        para.trim();
        if !para.text.is_empty() {
            out.push(para);
        }
    }
    assert!(!misplaced, "{name}: the misplaced lessons");
    // Notes may follow the table.
    out.extend(read(&html[end..]));
    out
}

/// Set out a paragraph that the page draws with braces or in columns.
fn unbrace(page: &str, paras: Vec<Para>) -> Vec<Para> {
    let written = |text: String, style: u8| Para { style: vec![style; text.len()], text, ..Para::default() };
    let mut used = 0;
    let mut out = Vec::new();
    for para in paras {
        let Some((_, start, set)) = BRACED.iter().find(|b| b.0 == page && para.text.starts_with(b.1)) else {
            out.push(para);
            continue;
        };
        used += 1;
        if !set.is_empty() {
            out.push(written((*set).to_owned(), 0));
        } else if start.starts_with("All") || start.starts_with("The") {
            // The heading stands beside each of the two halves of the list.
            let lists: Vec<&str> = para.text.split("{ ").skip(1).map(|l| l.split("\nThe\n").next().unwrap_or(l)).collect();
            assert_eq!(lists.len(), 2, "{page}: {}", para.text);
            if start.starts_with("All") {
                out.push(written("All Sundays in the Year".into(), 0));
            }
            out.push(written(if start.starts_with("All") { "The Days of the Feasts of" } else { "The Evens or Vigils before" }.into(), BOLD));
            out.push(written(lists.join("\n"), 0));
        } else if let Some((list, next)) = para.text.split_once(" A Woman") {
            out.push(written(list.to_owned(), 0));
            out.push(written(format!("A Woman{next}"), ITALIC));
        } else {
            out.push(para);
        }
    }
    assert_eq!(used, BRACED.iter().filter(|b| b.0 == page).count(), "{page}: braces");
    out
}

// ---------------------------------------------------------- the book

const LESSONS: &str = "The Calendar and Lessons";
const DAILY: &str = "Morning and Evening Prayer";
const COLLECTS: &str = "Collects, Epistles and Gospels";
const SERVICES: &str = "Holy Communion and other Services";
const PSALTER: &str = "The Psalter";
const ORDINAL: &str = "The Ordinal";

/// Each page: its group, the page and its title. An empty title is for a page divided by its own headings.
const PARTS: [(&str, &str, &str); 71] = [
    ("Introduction", "intro/preface", "The Preface"),
    ("Introduction", "intro/service", "Concerning the Service of the Church"),
    ("Introduction", "intro/ceremony", "Of Ceremonies"),
    (LESSONS, "info/ruleordering", "Rules to Order the Service"),
    (LESSONS, "info/reading_psalt", "How the Psalter is to be Read"),
    (LESSONS, "info/reading_script", "How the Rest of Scripture is to be Read"),
    (LESSONS, "info/proper_sunday", "Proper Lessons for Sundays"),
    (LESSONS, "info/proper_days", "Proper Lessons for Holy-days"),
    (LESSONS, "info/proper_psalms", "Proper Psalms on Certain Days"),
    (LESSONS, "info/cal_1871/january", "Calendar: January"),
    (LESSONS, "info/cal_1871/february", "Calendar: February"),
    (LESSONS, "info/cal_1871/march", "Calendar: March"),
    (LESSONS, "info/cal_1871/april", "Calendar: April"),
    (LESSONS, "info/cal_1871/may", "Calendar: May"),
    (LESSONS, "info/cal_1871/june", "Calendar: June"),
    (LESSONS, "info/cal_1871/july", "Calendar: July"),
    (LESSONS, "info/cal_1871/august", "Calendar: August"),
    (LESSONS, "info/cal_1871/september", "Calendar: September"),
    (LESSONS, "info/cal_1871/october", "Calendar: October"),
    (LESSONS, "info/cal_1871/november", "Calendar: November"),
    (LESSONS, "info/cal_1871/december", "Calendar: December"),
    (LESSONS, "info/cal_1922/index", "Revised Lessons (1922): Note"),
    (LESSONS, "info/cal_1922/advent", "Revised Lessons (1922): Advent"),
    (LESSONS, "info/cal_1922/xmas", "Revised Lessons (1922): Christmas"),
    (LESSONS, "info/cal_1922/epiphany", "Revised Lessons (1922): Epiphany"),
    (LESSONS, "info/cal_1922/lent", "Revised Lessons (1922): Septuagesima and Lent"),
    (LESSONS, "info/cal_1922/easter", "Revised Lessons (1922): Palm Sunday to Whitsunday"),
    (LESSONS, "info/cal_1922/trinity1", "Revised Lessons (1922): Trinity Sunday to Trinity 6"),
    (LESSONS, "info/cal_1922/trinity2", "Revised Lessons (1922): Trinity 7 to 13"),
    (LESSONS, "info/cal_1922/trinity3", "Revised Lessons (1922): Trinity 14 to 20"),
    (LESSONS, "info/cal_1922/trinity4", "Revised Lessons (1922): Trinity 21 to Advent"),
    (LESSONS, "info/cal_1922/fixed", "Revised Lessons (1922): Holy-days"),
    (LESSONS, "info/tables/rules", "Tables and Rules for Feasts and Fasts"),
    (DAILY, "daily/index", "The Order for Morning and Evening Prayer"),
    (DAILY, "daily/morning", "Morning Prayer"),
    (DAILY, "daily/evening", "Evening Prayer"),
    (DAILY, "daily/athanasian", "The Creed of Saint Athanasius"),
    (DAILY, "daily/litany", "The Litany"),
    (DAILY, "daily/prayers", "Prayers upon Several Occasions"),
    (DAILY, "daily/thanksgivings", "Thanksgivings"),
    (COLLECTS, "communion/xmas", ""),
    (COLLECTS, "communion/lent", ""),
    (COLLECTS, "communion/easter", ""),
    (COLLECTS, "communion/trinity", ""),
    (COLLECTS, "communion/saints", ""),
    (SERVICES, "communion/index", "Holy Communion"),
    (SERVICES, "baptism/index", "Publick Baptism of Infants"),
    (SERVICES, "baptism/private", "Private Baptism of Children"),
    (SERVICES, "baptism/riper", "Baptism of Such as are of Riper Years"),
    (SERVICES, "baptism/catchism", "A Catechism"),
    (SERVICES, "baptism/confirm", "Confirmation"),
    (SERVICES, "occasion/marriage", "Solemnization of Matrimony"),
    (SERVICES, "occasion/sick_visit", "Visitation of the Sick"),
    (SERVICES, "occasion/sick_communion", "Communion of the Sick"),
    (SERVICES, "occasion/burial", "Burial of the Dead"),
    (SERVICES, "occasion/women", "Churching of Women"),
    (SERVICES, "occasion/commination", "A Commination"),
    (PSALTER, "psalter/psalms_1", ""),
    (PSALTER, "psalter/psalms_2", ""),
    (PSALTER, "psalter/psalms_3", ""),
    (PSALTER, "psalter/psalms_4", ""),
    (PSALTER, "psalter/psalms_5", ""),
    ("Prayers at Sea", "misc/sea", "Forms of Prayer to be Used at Sea"),
    (ORDINAL, "ordinal/index", "Preface to the Ordinal"),
    (ORDINAL, "ordinal/deacons", "The Making of Deacons"),
    (ORDINAL, "ordinal/priests", "The Ordering of Priests"),
    (ORDINAL, "ordinal/bishops", "The Consecration of Bishops"),
    ("Accession Service", "state/accession", "Forms of Prayer for the Accession"),
    ("Articles and Table of Kindred", "articles/articles", "Articles of Religion"),
    ("Articles and Table of Kindred", "misc/kindred", "A Table of Kindred and Affinity"),
    (COLLECTS, "communion/readings", "Note on the Collects"),
];

pub fn build(out: &mut Output) -> Value {
    let mut sections = Vec::new();
    let psalm = re(r"^Psalm (\d+)\b");
    let mut last = 0; // the psalm being read, which 119 carries from day to day
    for (group_name, name, title) in PARTS {
        let html = page(name);
        let grid = name.starts_with("info/proper") || name.starts_with("info/cal_1") && !name.ends_with("index");
        let mut paras = unbrace(name, if grid { lessons(name, &html) } else { read(&html) });
        if name == "info/cal_1922/index" || name == "communion/readings" {
            // Then come links to the site's other pages.
            let end = paras.iter().position(|p| p.text.starts_with("[Each page") || p.text.starts_with("Collect, Epistle")).expect("links");
            paras.truncate(end);
        }
        if !title.is_empty() {
            let made = section(title, group_name, &paras);
            let at = if name == "communion/readings" {
                sections.iter().position(|s: &Value| s["group"] == COLLECTS).expect("collects")
            } else {
                sections.len()
            };
            sections.insert(at, made);
            continue;
        }
        let heads: Vec<usize> = (0..paras.len()).filter(|i| paras[*i].centred && paras[*i].strong && paras[*i].named).collect();
        let heads: Vec<usize> = if group_name == PSALTER {
            heads.into_iter().filter(|i| paras[*i].text.starts_with("Day ")).collect()
        } else {
            heads
        };
        assert_eq!(heads.first(), Some(&0), "{name} starts with a heading");
        for (n, start) in heads.iter().enumerate() {
            let body = &paras[start + 1..heads.get(n + 1).copied().unwrap_or(paras.len())];
            let mut title = words(&paras[*start].text).trim_end_matches('.').to_owned();
            if group_name == PSALTER {
                let numbers: Vec<u32> = body.iter().filter_map(|p| Some(group(&find(&psalm, &p.text)?, 1).parse().expect("psalm"))).collect();
                let first = numbers.first().copied().unwrap_or(last);
                assert!(first == last || first == last + 1, "psalm {first} after {last}");
                last = numbers.last().copied().unwrap_or(last);
                let day = title.replace(" Prayer", "").replacen(". ", ", ", 1);
                // Psalm 119 is spread over five services.
                let verse = |p: &str| p.split('\n').filter_map(|l| l.split_once(". ")?.0.parse::<u32>().ok()).collect::<Vec<_>>();
                let verses: Vec<u32> = body.iter().flat_map(|p| verse(&p.text)).collect();
                title = if first == 119 && last == 119 {
                    // The first verse has no number.
                    format!("{day}: Psalm 119:{}–{}", verses[0] - 1, verses[verses.len() - 1])
                } else if first == last { format!("{day}: Psalm {first}") } else { format!("{day}: Psalms {first}–{last}") };
            }
            sections.push(section(&title, group_name, body));
        }
    }
    assert_eq!(last, 150, "psalms");
    println!("Prayer Book: {} sections", sections.len());
    out.dump("books/bcp", json!({"sections": sections}));
    json!({"id": "bcp", "group": "Prayer book", "title": "The Book of Common Prayer (1662)", "author": "Church of England", "year": "1662",
        "licence": "The text now in use, transcribed by Lynda M. Howell (eskimo.com/~lhowell/bcp1662). Public domain in the USA; Crown rights in the UK. The tables for finding Easter are left out."})
}
