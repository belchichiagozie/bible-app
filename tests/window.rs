//! Drives the window without a screen. Set PICTURES to a folder to save what it looks like.
use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Role, Theme, TouchPhase, Vec2, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use std::{
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, MutexGuard},
};
use study_bible::{
    app::{Action, App, Command, Shared, Tab, control},
    library, refs,
    search::{At, Target},
    store,
};

const WIDE: Vec2 = vec2(1280.0, 800.0);
const PHONE: Vec2 = vec2(375.0, 812.0);

/// The app with nothing saved. Tests take turns, as they share a data folder; none may touch the real one.
struct Window {
    harness: Harness<'static, App>,
    _turn: MutexGuard<'static, ()>,
}

fn open(size: Vec2) -> Window {
    static TURN: Mutex<()> = Mutex::new(());
    static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("window-data");
        store::set_folder(folder.clone());
        folder
    });
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::remove_dir_all(&*FOLDER).ok();
    assert_eq!(store::folder(), *FOLDER);
    let builder = Harness::builder().with_size(size).with_theme(Theme::Light).with_max_steps(20);
    let harness = builder.build_eframe(|cc| App::new(&cc.egui_ctx));
    let mut window = Window { harness, _turn: turn };
    window.settle();
    window
}

impl Window {
    fn app(&mut self) -> &mut App {
        self.harness.state_mut()
    }

    fn settle(&mut self) {
        self.harness.run_ok();
        while self.harness.state().is_searching() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.harness.step();
        }
        self.harness.run_ok();
    }

    fn go(&mut self, to: &str) {
        let to = refs::parse(to).expect("reference");
        self.app().go(to, None);
        self.settle();
    }

    fn search(&mut self, query: &str, scope: &str) {
        let ctx = self.harness.ctx.clone();
        self.app().submit(&ctx, query, scope);
        self.settle();
    }

    /// Click the control with this name.
    fn press(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.settle();
    }

    fn picture(&mut self, name: &str) {
        let Ok(folder) = std::env::var("PICTURES") else { return };
        let image = self.harness.render().expect("render");
        image.save(format!("{folder}/{name}.png")).expect("save picture");
    }
}

#[test]
fn pictures() {
    if std::env::var("PICTURES").is_err() {
        return;
    }
    let mut w = open(WIDE);
    w.app().set_versions("kjv".into(), String::new());
    w.app().state.commentary = "henry".into();
    w.go("Rom 8:28");
    w.app().act(Action::Tap { verse: 28, version: "kjv".into() });
    w.app().set_mark(|m| (m.hl, m.note) = ("y".into(), "All things".into()));
    w.app().commentary.toggle(0);
    w.settle();
    w.picture("wide-commentary");
    w.app().set_versions("kjv".into(), "web".into());
    w.app().state.commentary = "kd".into();
    w.go("Ps 23:1");
    w.app().show_tab(Tab::Commentary);
    w.settle();
    w.picture("wide-compare");
    w.search("love", "bible");
    w.picture("wide-search");
    w.harness.ctx.set_theme(Theme::Dark);
    w.search("\"living water\"", "bible");
    w.picture("wide-dark");
    w.app().command(Command::Settings);
    w.settle();
    w.settle();
    w.picture("wide-settings");
    drop(w);
    let mut w = open(PHONE);
    w.go("Ps 1");
    w.picture("phone-reader");
    w.app().show_tab(Tab::Library);
    w.settle();
    w.picture("phone-shelf");
    w.search("perseverance", "institutes");
    w.picture("phone-search");
}

fn place(w: &mut Window) -> String {
    let s = &w.app().state;
    format!("{} {}:{}", s.book, s.chapter, s.verse)
}

#[test]
fn back_retraces_jumps_and_counts_page_turns_once() {
    let mut w = open(WIDE);
    w.go("Rom 8:28");
    w.go("John 3:16");
    for _ in 0..3 {
        w.app().step(true);
        w.settle();
    }
    assert_eq!(place(&mut w), "JHN 6:0");
    w.app().back();
    w.settle();
    assert_eq!(place(&mut w), "JHN 3:16");
    w.app().back();
    assert_eq!(place(&mut w), "ROM 8:28");
    w.app().step(false);
    w.app().step(false);
    w.app().back();
    assert_eq!(place(&mut w), "ROM 8:28", "a turn after Back is a new run");
}

#[test]
fn back_restores_the_scroll_position() {
    let mut w = open(WIDE);
    w.go("Ps 119:100");
    let top = w.app().reader.offset;
    assert!(top > 1000.0, "scrolled to the verse, at {top}");
    w.go("Gen 1");
    assert_eq!(w.app().reader.offset, 0.0);
    w.app().back();
    w.settle();
    assert!((w.app().reader.offset - top).abs() < 1.0);
}

#[test]
fn the_title_names_the_open_chapter() {
    let mut w = open(WIDE);
    w.go("Rom 8:28");
    assert_eq!(w.app().title(), "Romans 8");
    w.go("Ps 23");
    assert_eq!(w.app().title(), "Psalms 23");
}

#[test]
fn a_reopened_tab_is_as_it_was_and_has_newer_notes() {
    let mut w = open(WIDE);
    let ctx = w.harness.ctx.clone();
    let shared = Arc::new(Mutex::new(Shared::load()));
    let mut tab = App::in_window(&ctx, shared.clone(), 2, None);
    let mut other = App::in_window(&ctx, shared, 3, None);
    tab.go(refs::parse("John 3:16").unwrap(), None);
    tab.go(refs::parse("Rom 8:28").unwrap(), None);
    tab.close();
    other.go(refs::parse("John 3:16").unwrap(), None);
    other.set_mark(|m| m.note = "Written since".into());
    tab.reopen();
    *w.app() = tab;
    w.settle();
    let tab = w.app();
    assert!(!tab.closed);
    assert_eq!(tab.title(), "Romans 8");
    tab.back();
    assert_eq!(tab.title(), "John 3");
    tab.set_mark(|m| m.hl = "y".into());
    let saved: store::Marks = store::read("marks");
    assert_eq!((saved["JHN.3.16"].note.as_str(), saved["JHN.3.16"].hl.as_str()), ("Written since", "y"));
}

#[test]
fn page_turns_cross_books_and_stop_at_the_ends() {
    let mut w = open(WIDE);
    w.go("Mal 4");
    w.app().step(true);
    assert_eq!(place(&mut w), "MAT 1:0");
    w.app().step(false);
    assert_eq!(place(&mut w), "MAL 4:0");
    w.go("Rev 22");
    w.app().step(true);
    assert_eq!(place(&mut w), "REV 22:0");
    w.go("Gen 1");
    w.app().step(false);
    assert_eq!(place(&mut w), "GEN 1:0");
}

#[test]
fn keys_turn_pages_but_not_while_typing() {
    let mut w = open(WIDE);
    w.go("Gen 5");
    w.harness.key_press(Key::ArrowRight);
    w.settle();
    assert_eq!(place(&mut w), "GEN 6:0");
    w.harness.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    w.settle();
    assert_eq!(place(&mut w), "GEN 5:0");
    w.harness.key_press_modifiers(Modifiers::COMMAND, Key::Backslash);
    w.settle();
    assert!(w.app().settings.panel_hidden);
    w.harness.ctx.memory_mut(|m| m.request_focus(control(0, "search")));
    w.settle();
    w.harness.key_press(Key::ArrowRight);
    w.settle();
    assert_eq!(place(&mut w), "GEN 5:0");
}

#[test]
fn typing_in_the_search_box_goes_to_a_reference() {
    let mut w = open(WIDE);
    w.harness.ctx.memory_mut(|m| m.request_focus(control(0, "search")));
    w.settle();
    w.harness.event(Event::Text("1st John 1:9".into()));
    w.settle();
    w.harness.key_press(Key::Enter);
    w.settle();
    assert_eq!(place(&mut w), "1JN 1:9");
}

#[test]
fn choosing_the_other_translation_swaps_them() {
    let mut w = open(WIDE);
    w.app().set_versions("kjv".into(), "web".into());
    w.app().set_versions("web".into(), "web".into());
    let state = &w.app().state;
    assert_eq!((state.version.as_str(), state.second.as_str()), ("web", "kjv"));
}

#[test]
fn a_tapped_verse_can_be_marked_and_copied() {
    let mut w = open(WIDE);
    w.app().set_versions("kjv".into(), "web".into());
    w.go("John 11:35");
    w.app().act(Action::Tap { verse: 35, version: "web".into() });
    w.settle();
    assert_eq!(w.app().verse_to_copy().unwrap(), "Jesus wept. (John 11:35, WEB British)");
    w.press("Highlight green");
    w.harness.get_by_role_and_label(Role::Button, "Note").click();
    w.settle();
    w.harness.event(Event::Text("Shortest verse".into()));
    w.settle();
    w.press("Save");
    let saved: store::Marks = store::read("marks");
    assert_eq!((saved["JHN.11.35"].hl.as_str(), saved["JHN.11.35"].note.as_str()), ("g", "Shortest verse"));
    w.press("Clear");
    w.app().set_mark(|m| m.note.clear());
    assert!(w.app().marks.is_empty(), "nothing is kept for an unmarked verse");
}

#[test]
fn backups_restore_and_reject_other_files() {
    let mut w = open(WIDE);
    w.go("Gen 1:1");
    w.app().set_mark(|m| m.note = "First".into());
    let backup = store::export(&w.app().marks);
    w.app().set_mark(|m| m.note.clear());
    w.app().restore("[1, 2]");
    assert!(w.app().marks.is_empty());
    w.app().restore(&backup);
    assert_eq!(w.app().marks["GEN.1.1"].note, "First");
}

#[test]
fn results_open_at_the_match() {
    let mut w = open(PHONE);
    w.search("perseverance", "institutes");
    assert!(w.app().tab == Tab::Search && !w.app().reading);
    w.app().act(Action::Open(Target::Section { work: "institutes".into(), section: 20 }));
    w.settle();
    assert_eq!((w.app().tab, w.app().state.section), (Tab::Library, 20));
    w.search("shepherd", "henry");
    w.app().act(Action::Open(Target::Note {
        commentary: "henry".into(),
        book: "PSA",
        chapter: 23,
        verse: 1,
        at: At::Entry(0),
    }));
    w.settle();
    assert_eq!((w.app().tab, w.app().reading), (Tab::Commentary, false));
    assert_eq!(w.app().state.commentary, "henry");
    assert!(!w.app().commentary.marked().is_empty());
}

#[test]
fn a_cited_verse_opens_the_confession_there() {
    let mut w = open(WIDE);
    w.go("Rom 8:28");
    let citation = library::citations("ROM")[&8][&28][0].clone();
    w.app().act(Action::Cite(citation.clone()));
    w.settle();
    let state = &w.app().state;
    assert_eq!((&state.work, state.section), (&citation.0, citation.1));
    assert_eq!(w.app().tab, Tab::Library);
}

#[test]
fn library_works_remember_their_place() {
    let mut w = open(WIDE);
    w.app().open_work("institutes", Some(5));
    w.app().open_work("heidelberg", Some(2));
    w.app().open_work("institutes", None);
    assert_eq!(w.app().state.section, 5);
}

#[test]
fn translations_can_be_added_and_rejected() {
    let mut w = open(WIDE);
    let xml = r#"<bible><book number="1"><chapter number="1"><verse number="1">Test words.</verse></chapter></book></bible>"#;
    let list = vec![("Mine.xml".into(), Ok(xml.into())), ("Other.xml".into(), Ok(b"<a/>".to_vec()))];
    w.app().import_translations(list);
    w.settle();
    assert_eq!(w.app().state.version, "Mine.xml");
    w.harness.get_by_label_contains("Not a Bible in the expected XML format: Other.xml.");
    w.press("Dismiss");
    w.go("Gen 1:1");
    w.app().act(Action::Tap { verse: 1, version: "Mine.xml".into() });
    assert!(w.app().verse_to_copy().unwrap().starts_with("Test words. (Genesis 1:1"));
    w.go("Exod 1");
    w.picture("missing-chapter");
}

#[test]
fn every_page_draws() {
    let mut w = open(PHONE);
    for commentary in &library::MANIFEST.commentaries {
        w.app().state.commentary = commentary.id.clone();
        let book = &commentary.books[0];
        w.app().go(refs::Ref { book: &library::book(book).id, chapter: 1, verse: 1 }, None);
        w.app().show_tab(Tab::Commentary);
        w.settle();
    }
    for work in &library::MANIFEST.library {
        w.app().show_tab(Tab::Library);
        w.app().open_work(&work.id, Some(0));
        w.settle();
    }
}

#[test]
fn clicking_the_text_chooses_a_verse_and_follows_links() {
    let mut w = open(WIDE);
    w.go("Rom 8:28");
    w.app().state.verse = 0;
    let click = |w: &mut Window, x: f32, y: f32| {
        let pos = pos2(x, y);
        w.harness.hover_at(pos);
        w.harness.step();
        for pressed in [true, false] {
            w.harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            w.harness.step();
        }
        w.settle();
    };
    click(&mut w, 300.0, 425.0); // the middle of the pane, where the verse was brought
    let verse = w.app().state.verse;
    assert!((27..=29).contains(&verse), "chose {verse}");
    assert!(w.app().verse_to_copy().is_some(), "the verse bar is up");
    w.harness.key_press(Key::Escape);
    w.settle();
    assert!(w.app().verse_to_copy().is_none());
}

#[test]
fn the_wheel_scrolls() {
    let mut w = open(WIDE);
    w.go("Ps 119");
    w.harness.hover_at(pos2(300.0, 400.0));
    let delta = vec2(0.0, -300.0);
    w.harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta,
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    w.settle();
    assert!(w.app().reader.offset > 100.0, "at {}", w.app().reader.offset);
}

#[test]
fn the_panel_symbol_hides_and_shows_the_panel() {
    let mut w = open(WIDE);
    w.press("Hide study panel");
    assert!(w.app().settings.panel_hidden);
    w.press("Show study panel");
    assert!(!w.app().settings.panel_hidden);
}

#[test]
fn tabs_stay_on_one_line() {
    for (width, share) in [(801.0, 20.0), (801.0, 46.0), (1000.0, 20.0), (360.0, 46.0)] {
        let mut w = open(vec2(width, 600.0));
        w.app().settings.panel_width = share;
        w.app().show_tab(Tab::Commentary);
        w.settle();
        w.go("Rom 8");
        w.app().show_tab(Tab::Commentary);
        w.settle();
        let mut right = 0.0;
        for label in ["Commentary", "Library", "My notes", "Search"] {
            let rect = w.harness.get_by_role_and_label(Role::Button, label).rect();
            assert!(rect.height() < 40.0 && rect.min.x >= right - 1.0 && rect.max.x <= width + 1.0, "{label} {rect}");
            right = rect.max.x;
        }
        w.picture(&format!("tabs-{width}-{share}"));
    }
}

#[test]
fn windows_share_notes_without_overwriting_them() {
    let w = open(WIDE);
    let ctx = w.harness.ctx.clone();
    let shared = Arc::new(Mutex::new(Shared::load()));
    let mut one = App::in_window(&ctx, shared.clone(), 2, None);
    let mut two = App::in_window(&ctx, shared, 3, Some(one.state.clone()));
    one.go(refs::parse("John 3:16").unwrap(), None);
    two.go(refs::parse("Rom 8:28").unwrap(), None);
    one.set_mark(|m| m.note = "From one".into());
    two.set_mark(|m| m.note = "From two".into());
    one.set_mark(|m| m.hl = "y".into());
    let saved: store::Marks = store::read("marks");
    assert_eq!((saved["JHN.3.16"].note.as_str(), saved["JHN.3.16"].hl.as_str()), ("From one", "y"));
    assert_eq!(saved["ROM.8.28"].note, "From two");
    assert_eq!((one.state.book.as_str(), two.state.book.as_str()), ("JHN", "ROM"), "each keeps its own place");
}
