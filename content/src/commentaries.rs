//! Commentaries from the Free Use Bible API.
use crate::{CODES, Output, raw, text::*};
use serde_json::{Map, Value, json};

const PD: &str = "Public domain.";
const COMMENTARIES: [(&str, &str, &str, &str, &str); 8] = [
    ("tyndale", "Study notes", "Tyndale Open Study Notes", "tyndale.json",
     "Tyndale Open Study Notes © Tyndale House Publishers. CC BY-SA 4.0. Converted to JSON by the Free Use Bible API and reformatted for this app."),
    ("henry", "Commentaries", "Matthew Henry", "matthew-henry.json", PD),
    ("calvin", "Commentaries", "Calvin's Commentaries", "john-calvin.json", "Public domain (Calvin Translation Society)."),
    ("jfb", "Commentaries", "Jamieson, Fausset & Brown", "jfb.json", PD),
    ("geneva", "Study notes", "Geneva Bible Notes", "geneva.json", PD),
    ("gill", "Commentaries", "John Gill", "gill.json", PD),
    ("kd", "Commentaries", "Keil & Delitzsch (Old Testament)", "keil-delitzsch.json", PD),
    ("tsk", "Cross-references", "Treasury of Scripture Knowledge (cross-references)", "tsk.json", PD),
];

/// All text inside a content node.
fn flat(node: &Value) -> String {
    match node {
        Value::String(s) => s.clone(),
        Value::Array(list) => list.iter().map(flat).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"),
        Value::Object(map) => ["text", "content", "heading"]
            .iter()
            .filter_map(|key| map.get(*key))
            .find(|v| match v {
                Value::Null | Value::Bool(false) => false,
                Value::String(s) => !s.is_empty(),
                Value::Array(a) => !a.is_empty(),
                _ => true,
            })
            .map(flat)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// The resources for the manifest, and Tyndale's people and places.
pub fn build(out: &mut Output) -> (Vec<Value>, Vec<Value>) {
    // Footnote markers whose footnotes the source does not supply.
    let marker = re(r" ?(?:\{[a-z]{1,2}\}|\[\d+\])");
    let tidy = |text: &str| sub(&marker, text, "").trim().to_owned();
    let (mut resources, mut profiles) = (Vec::new(), Vec::new());
    for (id, group, title, file, licence) in COMMENTARIES {
        let data: Value = serde_json::from_slice(&raw(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let mut present = Vec::new();
        for book in data["books"].as_array().expect("books") {
            let code = book["id"].as_str().expect("book id");
            if !CODES.contains(&code) {
                continue;
            }
            let mut chapters = Map::new();
            for item in book["chapters"].as_array().expect("chapters") {
                let chapter = &item["chapter"];
                let verses: Vec<Value> = chapter["content"]
                    .as_array()
                    .expect("content")
                    .iter()
                    .map(|c| (c.get("number").and_then(Value::as_u64).unwrap_or(0), flat(c)))
                    .filter(|(_, text)| !text.is_empty())
                    .map(|(number, text)| json!([number, tidy(&text)]))
                    .collect();
                chapters.insert(
                    chapter["number"].to_string(),
                    json!({"i": tidy(&flat(&chapter["introduction"])), "v": verses}),
                );
            }
            out.dump(format!("comm/{id}/{code}"), json!({"i": tidy(&flat(&book["introduction"])), "c": chapters}));
            present.push(code.to_owned());
        }
        resources.push(json!({"id": id, "group": group, "title": title, "licence": licence, "books": present}));
        if id == "tyndale" {
            for p in data["profiles"].as_array().into_iter().flatten() {
                let subject = p["subject"].as_str().expect("subject");
                let text = flat(&p["content"]);
                let text = text.strip_prefix(subject).unwrap_or(&text).trim();
                profiles.push(json!({"title": subject, "text": text}));
            }
        }
    }
    (resources, profiles)
}
