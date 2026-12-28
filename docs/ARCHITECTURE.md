# Architecture

## Pipeline

    fetch_content.py  ->  content-raw/     downloaded sources (ignored by Git)
    build_content.py  ->  ui/data/         JSON the app reads (ignored by Git)
    cargo tauri build ->  app              embeds all of ui/

GitHub Actions (`.github/workflows/build.yml`, manual trigger) runs the same steps to make an
AppImage, a DMG and a debug arm64 APK.

## Files

| File | Role |
|---|---|
| `ui/app.js` | All UI: reader, commentary, library, notes, search, navigation, settings |
| `ui/translations.js` | Parses XML Bibles; stores them (Rust commands, or IndexedDB in a browser) |
| `ui/index.html`, `ui/style.css` | Layout, themes; one breakpoint at 800px |
| `src-tauri/src/lib.rs` | Five commands for the translations folder; file names are validated |
| `src-tauri/capabilities/default.json` | Permissions: dialog, and writing the notes backup |
| `scripts/build_content.py` | USFM, commentary JSON and Gutenberg text converters |

## Data

Book IDs are the 66 USFM codes (`GEN` … `REV`), in order. XML files number them 1–66.

| Path under `ui/data/` | Shape |
|---|---|
| `manifest.json` | `{books:[{id,name,chapters}], commentaries:[{id,title,licence,books}], library:[{id,title,licence}]}` |
| `bible/<BOOK>.json` (WEB), `kjv/<BOOK>.json` | `{"1": {p:[{k,l,r:[[verse,text]]}], n:[[verse,footnote]]}}` |
| `comm/<id>/<BOOK>.json` | `{i: intro, c:{"1":{i, v:[[verse,text]]}}}` |
| `books/<id>.json` | `{sections:[{title, group?, text, notes?, ref?}]}` |

In a chapter, `k` is `p` (prose), `q` (poetry) or `h` (heading, verse 0) and `l` is the indent
level. A verse can have runs in several paragraphs, so collect them all (`verseText`). Counting
runs does not count verses.

**The WEB is load-bearing.** Besides being a translation, `bible/` supplies book names, the
paragraph layout for XML translations (`layOut`, since those files have no paragraphs) and the
verse count used to label commentary ranges.

A commentary entry covers its verse up to the next entry.

## Translations

`state.version` is `kjv`, `web` or an XML file name. The file name minus `English…Bible.xml`
is the label. Expected layout:

    <bible translation="…"><testament><book number="1"><chapter number="1"><verse number="1">

Empty and `***` verses are skipped. Psalm titles written in capitals inside verse 1 are split
into headings. The root `status` or `translation` attribute is shown as the copyright notice.

On macOS the folder is `~/Library/Application Support/org.personal.studybible/translations`.
The window sets `dragDropEnabled: false` so that HTML drag-and-drop receives files.

## State on the device

| Key | Contents |
|---|---|
| `localStorage.state` | book, chapter, verse, translation, commentary, library position |
| `localStorage.marks` | `{"JHN.3.16": {hl: "y"|"g"|"b", note}}`, independent of translation |
| `localStorage.settings` | text size, theme |

The notes backup exports `marks` only.

## Adding content

- **Commentary from bible.helloao.org:** add it to `SOURCES` in `fetch_content.py` and to
  `COMMENTARIES` in `build_content.py`. The app picks it up from the manifest.
- **Library work:** write a `build_x()` that dumps `books/x.json`, and add it to `library` in
  `main()`.

Treasury of Scripture Knowledge has its own reference abbreviations (`Jud` is Judges there),
handled by `tskLine` in `app.js`.
