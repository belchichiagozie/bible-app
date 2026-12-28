//! What the app remembers on this device: JSON files in its data folder.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const IDENTIFIER: &str = "org.personal.studybible";
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Choose the data folder before anything reads it. Android and the tests need this.
pub fn set_folder(path: PathBuf) {
    FOLDER.set(path).ok();
}

pub fn folder() -> PathBuf {
    FOLDER
        .get_or_init(|| {
            if let Some(path) = std::env::var_os("STUDY_BIBLE_DATA") {
                return path.into();
            }
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            let data = if cfg!(target_os = "macos") {
                home.join("Library/Application Support")
            } else {
                std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
                    .unwrap_or_else(|| home.join(".local/share"))
            };
            data.join(IDENTIFIER)
        })
        .clone()
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct State {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub version: String,
    /// The translation compared, or empty.
    pub second: String,
    pub commentary: String,
    /// The library work open, or empty on the shelf.
    pub work: String,
    pub section: usize,
    /// The section reached in each work.
    pub places: BTreeMap<String, usize>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            book: "JHN".into(),
            chapter: 1,
            verse: 0,
            version: "web".into(),
            second: String::new(),
            commentary: "tyndale".into(),
            work: String::new(),
            section: 0,
            places: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Mark {
    /// "y", "g", "b" or nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hl: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// "JHN.3.16" -> highlight and note, whatever the translation.
pub type Marks = BTreeMap<String, Mark>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub size: f32,
    /// "", "light" or "dark".
    pub theme: String,
    /// Per cent of the window.
    pub panel_width: f32,
    pub panel_hidden: bool,
}

pub const PANEL_WIDTH: f32 = 46.0;

impl Default for Settings {
    fn default() -> Self {
        Self { size: 18.0, theme: String::new(), panel_width: PANEL_WIDTH, panel_hidden: false }
    }
}

/// A missing file gives the default. One that cannot be read is set aside, not overwritten.
pub fn read<T: DeserializeOwned + Default>(name: &str) -> T {
    let path = folder().join(format!("{name}.json"));
    let Ok(text) = fs::read(&path) else { return T::default() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        log::error!("{}: {e}", path.display());
        fs::rename(&path, path.with_extension("damaged.json")).ok();
        T::default()
    })
}

/// Written beside the old file and then moved over it, so a crash cannot leave half a file.
pub fn write<T: Serialize>(name: &str, value: &T) -> io::Result<()> {
    let folder = folder();
    fs::create_dir_all(&folder)?;
    let part = folder.join(format!("{name}.json.part"));
    let mut file = fs::File::create(&part)?;
    io::Write::write_all(&mut file, &serde_json::to_vec(value)?)?;
    file.sync_all()?;
    fs::rename(part, folder.join(format!("{name}.json")))
}

#[derive(Deserialize, Serialize)]
struct Backup {
    marks: serde_json::Map<String, serde_json::Value>,
}

pub fn export(marks: &Marks) -> String {
    let marks = serde_json::to_value(marks).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    serde_json::to_string_pretty(&Backup { marks }).unwrap_or_default()
}

/// The valid notes and highlights in a backup, or `None` if it is not one.
pub fn import(text: &str) -> Option<Marks> {
    let backup: Backup = serde_json::from_str(text).ok()?;
    Some(backup.marks.into_iter().filter_map(|(key, value)| valid(&key, value).map(|mark| (key, mark))).collect())
}

fn valid(key: &str, value: serde_json::Value) -> Option<Mark> {
    let parts: Vec<&str> = key.split('.').collect();
    let [book, chapter, verse] = parts[..] else { return None };
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mark: Mark = serde_json::from_value(value).ok()?;
    let good = crate::library::is_book(book)
        && number(chapter)
        && number(verse)
        && matches!(mark.hl.as_str(), "" | "y" | "g" | "b");
    good.then_some(mark)
}

/// Carry over what the earlier version of the app kept in its web view (macOS only), the first time
/// this version runs. The old copy is only read.
pub fn adopt_old_data() {
    if !cfg!(target_os = "macos") || ["marks", "state", "settings"].iter().any(|n| folder().join(format!("{n}.json")).exists()) {
        return;
    }
    let Some(home) = std::env::var_os("HOME") else { return };
    let site = Path::new(&home).join("Library/WebKit").join(IDENTIFIER).join("WebsiteData/Default");
    let below = |path: PathBuf| fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path());
    let databases = below(site).flat_map(below).map(|p| p.join("LocalStorage/localstorage.sqlite3"));
    for database in databases.filter(|p| p.is_file()) {
        let item = |key: &str| old_item(&database, key);
        if item("state").is_none() && item("marks").is_none() {
            continue;
        }
        let marks = item("marks").and_then(|text| import(&format!("{{\"marks\":{text}}}")));
        let state: Option<State> = item("state").and_then(|text| serde_json::from_str(&text).ok());
        let settings: Option<Settings> = item("settings").and_then(|text| serde_json::from_str(&text).ok());
        let saved = marks.map_or(Ok(()), |m| write("marks", &m))
            .and_then(|()| state.map_or(Ok(()), |s| write("state", &s)))
            .and_then(|()| settings.map_or(Ok(()), |s| write("settings", &s)));
        if let Err(e) = saved {
            log::error!("could not carry over the old notes: {e}");
        }
        return;
    }
}

/// One value from the web view's storage, read with the sqlite3 program that comes with macOS.
fn old_item(database: &Path, key: &str) -> Option<String> {
    let output = std::process::Command::new("/usr/bin/sqlite3")
        .arg("-readonly")
        .arg(database)
        .arg(format!("SELECT hex(value) FROM ItemTable WHERE key = '{key}';"))
        .output()
        .ok()?;
    let hex = String::from_utf8(output.stdout).ok()?;
    let hex = hex.trim();
    if hex.is_empty() {
        return None;
    }
    // UTF-16, little-endian: four hexadecimal digits a unit, the low byte first.
    let units: Option<Vec<u16>> = hex
        .as_bytes()
        .chunks(4)
        .map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok().map(u16::swap_bytes))
        .collect();
    String::from_utf16(&units?).ok()
}
