# Handoff, 2026-12-29

The user has tried the daily readings and the Prayer Book, and said "cool all works". They then asked for an
Android APK to try on their phone.

## Done: the Android app, on a virtual phone

`target/release/apk/study-bible.apk` is built and signed. It was tried on an Android 14 emulator, **not on a real phone**;
the user is to try it on theirs.

- **Tools** are in `~/android-tools` (Java, SDK, NDK, emulator, `cargo-apk`), downloaded with the user's consent. Build with
  `. ~/android-tools/env.sh; cargo run -p package -- apk`. Start the virtual phone with `emulator -avd phone`.
- **The signing key** is in `~/android-tools/signing`. Every version must use it, or the app has to be uninstalled, which
  loses the notes on the phone. The user should keep a private backup. Never commit it.
- **Fixed:** text did not scroll by finger; the app froze when Android rebuilt its screen; it was drawn under the
  clock and the keyboard; it ignored the phone's light or dark setting; it was missing from the share list; a file opened
  while it was running did not bring it forward; a file it could not read gave no message.
- **Tried and working:** typing, going to a reference, notes, Copy, Back, rotation, Today, the Library, opening a plan,
  a translation and a backup from the Files app, sharing a backup, and export to Downloads.
- **Known limits:** pasting into the app did nothing when tried with a paste key; several files cannot be shared at once; after changing between light and
  dark while the app is open, the clock can be hard to read until it is reopened.

## Done: daily readings

The user asked for daily readings from BREAD, which follows the Church of England's Common Worship
lectionary (Morning Prayer), and chose to go ahead with Bridgetown Church's 2027 edition.

- A **Today** tab lists the day's readings (no tick boxes: the user did not want them). Opening one greys the verses outside it.
- The plan is a file the user adds, not part of the app: the PDF says "All rights reserved". The user
  considers personal, non-commercial use fine and asked for the copyright notice to be shown, which it is.
- `Bread 2027.txt` was made from the PDF with a throwaway script and is in their `plans/` folder. Every day
  has four readings, and all of them parse. References are as printed, including two oddities: Amos 7v24–25 (7 December), which does not
  exist, and 3 John 1–15, which has 14 verses in the WEB.
- A new file is needed for 2028.
- The user asked whether it was all correct: every day was compared a second time, by position on the printed page. No differences.

## Done: the 1662 Book of Common Prayer

Asked for with Common Worship: Daily Prayer. It is in the Library as `bcp`, from Lynda M. Howell's web pages, which follow the
modern Cambridge edition (King Charles, and the 1992 rubrics).

- **Checked with throwaway scripts:** every word outside the lesson tables matches the pages, in order, apart from the corrections
  below. In the tables, each lesson's book was compared with the page's own link, and differs only where the link is wrong.
- **Corrected:** two slips in the Accession Service ("defend his" for "him"), garbled references in the tables
  ("14:24:1-47"), and two lessons that had changed places on the first Wednesday in Advent (1922 table).
- **Left out:** the five tables for finding the date of Easter, and the site's own notes and links.
- Common Worship is copyright The Archbishops' Council, so its text is not built in. The user declined links to the
  Church of England's website: do not offer them again.

## Sharing it with friends

`cargo run -p package -- dmg` makes `target/Study Bible.dmg`, last rebuilt on 2026-12-29. It is signed ad hoc and not notarised, so a
friend's Mac says that Apple could not verify it. They open it once, then choose Open Anyway in System Settings → Privacy &
Security. Avoiding that needs a paid Apple Developer account. It is built for Apple chips only, not Intel. The reading plan is not in it.

## Done on 2026-12-28

The user asked for these on 2026-12-28, tried them all and said "great this all works".

1. **The top bar was see-through.** Windows now say that they are not transparent, and macOS reports
   them as opaque. The user looked at it and said "Looks right".
2. **⌘T always opens a tab, ⌘N always a window, and ⇧⌘T reopens what was closed**, whatever the Mac's
   tab setting. This replaced following that setting, which the user tried first. Opening, closing
   and reopening were checked in real windows. *Not checked*, as the screen locked: ⌘T while the
   window is minimised, and the blank spells (3) and separate windows once more on the final build.

3. **New tabs were sometimes blank for a second**, while the app was stuck painting the tab behind.
   See `skip_covered_tabs`. In 20 openings, no tab was then blank for more than 34 ms.
4. **Tabs are named after the open chapter**, such as "John 3".
5. **The Dock showed the wrong icon** while the app ran: eframe put its own there.

**Testing real windows.** `tests/window.rs` has no real windows, so it cannot catch problems like these.
What worked was a small throwaway program outside the repository that depends on this crate, wraps
`Windows`, chooses menu items through `NSApplication.mainMenu`, and logs each `NSWindow`'s frame,
`isOpaque` and `tabbedWindows`. Put it in an `.app` folder with its own identifier, and open it with
`open -n --env STUDY_BIBLE_DATA=<scratch folder>`. `--args -AppleWindowTabbingMode manual` (or
`always`) tries a tab setting without changing the Mac's. Results count only while the program is in
front and the screen is unlocked: covered windows are not painted, and ⌘W needs a key window.

## Where things stand

Everything is on `main`, here and on GitHub. `feat/pure-rust` was merged on 2026-12-28, when the user
asked. The last commit of the Tauri version is `9ecb222`. With `src-tauri/` and `ui/` still here, do
not check out that commit or an older one in this folder: Git would overwrite files in them.

The user asked for the whole project "in pure rust and not in tauri", keeping all functionality:

- The app is drawn with egui; there is no webview, JavaScript or Python. See
  [ARCHITECTURE.md](ARCHITECTURE.md).
- The converted texts are byte for byte what the Python scripts made (690 files). Links, typed
  references, searches and the user's five XML translations give the same results as before.
- Notes, reading position and settings carry over from the Tauri version the first time the app
  runs on the Mac. Translations stay in the same folder.
- `src-tauri/` and `ui/` still exist on this Mac, ignored by Git (about 2.5 GB). They hold the last
  Tauri app (`src-tauri/target/release/bundle/macos/`). The user was told they can go once they are
  happy with the new version. Ask before deleting them.

They tried it on the Mac and said "i think that all works". Since then, at their request:

- A Mac menu bar with New Window, import, export, restore, Settings and the study panel (⌘\).
- Settings are not in the window on the Mac. Linux and Android keep the gear; the user expects them
  to need their own answer later.
- A panel symbol, always showing (they tried it showing only on hover and did not want that), and a
  plain arrow for Back.
- Tabs in the study panel stay on one line.
- ⌘W closes the window and the app stays open; ⌘N opens another, "similarly to how a browser
  functions".
- A new icon: a brown Bible with a cross.

All tests pass: 26 in `tests/window.rs`, 3 in `src/plan.rs`, 4 in `tests/same_as_before.rs`, and the carrying over of old
notes.

**Different from before:** text on a page cannot be selected with the mouse (Copy still copies a
verse), and on Android files are opened with or shared to the app, as there is no file picker.

## Tell the user about these, but do not build them unasked

- **Notes can be lost.** Restore replaces newer notes with older ones without warning, and Esc or
  Cancel in the note box discards the text. The user was offered a fix and said "Not now". (A note
  can no longer land on the wrong verse while a chapter loads.)
- **There is no automatic backup.**

Asked for the next features, the assistant gave the list in [ROADMAP.md](ROADMAP.md), suggested
starting with safer notes and automatic backups, and added reopening the last tabs at launch. The
user has not chosen any.

## Not verified

- **Android on a real phone**, or on any version but 14. `cargo-apk` has had no release since 2023.
- **Linux**: it compiles, but has never been packaged or run.
- **The GitHub workflow** has been rewritten and not run.
- **Import, export and restore from the menu bar.** They share their code with the buttons in
  Settings. The other items were chosen by a program in real windows.
- **A note being written when its window closes** is saved by `App::close`. No test covers that.

## Known limits

- Luther on Galatians is left out of the search scope list as a commentary (it is searchable as a
  library work).
- Some cross-reference lines mixed with commentary stay as plain text.
- The downloaded Tyndale and Geneva notes have nothing on Judges; Geneva also lacks Jonah and
  Philemon, and Matthew Henry the Song of Solomon.
- Dort lacks the Rejection of Errors.
- CCEL, the source of the Heidelberg, Belgic and Dort, asks to be contacted before its editions
  are republished. That matters if the app is ever shared publicly.
- The `feat/knox-gill-kd-tsk`, `feat/reader-library-confessions` and `feat/pure-rust` branches are
  merged and can be deleted.

## Working with this user

- They use the app for personal study and want plain, non-technical explanations: at one point a
  GitHub token instruction needed rewriting as simple numbered steps.
- They wanted ESVUK. No legal copy was available, so they supply their own XML translations, and
  the ESVUK web link was removed at their request.
- They want to import their own commentaries and study Bibles, a mix of EPUB and PDF, but asked to
  leave that for later.
- Ask before downloading new source texts, naming the file, source and size.
