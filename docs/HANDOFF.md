# Handoff, 2026-12-28

## Just done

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

All tests pass: 21 in `tests/window.rs`, 4 in `tests/same_as_before.rs`, and the carrying over of old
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

- **Android**: it compiles, but has never been packaged or run. Doubtful points are typing with the
  on-screen keyboard, receiving files, export to Downloads and the Back button. `cargo-apk` has had
  no release since 2023.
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
