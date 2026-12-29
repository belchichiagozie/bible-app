//! Reading plans: text files the reader adds, kept on this device and never part of the app.
//!
//! ```text
//! title: Bread 2027
//! notice: Copyright …
//! 2027-01-06 [Epiphany] Psalm 46; Joshua 1v10–18; Matthew 2v1–12
//! ```
use crate::{library, refs, store};
use regex::Regex;
use std::{
    collections::BTreeMap,
    fs, io,
    ops::RangeInclusive,
    path::PathBuf,
    sync::LazyLock,
};

// ---------------------------------------------------------- dates

/// A date, counted in days from 1 January 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(pub i64);

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

impl Day {
    /// Today where the reader is.
    pub fn today() -> Self {
        // SAFETY: `time` accepts null, and `localtime_r` writes only to `local`, which all zeros is valid for.
        let local = unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut local: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut local);
            local
        };
        Self::count(local.tm_year as i64 + 1900, local.tm_mon as i64 + 1, local.tm_mday as i64)
    }

    /// Years are counted from March, so that a leap day comes last.
    fn count(year: i64, month: i64, day: i64) -> Self {
        let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
        Self(year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (153 * month + 2) / 5 + day - 719_469)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.splitn(3, '-').map(|p| p.parse::<i64>().ok());
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || day < 1 {
            return None;
        }
        let found = Self::count(year, month, day);
        (found.parts() == (year, month, day)).then_some(found)
    }

    fn parts(self) -> (i64, i64, i64) {
        let mut year = 1970 + self.0.div_euclid(366);
        while Self::count(year + 1, 1, 1) <= self {
            year += 1;
        }
        let month = (1..=12).rev().find(|m| Self::count(year, *m, 1) <= self).unwrap_or(1);
        (year, month, self.0 - Self::count(year, month, 1).0 + 1)
    }

    /// "Friday 1 January 2027"
    pub fn long(self) -> String {
        let (year, month, day) = self.parts();
        format!("{} {day} {} {year}", WEEKDAYS[(self.0 + 4).rem_euclid(7) as usize], MONTHS[month as usize - 1])
    }

    /// "2027-01-01"
    pub fn key(self) -> String {
        let (year, month, day) = self.parts();
        format!("{year}-{month:02}-{day:02}")
    }
}

// ---------------------------------------------------------- passages

/// Chapter and verse.
type Verse = (u32, u32);

/// Some verses of one book, such as "Acts 2v14, 22–32".
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    /// As the plan has it.
    pub label: String,
    pub book: &'static str,
    parts: Vec<RangeInclusive<Verse>>,
}

const END: u32 = u32::MAX;

impl Passage {
    pub fn parse(label: &str) -> Option<Self> {
        static PART: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^([0-9]+)(?:[v:.]([0-9]+))?[a-c]?(?:\s*[-‐–—]\s*([0-9]+)(?:[v:.]([0-9]+))?[a-c]?)?$").expect("part")
        });
        static BOOK: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^((?:[1-3]\s*)?[A-Za-z][A-Za-z .]*?)\s*([0-9].*)?$").expect("book"));
        let label = label.trim();
        let whole = BOOK.captures(label)?;
        let first = whole.get(2).map_or("", |m| m.as_str());
        let book = refs::parse(&format!("{} 1", &whole[1]))?.book;
        let chapters = library::book(book).chapters;
        // Only a short book is named without a chapter, and then a bare number is a verse.
        let short = chapters == 1;
        if first.is_empty() {
            return short.then(|| Self { label: label.to_owned(), book, parts: vec![(1, 0)..=(1, END)] });
        }
        let mut parts = Vec::new();
        let mut inside = short.then_some(1); // the chapter that bare numbers are verses of
        for part in first.split([',', ';']) {
            let m = PART.captures(part.trim())?;
            let number = |i: usize| m.get(i).map(|n| n.as_str().parse::<u32>()).transpose().ok();
            let (a, b, c, d) = (number(1)??, number(2)?, number(3)?, number(4)?);
            let start = match (b, inside) {
                (Some(verse), _) => (a, verse),
                (None, Some(chapter)) => (chapter, a),
                (None, None) => (a, 0),
            };
            let end = match (c, d) {
                (Some(chapter), Some(verse)) => (chapter, verse),
                (Some(n), None) if start.1 > 0 => (start.0, n),
                (Some(chapter), None) => (chapter, END),
                (None, _) if start.1 > 0 => start,
                (None, _) => (start.0, END),
            };
            if start > end || start.0 == 0 || end.0 > chapters {
                return None;
            }
            inside = (end.1 != END).then_some(end.0);
            parts.push(start..=end);
        }
        Some(Self { label: label.to_owned(), book, parts })
    }

    pub fn start(&self) -> refs::Ref {
        let (chapter, verse) = *self.parts[0].start();
        // A reading from the top of a chapter opens there, with no verse chosen.
        refs::Ref { book: self.book, chapter, verse: if verse == 1 { 0 } else { verse } }
    }

    pub fn has(&self, chapter: u32, verse: u32) -> bool {
        self.parts.iter().any(|p| p.contains(&(chapter, verse)))
    }

    /// The last verse named in this chapter, if the plan names one there.
    pub fn ends(&self, chapter: u32) -> Option<u32> {
        self.parts.iter().map(|p| *p.end()).filter(|e| e.0 == chapter && e.1 != END).map(|e| e.1).max()
    }

    pub fn reaches(&self, book: &str, chapter: u32) -> bool {
        self.book == book && self.parts.iter().any(|p| (p.start().0..=p.end().0).contains(&chapter))
    }
}

// ---------------------------------------------------------- plans

#[derive(Clone, Debug, PartialEq)]
pub struct Readings {
    /// What the day is called, such as "Epiphany", or nothing.
    pub name: String,
    pub passages: Vec<Passage>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub file: String,
    pub title: String,
    pub notice: String,
    pub days: BTreeMap<Day, Readings>,
}

/// The plan, or what is wrong with it. A mistake is not passed over, or readings would go missing unseen.
pub fn parse(file: &str, text: &str) -> Result<Plan, String> {
    let title = file.strip_suffix(".txt").unwrap_or(file).to_owned();
    let mut plan = Plan { file: file.to_owned(), title, ..Default::default() };
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(title) = line.strip_prefix("title:") {
            plan.title = title.trim().to_owned();
            continue;
        }
        if let Some(notice) = line.strip_prefix("notice:") {
            plan.notice = notice.trim().to_owned();
            continue;
        }
        let wrong = |what: &str| format!("line {}: {what}", i + 1);
        let (date, rest) = line.split_once(' ').unwrap_or((line, ""));
        let day = Day::parse(date).ok_or_else(|| wrong(&format!("“{date}” is not a date such as 2027-01-31")))?;
        let (name, rest) = match rest.trim().strip_prefix('[') {
            Some(rest) => rest.split_once(']').ok_or_else(|| wrong("the name of the day has no closing bracket"))?,
            None => ("", rest),
        };
        let passage = |label: &str| Passage::parse(label).ok_or_else(|| wrong(&format!("“{}” is not a reading", label.trim())));
        let passages = rest.split(';').map(passage).collect::<Result<Vec<_>, _>>()?;
        if plan.days.insert(day, Readings { name: name.trim().to_owned(), passages }).is_some() {
            return Err(wrong(&format!("{date} is there twice")));
        }
    }
    if plan.days.is_empty() { Err("it has no days".into()) } else { Ok(plan) }
}

pub fn is_plan(name: &str) -> bool {
    name.to_lowercase().ends_with(".txt")
}

pub fn folder() -> PathBuf {
    store::folder().join("plans")
}

/// A plain text file name inside the folder; anything that could leave it is refused.
fn path(name: &str) -> io::Result<PathBuf> {
    if name.starts_with('.') || name.contains(['/', '\\']) || !is_plan(name) {
        return Err(io::Error::other(format!("not a reading plan file name: {name}")));
    }
    Ok(folder().join(name))
}

/// The plans on this device, in order of name. One that cannot be read is left out.
pub fn list() -> Vec<Plan> {
    let entries = fs::read_dir(folder()).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries.filter_map(|e| e.file_name().into_string().ok()).collect();
    names.sort();
    let read = |name: &String| {
        let text = fs::read_to_string(path(name).ok()?).ok()?;
        parse(name, &text).map_err(|e| log::error!("{name}: {e}")).ok()
    };
    names.iter().filter_map(read).collect()
}

/// Check a plan and keep it. Gives its title back.
pub fn add(name: &str, text: &str) -> Result<String, String> {
    let plan = parse(name, text)?;
    let save = || {
        let path = path(name)?;
        fs::create_dir_all(folder())?;
        fs::write(path, text)
    };
    save().map_err(|e: io::Error| e.to_string())?;
    Ok(plan.title)
}

pub fn remove(name: &str) -> io::Result<()> {
    fs::remove_file(path(name)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_count_and_read_back() {
        assert_eq!(Day::parse("1970-01-01"), Some(Day(0)));
        assert_eq!(Day::parse("2027-01-01").unwrap().long(), "Friday 1 January 2027");
        assert_eq!(Day::parse("2028-02-29").unwrap().long(), "Tuesday 29 February 2028");
        for n in 0..60_000 {
            assert_eq!(Day::parse(&Day(n).key()), Some(Day(n)), "{n}");
        }
        for wrong in ["2027-02-29", "2027-13-01", "2027-01-00", "2027-01", "soon"] {
            assert_eq!(Day::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn passages_hold_the_right_verses() {
        let has = |label: &str, inside: &[Verse], outside: &[Verse]| {
            let passage = Passage::parse(label).unwrap_or_else(|| panic!("{label}"));
            for v in inside {
                assert!(passage.has(v.0, v.1), "{label} has {v:?}");
            }
            for v in outside {
                assert!(!passage.has(v.0, v.1), "{label} lacks {v:?}");
            }
        };
        has("Psalm 90", &[(90, 1), (90, 17)], &[(89, 1), (91, 1)]);
        has("Genesis 17v1–16", &[(17, 1), (17, 16)], &[(17, 17), (16, 1)]);
        has("Jonah 3v1–4v11", &[(3, 1), (3, 10), (4, 11)], &[(2, 10)]);
        has("Acts 2v14, 22–32", &[(2, 14), (2, 22), (2, 32)], &[(2, 15), (2, 33)]);
        has("Micah 4v1–5, 5v2–4", &[(4, 5), (5, 2)], &[(4, 6), (5, 1), (5, 5)]);
        has("Ruth 3-4:17", &[(3, 1), (3, 18), (4, 17)], &[(4, 18)]);
        has("Obadiah 15–21", &[(1, 15), (1, 21)], &[(1, 14)]);
        has("3 John 1–15", &[(1, 1)], &[]);
        has("Philemon", &[(1, 1), (1, 25)], &[]);
        has("1 Cor. 1v17–31", &[(1, 17)], &[(1, 16)]);
        for wrong in ["Wisdom 1v1", "John", "John 22", "John 3v5–2", "John 3v", "3v16", ""] {
            assert_eq!(Passage::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn mistakes_in_a_plan_are_named() {
        let plan = parse("Mine.txt", "# mine\ntitle: My plan\n2027-01-06 [Epiphany] Psalm 46; Matthew 2:1-12\n").unwrap();
        let day = &plan.days[&Day::parse("2027-01-06").unwrap()];
        assert_eq!((plan.title.as_str(), day.name.as_str(), day.passages.len()), ("My plan", "Epiphany", 2));
        assert!(parse("a.txt", "2027-01-06 Psalm 46; Jhon 2v1").unwrap_err().contains("line 1: “Jhon 2v1”"));
        assert!(parse("a.txt", "2027-01-06").is_err());
        assert!(parse("a.txt", "shopping list").is_err());
        assert!(path("../a.txt").is_err());
    }
}
