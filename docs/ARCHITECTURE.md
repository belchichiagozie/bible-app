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
| `manifest.json` | `{books:[{id,name,chapters}], commentaries:[{id,group,title,licence,books}], library:[{id,group,title,author,year,licence}]}` |
| `bible/<BOOK>.json` (WEB), `kjv/<BOOK>.json` | `{"1": {p:[{k,l,r:[[verse,text]]}], n:[[verse,footnote]]}}` |
| `comm/<id>/<BOOK>.json` | `{i: intro, c:{"1":{i, v:[[verse,text]]}}}` |
| `books/<id>.json` | `{notesTitle?, sections:[{title, group?, text, notes?, ref?}]}` |
| `cited/<BOOK>.json` | `{chapter: {verse: [[work, section, label, paragraph, text to mark]]}}` |

In a chapter, `k` is `p` (prose), `q` (poetry) or `h` (heading, verse 0) and `l` is the indent
level. A verse can have runs in several paragraphs, so collect them all (`verseText`). Counting
runs does not count verses.

**The WEB is load-bearing.** Besides being a translation, `bible/` supplies book names, the
paragraph layout for XML translations (`layOut`, since those files have no paragraphs) and the
verse count used to label commentary ranges.

A commentary entry covers its verse up to the next entry.

In the manifest, a confession's `cites` is the number of references found in it; 0 means the copy
gives none. The build prints references to verses that do not exist (misprints in the source).

## Translations

`state.version` is `kjv`, `web` or an XML file name. The file name minus `English…Bible.xml`
is the label. Expected layout:

    <bible translation="…"><testament><book number="1"><chapter number="1"><verse number="1">

Empty and `***` verses are skipped. Psalm titles written in capitals inside verse 1 are split
into headings. The root `status` or `translation` attribute is shown as the copyright notice.

On macOS the folder is `~/Library/Application Support/org.personal.studybible/translations`.
The window sets `dragDropEnabled: false` so that HTML drag-and-drop receives files.

`state.second` is the translation being compared, or empty. `comparison()` then draws one row per
verse (`byVerse`), side by side or stacked by a container query on `#reader`. Paragraphs are split
at verses there. Search uses `state.version` only; Copy uses the translation that was tapped.

## Search

`parseQuery` turns a query into one regular expression per word or quoted phrase, and `locate`
finds where they stand closest together. Both the snippet and `reveal`, which marks and scrolls to
the match, use it. `reveal` reads only elements with the class `source`, so give that class to any
new block of source text. Marks are made by splitting text nodes, never from HTML.

## Back

All jumps go through `go()`, which pushes an entry on the browser's `history`, so Android's Back
gesture should follow it too. Each entry holds `{depth, from, place}`; `place` (passage, scroll,
study tab, phone pane) is filled in on leaving. A run of page turns shares one entry, marked
`turning`, so Back returns to where the run began. The trail is not kept when the app closes.

## Study panel

Above 800px the panel can be hidden (`showPanel`) and resized by dragging `#divider`
(`resizePanel`, a percentage of the window, kept usable by the `clamp` in `style.css`).
`holdPlace` keeps the top verse still while the text reflows. Searching shows the panel again.
Phones ignore all this and use the footer buttons.

## State on the device

| Key | Contents |
|---|---|
| `localStorage.state` | book, chapter, verse, translation, compared translation, commentary, library position |
| `localStorage.marks` | `{"JHN.3.16": {hl: "y"|"g"|"b", note}}`, independent of translation |
| `localStorage.settings` | text size, theme, panel width, panel hidden |

The notes backup exports `marks` only.

## Adding content

- **Commentary from bible.helloao.org:** add it to `SOURCES` in `fetch_content.py` and to
  `COMMENTARIES` in `build_content.py`. The app picks it up from the manifest.
- **Library work:** write a `build_x()` that dumps `books/x.json`, and add it to `library` in
  `main()`, with a `group`. The Library shelf and the menus show groups in the order they first
  appear; a new group needs no app change.
- **Confession:** `build_confessions()`. Creeds.json files go through `build_chapters` or
  `build_questions`. Check each text's translation first: that project calls everything public
  domain, but its Heidelberg and Belgic are modern versions with no translator named, so the app
  uses Schaff's. `MISPRINTS` lists corrections to the digital copies.

`state.work` is empty on the shelf. `state.places` remembers the section reached in each work.

Treasury of Scripture Knowledge has its own reference abbreviations (`Jud` is Judges there),
handled by `tskLine` in `app.js`.
