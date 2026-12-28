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

pub fn run() {
    let raw = crate::root().join("content-raw");
    fs::create_dir_all(&raw).expect("create content-raw/");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .user_agent("study-bible-fetch/1.0")
        .build()
        .into();
    for (name, pattern, id) in SOURCES {
        let dest = raw.join(name);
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
