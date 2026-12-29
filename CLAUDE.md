# Study Bible

A personal, offline Bible study app written in Rust with egui, for macOS, Linux
(AppImage) and Android.

Start with [docs/HANDOFF.md](docs/HANDOFF.md) for where things stand. Read
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before changing code, and
[docs/ROADMAP.md](docs/ROADMAP.md) for what may come next.

## Rules

- **Bundle only the KJV and WEB.** Every other translation is an XML file the user adds in the
  app. Never commit, upload or embed one, even in a temporary build: `data/content.pack` is
  compiled into the app. The user may show the app to friends.
- **Commit as** `belchichiagozie <57815017+belchichiagozie@users.noreply.github.com>`. It is set
  repo-locally; check `git config user.email` first. Never use a personal address.
- **Commit and push only when asked.** The GitHub repository is private.
- **Licences:** add content only if it is public domain or openly licensed, and show the
  attribution in the app and in `README.md`.
- **British English** in the interface.
- **Pure Rust.** No webview, JavaScript or Python. Ask before adding a large dependency.
- **Source texts and user files are untrusted.** They are only ever drawn as text.

## Commands

Rust is installed at `~/.cargo/bin`, which is not on `PATH` in non-login shells.

    export PATH="$HOME/.cargo/bin:$PATH"
    cargo run --release -p content -- fetch    # downloads into content-raw/, skips existing files
    cargo run --release -p content -- build    # regenerates data/ (wipes it first)
    cargo run -p package -- mac                # target/mac.noindex/Study Bible.app
    cargo test                                 # needs data/content.pack

Quit a running copy before reopening, or you will look at the old build.

## Testing

`tests/window.rs` drives the whole window without a screen. To see it, which is the way to check
any change to the look, save pictures and read them:

    PICTURES=/some/folder cargo test --test window

`tests/same_as_before.rs` holds links, typed references and searches to what the earlier
JavaScript version gave. `tests/old_notes.rs` checks the carrying over of old notes.

To run the app itself, set `STUDY_BIBLE_DATA` to a scratch folder, so that the user's notes are
left alone. Check that Android still compiles with
`cargo check --lib --target aarch64-linux-android`. To build and run it on a virtual phone, see the
Android section of the handoff.
