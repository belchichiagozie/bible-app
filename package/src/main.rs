//! Builds the app to install, into `target/`:
//!
//!     cargo run -p package -- mac        mac.noindex/Study Bible.app
//!     cargo run -p package -- dmg        the same in a disk image
//!     cargo run -p package -- appimage   needs `appimagetool` on the PATH
//!     cargo run -p package -- apk        needs `cargo-apk`, the Android SDK and NDK, and a signing key
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const NAME: &str = "Study Bible";
/// Spotlight passes over folders named like this, so only the installed app turns up in a search.
const MAC: &str = "target/mac.noindex";
const IDENTIFIER: &str = "org.personal.studybible";

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace");
    if let Err(e) = env::set_current_dir(root) {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let built = match env::args().nth(1).as_deref() {
        Some("mac") => mac(),
        Some("dmg") => dmg(),
        Some("appimage") => appimage(),
        Some("apk") => apk(),
        _ => Err(io::Error::other("say what to build: mac, dmg, appimage or apk")),
    };
    match built {
        Ok(path) => {
            println!("Built {}", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &mut Command) -> io::Result<()> {
    let status = command.status().map_err(|e| io::Error::other(format!("{:?}: {e}", command.get_program())))?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("{:?} failed", command.get_program()))) }
}

fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
}

fn build() -> io::Result<PathBuf> {
    run(cargo().args(["build", "--release", "-p", "study-bible"]))?;
    Ok("target/release/study-bible".into())
}

fn version() -> io::Result<String> {
    let manifest = fs::read_to_string("Cargo.toml")?;
    let line = manifest.lines().find_map(|l| l.strip_prefix("version = \""));
    line.and_then(|l| l.split('"').next()).map(str::to_owned).ok_or_else(|| io::Error::other("no version in Cargo.toml"))
}

/// Start again with an empty folder.
fn fresh(path: &Path) -> io::Result<()> {
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    fs::create_dir_all(path)
}

fn mac() -> io::Result<PathBuf> {
    let program = build()?;
    let app = PathBuf::from(format!("{MAC}/{NAME}.app"));
    fresh(&app)?;
    let contents = app.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::create_dir_all(contents.join("Resources"))?;
    fs::copy(program, contents.join("MacOS/study-bible"))?;
    fs::copy("packaging/icon.icns", contents.join("Resources/icon.icns"))?;
    let entries = [
        ("CFBundleDisplayName", NAME),
        ("CFBundleExecutable", "study-bible"),
        ("CFBundleIconFile", "icon.icns"),
        ("CFBundleIdentifier", IDENTIFIER),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleName", NAME),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleShortVersionString", &version()?),
        ("CFBundleVersion", &version()?),
        ("LSApplicationCategoryType", "public.app-category.reference"),
        ("LSMinimumSystemVersion", "11.0"),
    ];
    let entries: String = entries.iter().map(|(k, v)| format!("\t<key>{k}</key>\n\t<string>{v}</string>\n")).collect();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entries}\t<key>NSHighResolutionCapable</key>\n\t<true/>\n</dict>\n</plist>\n"
    );
    fs::write(contents.join("Info.plist"), plist)?;
    // Not a developer's signature, but Apple silicon runs nothing without one.
    run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app))?;
    Ok(app)
}

fn dmg() -> io::Result<PathBuf> {
    let app = mac()?;
    let folder = &Path::new(MAC).join("dmg");
    fresh(folder)?;
    run(Command::new("cp").arg("-R").arg(&app).arg(folder))?;
    run(Command::new("ln").args(["-s", "/Applications"]).arg(folder.join("Applications")))?;
    let image = PathBuf::from(format!("target/{NAME}.dmg"));
    run(Command::new("hdiutil").args(["create", "-quiet", "-ov", "-volname", NAME, "-srcfolder"]).arg(folder).arg(&image))?;
    Ok(image)
}

fn appimage() -> io::Result<PathBuf> {
    let program = build()?;
    let folder = Path::new("target/AppDir");
    fresh(folder)?;
    fs::create_dir_all(folder.join("usr/bin"))?;
    fs::copy(program, folder.join("usr/bin/study-bible"))?;
    fs::copy("packaging/icon.png", folder.join(format!("{IDENTIFIER}.png")))?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={NAME}\nExec=study-bible\nIcon={IDENTIFIER}\n\
         Categories=Education;\nTerminal=false\n"
    );
    fs::write(folder.join(format!("{IDENTIFIER}.desktop")), entry)?;
    run(Command::new("ln").args(["-s", "usr/bin/study-bible"]).arg(folder.join("AppRun")))?;
    let image = PathBuf::from(format!("target/{NAME}.AppImage"));
    run(Command::new("appimagetool").arg(folder).arg(&image))?;
    Ok(image)
}

fn apk() -> io::Result<PathBuf> {
    run(cargo().args(["apk", "build", "--release", "--lib", "-p", "study-bible"]))?;
    Ok("target/release/apk/study-bible.apk".into())
}
