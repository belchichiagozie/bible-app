//! Download the freely licensed source texts. Files already present are kept, so it is safe to re-run.
use std::{fs, io, time::Duration};

const HELLOAO: &str = "https://bible.helloao.org/api/c/{}/complete.json";
const PG: &str = "https://www.gutenberg.org/cache/epub/{}/pg{}.txt";
const CREEDS: &str = "https://raw.githubusercontent.com/NonlinearFruit/Creeds.json/master/creeds/{}.json";

const SOURCES: [(&str, &str, &str); 20] = [
    ("webbe_usfm.zip", "https://ebible.org/Scriptures/eng-webbe_usfm.zip", ""),
    ("kjv_usfm.zip", "https://ebible.org/Scriptures/eng-kjv2006_usfm.zip", ""),
    ("tyndale.json", HELLOAO, "tyndale"),
    ("matthew-henry.json", HELLOAO, "matthew-henry"),
    ("john-calvin.json", HELLOAO, "john-calvin"),
    ("jfb.json", HELLOAO, "jamieson-fausset-brown"),
    ("geneva.json", HELLOAO, "geneva"),
    ("gill.json", HELLOAO, "john-gill"),
    ("keil-delitzsch.json", HELLOAO, "keil-delitzsch"),
    ("tsk.json", HELLOAO, "tsk"),
    ("knox-history.txt", PG, "48250"),
    ("luther-galatians.txt", PG, "1549"),
    ("institutes-1.txt", PG, "45001"),
    ("institutes-2.txt", PG, "64392"),
    ("westminster-confession.json", CREEDS, "westminster_confession_of_faith"),
    ("westminster-larger.json", CREEDS, "westminster_larger_catechism"),
    ("westminster-shorter.json", CREEDS, "westminster_shorter_catechism"),
    ("baptist-1689.json", CREEDS, "london_baptist_1689"),
    ("schaff-creeds-3.xml", "https://ccel.org/ccel/s/schaff/creeds3.xml", ""),
    (
        "articles-1863.html",
        "https://en.wikisource.org/wiki/Book_of_Common_Prayer_(1863)/Articles_of_Religion",
        "",
    ),
];

const BCP: &str = "https://www.eskimo.com/~lhowell/bcp1662/{}.html";

/// The pages of the 1662 Book of Common Prayer, in the order of the book.
pub const BCP_PAGES: [&str; 71] = [
    "intro/preface", "intro/service", "intro/ceremony", "info/ruleordering", "info/reading_psalt",
    "info/reading_script", "info/proper_sunday", "info/proper_days", "info/proper_psalms",
    "info/cal_1871/january", "info/cal_1871/february", "info/cal_1871/march", "info/cal_1871/april",
    "info/cal_1871/may", "info/cal_1871/june", "info/cal_1871/july", "info/cal_1871/august",
    "info/cal_1871/september", "info/cal_1871/october", "info/cal_1871/november", "info/cal_1871/december",
    "info/cal_1922/index", "info/cal_1922/advent", "info/cal_1922/xmas", "info/cal_1922/epiphany",
    "info/cal_1922/lent", "info/cal_1922/easter", "info/cal_1922/trinity1", "info/cal_1922/trinity2",
    "info/cal_1922/trinity3", "info/cal_1922/trinity4", "info/cal_1922/fixed", "info/tables/rules",

    "daily/index", "daily/morning", "daily/evening", "daily/athanasian", "daily/litany",
    "daily/prayers", "daily/thanksgivings", "communion/readings", "communion/xmas", "communion/lent",
    "communion/easter", "communion/trinity", "communion/saints", "communion/index", "baptism/index",
    "baptism/private", "baptism/riper", "baptism/catchism", "baptism/confirm", "occasion/marriage",
    "occasion/sick_visit", "occasion/sick_communion", "occasion/burial", "occasion/women",
    "occasion/commination", "psalter/psalms_1", "psalter/psalms_2", "psalter/psalms_3", "psalter/psalms_4",
    "psalter/psalms_5", "misc/sea", "ordinal/index", "ordinal/deacons", "ordinal/priests", "ordinal/bishops",
    "state/accession", "articles/articles", "misc/kindred",
];

/// Where a page of the prayer book is kept, inside content-raw/.
pub fn bcp_file(page: &str) -> String {
    format!("bcp1662/{}.html", page.replace('/', "-"))
}

pub fn run() {
    let raw = crate::root().join("content-raw");
    fs::create_dir_all(raw.join("bcp1662")).expect("create content-raw/");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .user_agent("study-bible-fetch/1.0")
        .build()
        .into();
    let works = SOURCES.map(|(name, pattern, id)| (name.to_owned(), pattern, id));
    for (name, pattern, id) in works.into_iter().chain(BCP_PAGES.map(|page| (bcp_file(page), BCP, page))) {
        let dest = raw.join(&name);
        if dest.exists() {
            println!("have  {name}");
            continue;
        }
        let url = pattern.replace("{}", id);
        println!("fetch {name}  <- {url}");
        // A part-file, so that a broken download is not taken for a finished one.
        let part = raw.join(format!("{name}.part"));
        let mut response = agent.get(&url).call().unwrap_or_else(|e| panic!("{url}: {e}"));
        let mut file = fs::File::create(&part).expect("create file");
        io::copy(&mut response.body_mut().as_reader(), &mut file).unwrap_or_else(|e| panic!("{url}: {e}"));
        fs::rename(&part, &dest).expect("rename finished download");
        println!("      {} bytes", fs::metadata(&dest).expect("downloaded file").len());
    }
}
