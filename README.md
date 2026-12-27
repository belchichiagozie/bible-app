# Study Bible

A personal, offline Bible study app for macOS, Linux (AppImage) and Android, built with Tauri 2.

## What's in it

| | Source | Licence |
|---|---|---|
| World English Bible, British Edition | eBible.org | Public domain |
| Tyndale Open Study Notes, and people/place profiles | Free Use Bible API | CC BY-SA 4.0 |
| Matthew Henry; Calvin's Commentaries; Jamieson, Fausset & Brown; Geneva notes | Free Use Bible API | Public domain |
| Luther on Galatians (Graebner, condensed translation) | Project Gutenberg | Public domain in the USA |
| Calvin, *Institutes* (Allen translation), all four books | Project Gutenberg | Public domain in the USA |

The Institutes' prefatory material and indexes are left out.

## ESVUK

ESVUK is copyrighted and is **not** bundled.

- The **ESVUK ↗** button opens the current chapter on Bible Gateway (needs a connection).
- If you hold a copy you are licensed to use, import it in Settings: USFM files, or text with
  one verse per line (`John 3:16 For God…`). EPUB and PDF are not supported.

## Build

    python3 -I scripts/fetch_content.py    # once; downloads the sources
    python3 -I scripts/build_content.py    # converts them into ui/data/
    cargo tauri build                      # on the machine you are building for

Needs Rust and `cargo install tauri-cli --version '^2' --locked`.
On this Mac the app is at `src-tauri/target/release/bundle/macos/Study Bible.app`.

### Linux and Android

Push this folder to a GitHub repository (a private one is fine), then run the **build**
workflow from the Actions tab. It produces an AppImage, a macOS DMG and an arm64 Android APK
as downloadable artifacts. The workflow has not been run yet.

- AppImage: `chmod +x *.AppImage`, then run it.
- Android: the APK is a debug build for sideloading. Each CI run signs with a new key, so
  you must uninstall before updating. **Export your notes first** (Settings → Export).

## Your notes

Notes and highlights are stored on each device and do not sync. Use Settings → Export and
Restore to move them.
