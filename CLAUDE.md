# Study Bible

A personal, offline Bible study app (Tauri 2, plain HTML/CSS/JS, Python build scripts) for
macOS, Linux (AppImage) and Android.

Start with [docs/HANDOFF.md](docs/HANDOFF.md) for where things stand. Read
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before changing code, and
[docs/ROADMAP.md](docs/ROADMAP.md) for what may come next.

## Rules

- **Bundle only the KJV and WEB.** Every other translation is an XML file the user adds in the
  app. Never commit, upload or embed one, even in a temporary build: `ui/` is compiled into the
  app, so a test copy left in `ui/data/` ships with it. The user may show the app to friends.
- **Commit as** `belchichiagozie <57815017+belchichiagozie@users.noreply.github.com>`. It is set
  repo-locally; check `git config user.email` first. Never use a personal address.
- **Commit and push only when asked.** The GitHub repository is private.
- **Licences:** add content only if it is public domain or openly licensed, and show the
  attribution in the app and in `README.md`.
- **British English** in the interface.
- **No JS framework, bundler or npm.** Keep it that way unless the user asks.
- **Text goes into the DOM as text** (`el()` in `ui/app.js`), never as HTML. Source texts and
  user files are untrusted.

## Commands

Rust is installed at `~/.cargo/bin`, which is not on `PATH` in non-login shells.

    export PATH="$HOME/.cargo/bin:$PATH"
    python3 -I scripts/fetch_content.py    # downloads into content-raw/, skips existing files
    python3 -I scripts/build_content.py    # regenerates ui/data/ (wipes it first)
    cargo tauri build --bundles app        # macOS app

The app is written to `src-tauri/target/release/bundle/macos/Study Bible.app`. Quit a running
copy before reopening, or you will look at the old build.

## Testing

There are no automated tests. `build_content.py` has a few `assert`s on the converted texts.

To test the UI, serve `ui/` on 127.0.0.1:8765 and use the built-in browser. `.claude/launch.json`
(untracked) defines this as the `ui` preview:

    {"version":"0.0.1","configurations":[{"name":"ui","runtimeExecutable":"python3",
     "runtimeArgs":["-m","http.server","8765","--bind","127.0.0.1","--directory","ui"],"port":8765}]}

`app.js` is a classic script, so its functions (`go`, `search`, `bibleBook`, `importTranslations`)
can be called from the page console. Check both a wide and a phone-width (375px) layout.

The browser stores translations in IndexedDB; the real app uses a folder through Rust commands.
A browser test therefore does not cover `src-tauri/src/lib.rs`.
