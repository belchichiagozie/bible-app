# Study Bible

A personal, offline Bible study app for macOS, Linux (AppImage) and Android, written in Rust with [egui](https://github.com/emilk/egui).

## What's in it

| | Source | Licence |
|---|---|---|
| World English Bible, British Edition | eBible.org | Public domain |
| King James Version | eBible.org | Public domain in the USA; Crown rights in the UK |
| Tyndale Open Study Notes, and people/place profiles | Free Use Bible API | CC BY-SA 4.0 |
| Matthew Henry; Calvin's Commentaries; Jamieson, Fausset & Brown; Geneva notes | Free Use Bible API | Public domain |
| John Gill; Keil & Delitzsch (Old Testament); Treasury of Scripture Knowledge | Free Use Bible API | Public domain |
| John Knox, *History of the Reformation in Scotland*, with the Confession and Book of Discipline | Project Gutenberg | Public domain in the USA |
| Luther on Galatians (Graebner, condensed translation) | Project Gutenberg | Public domain in the USA |
| Calvin, *Institutes* (Allen translation), all four books | Project Gutenberg | Public domain in the USA |
| Westminster Confession, Larger and Shorter Catechisms; Second London Baptist Confession (1689) | [Creeds.json](https://github.com/NonlinearFruit/Creeds.json) | Public domain |
| Heidelberg Catechism, Belgic Confession, Canons of Dort (abridged), from Schaff's *Creeds of Christendom*, vol. 3 | [CCEL](https://ccel.org/ccel/schaff/creeds3) | Public domain; CCEL asks to be contacted before republishing its editions |
| Thirty-Nine Articles, from the 1863 Book of Common Prayer | [Wikisource](https://en.wikisource.org/wiki/Book_of_Common_Prayer_(1863)/Articles_of_Religion) | Public domain text; transcription CC BY-SA 4.0, corrected in places |
| *The Book of Common Prayer* (1662), as now in use | [Lynda M. Howell](https://www.eskimo.com/~lhowell/bcp1662/) | Public domain in the USA; Crown rights in the UK |

The Institutes' prefatory material and indexes are left out, as are the Prayer Book's tables for finding the date of Easter.

The app also carries egui's symbol fonts: Ubuntu (Ubuntu Font Licence), Noto Emoji (SIL Open Font
Licence) and emoji-icon-font (MIT).

## Translations

The KJV and the World English Bible (British Edition) are built in. No other translation is
included in the app or in this repository.

To add your own, choose File → Import Translations or Reading Plans… on a Mac, drop XML files onto the app window,
choose them in Settings, or copy them into
the folder Settings shows. Expected layout:

    <bible><testament><book number="1"><chapter number="1"><verse number="1">…

Books are numbered 1–66. The file name is the label: `EnglishNIVBible.xml` shows as NIV. Git
ignores `*.xml`.

## Daily readings

The Today tab shows each day's readings from a plan you add in the same way. No plan is included. It is
a text file with a line for each day:

    title: My plan
    notice: Whose plan it is
    2027-01-06 [Epiphany] Psalm 46; Joshua 1:10-18; Matthew 2:1-12

## Build

    cargo run --release -p content -- fetch    # once; downloads the sources
    cargo run --release -p content -- build    # converts them into data/
    cargo run -p package -- mac                # builds target/mac.noindex/Study Bible.app

Needs only Rust. `package` also takes `dmg`, `appimage` and `apk`; the last two need more tools,
listed at the top of `package/src/main.rs`.

### Linux and Android

Push this folder to a GitHub repository (a private one is fine), then run the **build**
workflow from the Actions tab. It produces an AppImage, a macOS DMG and an arm64 Android APK
as downloadable artifacts. The Rust version of the workflow has not been run yet.

- AppImage: `chmod +x *.AppImage`, then run it.
- Android: the APK is for sideloading. To add a translation or restore notes, open the file from the
  Files app with Study Bible, or share it there. Each CI run signs with a new key, so
  you must uninstall before updating. **Export your notes first** (Settings → Export). To keep one key, build
  it yourself with `cargo run -p package -- apk`, setting `CARGO_APK_RELEASE_KEYSTORE` and
  `CARGO_APK_RELEASE_KEYSTORE_PASSWORD`.

## Your notes

Notes and highlights are stored on each device and do not sync. Use Settings → Export and
Restore to move them.
