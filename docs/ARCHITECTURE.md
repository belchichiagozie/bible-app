# Architecture

## Pipeline

    content fetch  ->  content-raw/        downloaded sources (ignored by Git)
    content build  ->  data/content.pack   everything the app reads (ignored by Git)
    package mac    ->  the app             embeds the pack

`data/json/` holds the same texts unpacked, for reading by eye. The pack is an index and one
Brotli-compressed piece for each JSON file, so a chapter is unpacked only when it is needed.

GitHub Actions (`.github/workflows/build.yml`, manual trigger) runs the same steps to make an
AppImage, a DMG and an arm64 APK.

## Files

| File | Role |
|---|---|
| `src/app.rs` | The window: navigation, Back, header, study panel, notes, settings |
| `src/pages.rs` | Turns the texts into blocks: reader, commentary, library, notes, results |
| `src/doc.rs` | Lays out and draws those blocks: links, folds, marks, scrolling, Hebrew order |
| `src/theme.rs` | Colours and fonts (from the device; none are bundled but egui's own) |
| `src/library.rs` | Reads the pack; the types of the texts |
| `src/refs.rs`, `src/find.rs`, `src/search.rs` | References; matching; searching |
| `src/translations.rs` | Parses XML Bibles and keeps them in the translations folder |
| `src/plan.rs` | Reading plans: dates, passages, and the plan files the user adds |
| `src/store.rs` | Saved state, notes and settings; the backup; carrying over old notes |
| `src/windows.rs` | The Mac's windows: opening, closing, and passing menu choices to the front one |
| `src/menu.rs` | The Mac's menu bar: About, Settings, import, export, restore, study panel |
| `src/platform.rs`, `src/android.rs` | File dialogs and clipboard; Android's equivalents |
| `content/` | Downloads and converts the sources (USFM, commentary JSON, Gutenberg text) |
| `package/` | Builds the Mac app, disk image, AppImage and APK |
| `packaging/` | Icons, all drawn from `icon.svg` |

## Data

Book IDs are the 66 USFM codes (`GEN` … `REV`), in order. XML files number them 1–66.

| Path under `data/json/` | Shape |
|---|---|
| `manifest.json` | `{books:[{id,name,chapters}], commentaries:[{id,group,title,licence,books}], library:[{id,group,title,author,year,licence}]}` |
| `bible/<BOOK>.json` (WEB), `kjv/<BOOK>.json` | `{"1": {p:[{k,l,r:[[verse,text]]}], n:[[verse,footnote]]}}` |
| `comm/<id>/<BOOK>.json` | `{i: intro, c:{"1":{i, v:[[verse,text]]}}}` |
| `books/<id>.json` | `{notesTitle?, sections:[{title, group?, text, marks?, notes?, ref?}]}`. `marks` are `[from, to, kind]`, in bytes of the text: 1 red, 2 italic, 4 bold, added together |
| `cited/<BOOK>.json` | `{chapter: {verse: [[work, section, label, paragraph, text to mark]]}}` |

In a chapter, `k` is `p` (prose), `q` (poetry) or `h` (heading, verse 0) and `l` is the indent
level. A verse can have runs in several paragraphs, so collect them all (`verse_text`). Counting
runs does not count verses.

**The WEB is load-bearing.** Besides being a translation, `bible/` supplies book names, the
paragraph layout for XML translations (`lay_out`, since those files have no paragraphs) and the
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
XML files can also be dropped on the window. Android has no file picker without Java, so there a
file is opened with, or shared to, Study Bible, which starts a second activity that takes it in and brings the first forward.

## Android's activity and screen

- Android starts at `study_bible_on_create`, which replaces android-activity's `onDestroy`. That one waits for
  `android_main` to return, which winit never causes, so the app would freeze. Ours ends the process, and
  opens the app again if Android was only rebuilding the activity.
- `describe_screen` gives egui the area clear of the system bars and keyboard, and the phone's theme. `App::ui` draws inside
  that area, as egui's root `Ui` covers the whole screen.
- With a touch screen, text takes clicks but not drags (`by_touch` in `doc.rs`). Otherwise it would take the drag that scrolls.

`state.second` is the translation being compared, or empty. `pages::reader` then makes one row per
verse (`by_verse`), which `doc.rs` sets side by side, or stacks when the pane is narrow. Paragraphs are split
at verses there. Search uses `state.version` only; Copy uses the translation that was tapped.

## Reading plans

A plan is a text file in `plans/`, beside `translations/`, added in the same ways. Like translations, plans
are the user's own and are never committed or bundled: *Bread 2027* is copyright Bridgetown Church.

    title: Bread 2027
    notice: Copyright …
    2027-01-06 [Epiphany] Psalm 46; Joshua 1v10–18; Revelation 21v22–27; Matthew 2v1–12

`#` starts a comment and the name in brackets is optional. References are shown as written; `Passage::parse`
takes `v`, `:` or `.` before a verse. A plan with any mistake is refused, naming the line. If two plans
cover a day, the first by file name is used.

`App::passage` is the reading being read. `pages::reader` greys the verses outside it. Page turns keep it,
and any other move drops it.

To check a real plan and see it: `PLAN_FILE="…/Bread 2027.txt" PICTURES=/some/folder cargo test --test window plan`.

## Search

`find::parse` turns a query into one regular expression per word or quoted phrase, and `locate`
finds where they stand closest together. The snippet and `Doc::reveal`, which marks and scrolls
to the match, both use it. `reveal` reads only blocks with `source` set, so set that on any new
block of source text. Searching runs on its own threads; a newer search drops the older result.

## Drawing text

A page is a `Vec<Block>`. `Doc` lays all of it out when the page, width or text size changes and
draws only what is in view. egui does not order right-to-left text, so `Laid::right_to_left`
reorders Hebrew phrases line by line. `Goto` says where to scroll next; `Goto::Hold` keeps the
top line still while text reflows. Every jump uses a fresh scroll area, because egui springs back
from places beyond the end of the previous page.

## Back

All jumps go through `App::go_to()`, which pushes a `Place` (passage, scroll, study tab, phone
pane) on `trail`. A run of page turns shares one entry, so Back returns to where the run began.
Android's Back button does the same, and closes the app at the start of the trail. The trail is
not kept when the app closes.

## Study panel

Above 800px the panel can be hidden (⌘\ or Ctrl+\, the View menu, or the panel symbol in the
top bar) and resized by dragging the divider. Searching shows it again. Phones ignore this and use the footer buttons.

## Menu bar

Menu choices arrive as a `Command`, which `App::command` carries out; buttons in Settings use the
same ones. While there is a menu bar the window has no gear button. Linux and Android have no menu
bar yet, so they keep the gear.

## Windows

The Mac can have several windows, or none while the app stays open (`src/windows.rs`). eframe ends
the app when its own window closes, so that one stays hidden and each window seen is a child of it
with an `App` of its own. Each has its own passage, panel and Back trail. Notes, settings and the
list of translations are in `Shared`: a window takes in the others' changes before it draws
(`sync`) and passes on its own when it saves (`publish`), so none can save over another's notes.
Name a control with `App::id`, not `Id::unique`, or two windows will share it.

⌘N always makes a window and ⌘T a tab, whatever the Mac is set to prefer. A window is made hidden,
with its name as its title; `Spot::show` finds it by that when its first page is laid out, then adds
it to its tab group or gives it its size. macOS makes a window taller to fit a tab bar and leaves it
so, which is why the size is set again after a tab is added.

⇧⌘T brings back what was closed, windows as well as tabs, by keeping the last 20 `App`s (`KEPT`),
so scroll, search and Back are as they were. A tab goes back to its own window if that is open, or
else to the front one. They are forgotten when the app quits.

Windows must say that they
are not transparent, or they take after the hidden one and the title bar is see-through. The hidden one
must have an empty icon, or eframe replaces the app's with its own while it runs.

A window or tab is named after its chapter (`App::title`). A tab counts as hidden as soon as another
covers it (`skip_covered_tabs`); without that, painting it freezes the app for a second.

A new window opens where the front one is, or where the last one closed. Closing one saves a note
being written. Clicking the Dock icon with no window open makes one, through a method added to
winit's delegate (`menu::watch_dock`). Elsewhere there is one window, and closing it quits.

## State on the device

| Key | Contents |
|---|---|
| `state.json` | book, chapter, verse, translation, compared translation, commentary, library position |
| `marks.json` | `{"JHN.3.16": {hl: "y"|"g"|"b", note}}`, independent of translation |
| `settings.json` | text size, theme, panel width, panel hidden |

These are in the data folder, beside `translations/`. The notes backup exports `marks` only. The
first time the app runs on a Mac, `store::adopt_old_data` copies all three from the Tauri
version's web storage, which it leaves as it was.

## Adding content

- **Commentary from bible.helloao.org:** add it to the sources in `content/src/fetch.rs` and
  to the list in `content/src/commentaries.rs`. The app picks it up from the manifest.
- **Library work:** write a `build_x()` in `content/src/books.rs` that writes `books/x.json`, and add it to `library` in
  `content/src/main.rs`, with a `group`. The Library shelf and the menus show groups in the order they first
  appear; a new group needs no app change.
- **Prayer Book:** `content/src/prayer_book.rs` reads one web page to a service (`PARTS`), and stops on any tag or table row it
  does not know. Lesson tables become lists, with the book names that the columns leave out. `MISPRINTS` and `BRACED` hold the changes.
- **Confession:** `content/src/confessions.rs`. Creeds.json files go through `build_chapters` or
  `build_questions`. Check each text's translation first: that project calls everything public
  domain, but its Heidelberg and Belgic are modern versions with no translator named, so the app
  uses Schaff's. `MISPRINTS` lists corrections to the digital copies.

`state.work` is empty on the shelf. `state.places` remembers the section reached in each work.

Treasury of Scripture Knowledge has its own reference abbreviations (`Jud` is Judges there),
handled by `tsk_line` in `src/refs.rs`.
