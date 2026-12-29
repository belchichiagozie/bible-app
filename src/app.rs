//! The window: reader, study panel, navigation, notes and settings.
use crate::{
    doc::{Doc, Goto, Page},
    find::{self, Found, Term},
    library::{self, Citation, MANIFEST, ref_name},
    pages::{self, Content},
    plan::{self, Day, Passage, Plan, Readings},
    platform,
    refs::{self, Ref},
    search::{self, At, Results, Target},
    store::{self, Marks, PANEL_WIDTH, Settings, State},
    theme::{self, SANS},
    translations,
};
use eframe::egui::{
    self, Align, Button, ComboBox, Context, CursorIcon, EventFilter, Frame, Id, Key, Layout, Margin, Modifiers, Panel,
    Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, ThemePreference, Ui, Vec2, ViewportCommand, ViewportId, pos2, vec2,
};
use std::{
    ops::Range,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Go(Ref),
    /// Choose a verse, in the translation it was tapped in.
    Tap { verse: u32, version: String },
    OpenWork(String),
    /// Turn to the next section of a library work, or the one before.
    Turn(bool),
    Cite(Citation),
    Open(Target),
    Fold(usize),
    /// Show this day's readings.
    Day(Day),
    /// Stop marking out the day's reading.
    WholeChapter,
    NextChapter,
}

/// What the menu bar can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// `windows` sees to these four.
    NewWindow,
    NewTab,
    ReopenTab,
    /// The Dock icon was clicked with no window open.
    Reopen,
    Settings,
    Import,
    Export,
    Restore,
    /// Show or hide the study panel.
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Today,
    Commentary,
    Library,
    Notes,
    Search,
}

const TABS: [(Tab, &str); 5] =
    [(Tab::Today, "Today"), (Tab::Commentary, "Commentary"), (Tab::Library, "Library"), (Tab::Notes, "My notes"), (Tab::Search, "Search")];

/// Where the reader was before a jump.
struct Place {
    book: String,
    chapter: u32,
    verse: u32,
    commentary: String,
    work: String,
    section: usize,
    reading: bool,
    tab: Tab,
    reader_top: f32,
    study_top: f32,
    passage: Option<Passage>,
}

/// Below this width the Bible and the study panel take turns.
const NARROW: f32 = 800.0;

pub struct App {
    pub state: State,
    pub marks: Marks,
    pub settings: Settings,
    files: Vec<String>,
    plans: Arc<Vec<Plan>>,
    /// The day whose readings are shown, and the day it is.
    day: Day,
    today: Day,
    /// The reading being read, whose verses stand out until the reader goes elsewhere.
    passage: Option<Passage>,

    pub reader: Doc,
    pub plan: Doc,
    pub commentary: Doc,
    pub shelf: Doc,
    pub work: Doc,
    notes: Doc,
    pub results: Doc,
    /// Where each part of the commentary page is.
    parts: Vec<(At, Range<usize>)>,
    text_start: usize,

    pub tab: Tab,
    /// On a narrow screen, whether the Bible is showing.
    pub reading: bool,
    trail: Vec<Place>,
    /// A run of page turns counts as one step for Back.
    turning: bool,

    query: String,
    scope: String,
    find_work: String,
    searching: Option<mpsc::Receiver<Results>>,
    terms: Vec<Term>,

    /// The verse bar, with the translation the verse was tapped in.
    tapped: Option<String>,
    note: Option<String>,
    settings_open: bool,
    removing: Option<String>,
    message: String,
    problem: String,
    shared: Arc<Mutex<Shared>>,
    seen: u64,
    /// Tells this window's controls from another's.
    number: u64,
    /// Settings are in a menu bar, and so need no button in the window.
    pub in_menu_bar: bool,
    pub pending: Vec<Command>,
    pub closed: bool,
    pub narrow: bool,
    /// Where the window is, its title and tab bars included, and the size inside them.
    pub frame: Option<(Rect, Vec2)>,
    /// The title the window has been given.
    titled: String,
}

/// What every window has in common. A window takes in the others' changes before it draws, and passes
/// on its own at once, so no window can save over another's notes.
pub struct Shared {
    marks: Marks,
    settings: Settings,
    files: Vec<String>,
    plans: Arc<Vec<Plan>>,
    changes: u64,
    windows: Vec<ViewportId>,
    /// The window last in front.
    pub front: Option<ViewportId>,
}

impl Shared {
    pub fn load() -> Self {
        let (marks, settings, files) = (store::read("marks"), store::read("settings"), translations::list());
        let plans = Arc::new(plan::list());
        Self { marks, settings, files, plans, changes: 0, windows: Vec::new(), front: None }
    }
}

impl App {
    pub fn new(ctx: &Context) -> Self {
        Self::in_window(ctx, Arc::new(Mutex::new(Shared::load())), 0, None)
    }

    /// One of several windows, opened at `state` or else where the reader last was.
    pub fn in_window(ctx: &Context, shared: Arc<Mutex<Shared>>, number: u64, state: Option<State>) -> Self {
        if number <= 1 {
            theme::install(ctx);
        }
        let (marks, settings, files, plans, seen) = {
            let s = shared.lock().unwrap();
            (s.marks.clone(), s.settings.clone(), s.files.clone(), s.plans.clone(), s.changes)
        };
        let mut app = Self {
            state: state.unwrap_or_else(|| store::read("state")),
            marks,
            settings,
            files,
            plans,
            day: Day::today(),
            today: Day::today(),
            passage: None,
            reader: Doc::default(),
            plan: Doc::default(),
            commentary: Doc::default(),
            shelf: Doc::default(),
            work: Doc::default(),
            notes: Doc::default(),
            results: Doc::default(),
            parts: Vec::new(),
            text_start: 0,
            tab: Tab::Commentary,
            reading: true,
            trail: Vec::new(),
            turning: false,
            query: String::new(),
            scope: "bible".into(),
            find_work: String::new(),
            searching: None,
            terms: Vec::new(),
            tapped: None,
            note: None,
            settings_open: false,
            removing: None,
            message: String::new(),
            problem: String::new(),
            shared,
            seen,
            number,
            in_menu_bar: false,
            pending: Vec::new(),
            closed: false,
            narrow: false,
            frame: None,
            titled: String::new(),
        };
        app.check_state();
        app.apply_theme(ctx);
        show(&mut app.results, pages::message("Type in the search box and press Return."));
        show(&mut app.shelf, pages::shelf(""));
        app.render_reader();
        app.render_commentary();
        app.render_work();
        app.render_notes();
        app.render_plan();
        app
    }

    /// Saved values may name things that are gone.
    fn check_state(&mut self) {
        let s = &mut self.state;
        if !library::is_book(&s.book) {
            *s = State { version: s.version.clone(), ..State::default() };
        }
        s.chapter = s.chapter.clamp(1, library::book(&s.book).chapters);
        if library::commentary(&s.commentary).is_none() {
            s.commentary = State::default().commentary;
        }
        if library::work(&s.work).is_none() {
            s.work.clear();
        }
        self.check_versions();
        self.settings.size = self.settings.size.clamp(14.0, 28.0);
        self.settings.panel_width = self.settings.panel_width.clamp(20.0, 75.0);
    }

    fn versions(&self) -> Vec<String> {
        self.files.iter().cloned().chain(translations::BUILT_IN.iter().map(|b| b.0.to_owned())).collect()
    }

    fn check_versions(&mut self) {
        let versions = self.versions();
        if !versions.contains(&self.state.version) {
            self.state.version = versions[0].clone();
        }
        if self.state.second == self.state.version || !versions.contains(&self.state.second) {
            self.state.second.clear();
        }
    }

    // ---------------------------------------------------------- other windows

    /// Take in what other windows have changed.
    fn sync(&mut self) {
        let shared = self.shared.lock().unwrap();
        if shared.changes == self.seen {
            return;
        }
        self.seen = shared.changes;
        self.marks = shared.marks.clone();
        self.files = shared.files.clone();
        self.plans = shared.plans.clone();
        // Each window keeps its own panel as it is.
        let Settings { panel_width, panel_hidden, .. } = self.settings;
        self.settings = Settings { panel_width, panel_hidden, ..shared.settings.clone() };
        drop(shared);
        self.check_versions();
        self.render_notes();
        self.render_plan();
        self.repaint_reader();
    }

    /// Pass on what this window has changed.
    fn publish(&mut self) {
        let mut shared = self.shared.lock().unwrap();
        shared.marks = self.marks.clone();
        shared.settings = self.settings.clone();
        shared.files = self.files.clone();
        shared.plans = self.plans.clone();
        shared.changes += 1;
        self.seen = shared.changes;
    }

    fn wake_others(&self, ctx: &Context) {
        let here = ctx.viewport_id();
        for id in self.shared.lock().unwrap().windows.iter().filter(|id| **id != here) {
            ctx.request_repaint_of(*id);
        }
    }

    fn id(&self, name: &str) -> Id {
        control(self.number, name)
    }

    /// Keep what the window holds before it goes, a note being written included.
    pub fn close(&mut self) {
        if let Some(text) = self.note.take() {
            self.set_mark(|m| m.note = text.trim().to_owned());
        }
        self.save_state();
        self.closed = true;
    }

    /// Show again what was closed, just as it was, in a new window.
    pub fn reopen(&mut self) {
        self.closed = false;
        self.titled.clear();
    }

    // ---------------------------------------------------------- saving

    fn save<T: serde::Serialize>(name: &str, value: &T, problem: &mut String) {
        if let Err(e) = store::write(name, value) {
            *problem = format!("Could not save your {}: {e}", if name == "marks" { "notes" } else { name });
        }
    }

    fn save_state(&mut self) {
        Self::save("state", &self.state, &mut self.problem);
    }

    fn save_settings(&mut self) {
        Self::save("settings", &self.settings, &mut self.problem);
        self.publish();
    }

    fn save_marks(&mut self) {
        Self::save("marks", &self.marks, &mut self.problem);
        self.publish();
        self.render_notes();
        self.repaint_reader();
    }

    // ---------------------------------------------------------- pages

    fn render_reader(&mut self) {
        show(&mut self.reader, pages::reader(&self.state, &self.marks, self.passage.as_ref()));
    }

    /// Show changed highlights without moving the text.
    fn repaint_reader(&mut self) {
        let content = pages::reader(&self.state, &self.marks, self.passage.as_ref());
        self.reader.set(content.blocks, content.open);
        self.reader.goto = Some(Goto::Offset(self.reader.offset));
    }

    fn render_commentary(&mut self) {
        let (content, parts) = pages::commentary(&self.state);
        self.parts = parts;
        show(&mut self.commentary, content);
    }

    fn render_work(&mut self) {
        if self.state.work.is_empty() {
            return;
        }
        let last = library::library_book(&self.state.work).sections.len() - 1;
        self.state.section = self.state.section.min(last);
        self.state.places.insert(self.state.work.clone(), self.state.section);
        let (content, start) = pages::work(&self.state.work, self.state.section);
        self.text_start = start;
        show(&mut self.work, content);
        self.save_state();
    }

    fn render_notes(&mut self) {
        let offset = self.notes.offset;
        show(&mut self.notes, pages::notes(&self.marks));
        self.notes.goto = Some(Goto::Offset(offset));
    }

    fn render_plan(&mut self) {
        show(&mut self.plan, pages::plan(&self.plans, self.day));
    }

    // ---------------------------------------------------------- daily readings

    /// The first plan that covers the day shown.
    fn readings(&self) -> Option<&Readings> {
        self.plans.iter().find_map(|p| p.days.get(&self.day))
    }

    pub fn show_day(&mut self, day: Day) {
        self.day = day;
        self.render_plan();
    }

    /// Move on at midnight, unless another day is being looked at.
    fn note_date(&mut self) {
        let now = Day::today();
        if now != self.today {
            let following = self.day == self.today;
            self.today = now;
            if following {
                self.show_day(now);
            }
        }
    }

    pub fn open_reading(&mut self, passage: Passage) {
        let to = passage.start();
        self.go(to, None);
        self.passage = Some(passage);
        self.render_reader();
    }

    fn day_picker(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            for (symbol, label, by) in [("‹", "Previous day", -1), ("›", "Next day", 1)] {
                let button = ui.button(symbol).on_hover_text(label);
                button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                if button.clicked() {
                    self.show_day(Day(self.day.0 + by));
                }
            }
            if self.day != self.today && ui.button("Back to today").clicked() {
                self.show_day(self.today);
            }
        });
        ui.label(RichText::new(self.day.long()).size(18.0).family(theme::family(SANS, true)));
        let Some(readings) = self.readings().cloned() else { return };
        if !readings.name.is_empty() {
            ui.weak(&readings.name);
        }
        for passage in readings.passages {
            let button = Button::new(&passage.label).selected(self.passage.as_ref() == Some(&passage));
            if ui.add_sized([ui.available_width(), 38.0], button).clicked() {
                self.open_reading(passage);
            }
        }
    }

    /// Opens a library work where it was left, or at `section`.
    pub fn open_work(&mut self, id: &str, section: Option<usize>) {
        self.state.work = id.to_owned();
        self.state.section = section.or_else(|| self.state.places.get(id).copied()).unwrap_or(0);
        self.save_state();
        self.render_work();
    }

    fn open_citation(&mut self, Citation(work, section, _, paragraph, mark): &Citation) {
        self.show_tab(Tab::Library);
        self.open_work(work, Some(*section));
        if *paragraph == 0 && mark.is_empty() {
            return; // the whole article cites it
        }
        let block = self.text_start + paragraph;
        self.work.reveal(block..block + 1, |text| {
            let best: Vec<Range<usize>> = text.find(mark.as_str()).map(|at| at..at + mark.len()).into_iter().collect();
            Found { all: best.clone(), best }
        });
    }

    fn open_result(&mut self, target: Target) {
        let terms = self.terms.clone();
        match target {
            Target::Verse { book, chapter, verse } => self.go(Ref { book, chapter, verse }, None),
            Target::Note { commentary, book, chapter, verse, at } => {
                self.go(Ref { book, chapter, verse }, Some(commentary));
                self.show_tab(Tab::Commentary); // after go(), which turns phones to the Bible
                if let Some((_, blocks)) = self.parts.iter().find(|(part, _)| *part == at) {
                    self.commentary.reveal(blocks.clone(), |text| find::locate(text, &terms));
                }
            }
            Target::Section { work, section } => {
                self.show_tab(Tab::Library);
                self.open_work(&work, Some(section));
                self.work.reveal(0..self.work.blocks.len(), |text| find::locate(text, &terms));
            }
        }
    }

    pub fn act(&mut self, action: Action) {
        match action {
            Action::Go(to) => self.go(to, None),
            Action::Tap { verse, version } => {
                self.state.verse = verse;
                self.tapped = Some(version);
                self.save_state();
                self.repaint_reader();
                self.render_commentary();
            }
            Action::OpenWork(id) => self.open_work(&id, None),
            Action::Turn(forward) => {
                let section = self.state.section;
                self.state.section = if forward { section + 1 } else { section.saturating_sub(1) };
                self.render_work();
            }
            Action::Cite(citation) => self.open_citation(&citation),
            Action::Open(target) => self.open_result(target),
            Action::Fold(_) => {}
            Action::Day(day) => self.show_day(day),
            Action::WholeChapter => {
                self.passage = None;
                self.render_reader();
            }
            Action::NextChapter => self.step(true),
        }
    }

    // ---------------------------------------------------------- navigation

    pub fn show_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.reading = false;
    }

    fn study(&mut self) -> &mut Doc {
        match self.tab {
            Tab::Today => &mut self.plan,
            Tab::Commentary => &mut self.commentary,
            Tab::Library if self.state.work.is_empty() => &mut self.shelf,
            Tab::Library => &mut self.work,
            Tab::Notes => &mut self.notes,
            Tab::Search => &mut self.results,
        }
    }

    fn here(&mut self) -> Place {
        let s = &self.state;
        Place {
            book: s.book.clone(),
            chapter: s.chapter,
            verse: s.verse,
            commentary: s.commentary.clone(),
            work: s.work.clone(),
            section: s.section,
            reading: self.reading,
            tab: self.tab,
            reader_top: self.reader.offset,
            study_top: self.study().offset,
            passage: self.passage.clone(),
        }
    }

    fn show_place(&mut self) {
        self.tapped = None;
        self.save_state();
        self.render_reader();
        self.render_commentary();
    }

    /// Every move is a step for Back, except that a run of page turns counts as one.
    fn go_to(&mut self, to: Ref, commentary: Option<String>, turning: bool) {
        let moved = (to.book, to.chapter, to.verse) != (&self.state.book, self.state.chapter, self.state.verse);
        if moved && !(turning && self.turning) {
            let here = self.here();
            self.trail.push(here);
            self.turning = turning;
        }
        self.reading = true;
        if !turning {
            self.passage = None;
        }
        (self.state.book, self.state.chapter, self.state.verse) = (to.book.to_owned(), to.chapter, to.verse);
        if let Some(commentary) = commentary {
            self.state.commentary = commentary;
        }
        self.show_place();
    }

    pub fn go(&mut self, to: Ref, commentary: Option<String>) {
        self.go_to(to, commentary, false);
    }

    pub fn back(&mut self) {
        let Some(place) = self.trail.pop() else { return };
        self.turning = false; // the next page turn is a new run
        self.passage = place.passage;
        let s = &mut self.state;
        (s.book, s.chapter, s.verse, s.commentary) = (place.book, place.chapter, place.verse, place.commentary);
        if place.tab == Tab::Library {
            (s.work, s.section) = (place.work, place.section);
            self.render_work();
        }
        self.show_place();
        (self.tab, self.reading) = (place.tab, place.reading);
        self.reader.goto = Some(Goto::Offset(place.reader_top));
        self.study().goto = Some(Goto::Offset(place.study_top));
    }

    pub fn step(&mut self, forward: bool) {
        let books = library::books();
        let i = books.iter().position(|b| b.id == self.state.book).unwrap_or(0);
        let (i, chapter) = if forward {
            if self.state.chapter < books[i].chapters { (i, self.state.chapter + 1) } else { (i + 1, 1) }
        } else if self.state.chapter > 1 {
            (i, self.state.chapter - 1)
        } else {
            let Some(i) = i.checked_sub(1) else { return };
            (i, books[i].chapters)
        };
        if let Some(book) = books.get(i) {
            self.go_to(Ref { book: &book.id, chapter, verse: 0 }, None, true);
        }
    }

    pub fn set_versions(&mut self, version: String, second: String) {
        // Choosing the translation already on the right swaps the two.
        let second = if version == second { self.state.version.clone() } else { second };
        (self.state.version, self.state.second) = (version, second);
        self.check_versions();
        self.save_state();
        self.tapped = None; // it may name a translation no longer shown
        self.render_reader();
    }

    pub fn submit(&mut self, ctx: &Context, query: &str, scope: &str) {
        let query = query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        if let Some(to) = refs::parse(&query) {
            self.go(to, None);
            return;
        }
        if self.settings.panel_hidden {
            self.settings.panel_hidden = false;
            self.save_settings();
        }
        self.show_tab(Tab::Search);
        show(&mut self.results, pages::message("Searching…"));
        let (send, receive) = mpsc::channel();
        self.searching = Some(receive); // dropping the last one makes its result unwanted
        let (scope, version, ctx) = (scope.to_owned(), self.state.version.clone(), ctx.clone());
        let window = ctx.viewport_id();
        std::thread::spawn(move || {
            send.send(search::run(&query, &scope, &version)).ok();
            ctx.request_repaint_of(window);
        });
    }

    fn receive_results(&mut self) {
        let Some(receiver) = &self.searching else { return };
        match receiver.try_recv() {
            Ok(results) => {
                self.terms = results.terms.clone();
                show(&mut self.results, pages::results(&Arc::new(results)));
            }
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => show(&mut self.results, pages::message("The search failed.")),
        }
        self.searching = None;
    }

    pub fn is_searching(&self) -> bool {
        self.searching.is_some()
    }

    // ---------------------------------------------------------- verse actions

    fn mark_key(&self) -> String {
        format!("{}.{}.{}", self.state.book, self.state.chapter, self.state.verse)
    }

    pub fn set_mark(&mut self, change: impl FnOnce(&mut store::Mark)) {
        self.sync();
        let key = self.mark_key();
        let mut mark = self.marks.remove(&key).unwrap_or_default();
        change(&mut mark);
        if mark != store::Mark::default() {
            self.marks.insert(key, mark);
        }
        self.save_marks();
    }

    /// The chosen verse with its reference, for the clipboard.
    pub fn verse_to_copy(&self) -> Option<String> {
        let version = self.tapped.as_ref()?;
        let s = &self.state;
        let text = translations::bible_book(version, &s.book).get(&s.chapter)?.verse_text(s.verse);
        Some(format!("{text} ({}, {})", ref_name(&s.book, s.chapter, s.verse), translations::label(version)))
    }

    // ---------------------------------------------------------- translations and backup

    fn refresh_translations(&mut self) {
        translations::forget();
        self.files = translations::list();
        self.plans = Arc::new(plan::list());
        self.publish();
        self.render_plan();
        let before = (self.state.version.clone(), self.state.second.clone());
        self.check_versions();
        if before != (self.state.version.clone(), self.state.second.clone()) {
            self.save_state();
            self.render_reader();
        }
    }

    /// Add XML Bibles and reading plans, given as (file name, contents).
    pub fn import(&mut self, list: Vec<(String, std::io::Result<Vec<u8>>)>) {
        let (mut added, mut rejected, mut message) = (Vec::new(), Vec::new(), Vec::new());
        for (file, bytes) in list {
            if plan::is_plan(&file) {
                let text = bytes.map_err(|e| e.to_string()).and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()));
                match text.and_then(|t| plan::add(&file, &t)) {
                    Ok(title) => {
                        message.push(format!("Added {title}."));
                        self.show_tab(Tab::Today);
                    }
                    Err(e) => message.push(format!("{file} is not a reading plan: {e}.")),
                }
                continue;
            }
            let stem = if file.to_lowercase().ends_with(".xml") { &file[..file.len() - 4] } else { &file };
            let name = format!("{stem}.xml");
            let text = bytes.ok().and_then(|b| String::from_utf8(b).ok());
            match text.filter(|t| translations::parse(t).is_some()).map(|t| translations::save(&name, &t)) {
                Some(Ok(())) => added.push(name),
                _ => rejected.push(file),
            }
        }
        self.refresh_translations();
        if let Some(first) = added.first() {
            self.set_versions(first.clone(), self.state.second.clone());
        }
        if !added.is_empty() {
            let labels: Vec<String> = added.iter().map(|a| translations::label(a)).collect();
            message.push(format!("Added {}.", labels.join(", ")));
        }
        if !rejected.is_empty() {
            message.push(format!("Not a Bible in the expected XML format: {}.", rejected.join(", ")));
        }
        self.message = message.join(" ");
    }

    fn import_files(&mut self, paths: Vec<PathBuf>) {
        let name = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.import(paths.iter().map(|p| (name(p), std::fs::read(p))).collect());
    }

    pub fn restore(&mut self, text: &str) {
        self.message = match store::import(text) {
            Some(incoming) => {
                self.sync();
                let count = incoming.len();
                self.marks.extend(incoming);
                self.save_marks();
                format!("Restored {count} item(s).")
            }
            None => "That file is not a notes backup.".into(),
        };
    }

    fn apply_theme(&self, ctx: &Context) {
        ctx.set_theme(match self.settings.theme.as_str() {
            "light" => ThemePreference::Light,
            "dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        });
    }

    // ---------------------------------------------------------- drawing

    fn keys(&mut self, ctx: &Context) {
        if self.settings_open || self.note.is_some() || self.removing.is_some() {
            return;
        }
        let pressed = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::NONE, Key::BrowserBack) {
            if self.trail.is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.back();
        }
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        if pressed(Modifiers::ALT, Key::ArrowLeft) || pressed(Modifiers::COMMAND, Key::OpenBracket) {
            self.back();
        }
        if pressed(Modifiers::COMMAND, Key::Backslash) {
            self.toggle_panel();
        }
        if ctx.input(|i| i.modifiers.any()) {
            return;
        }
        if pressed(Modifiers::NONE, Key::ArrowLeft) {
            self.step(false);
        }
        if pressed(Modifiers::NONE, Key::ArrowRight) {
            self.step(true);
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.tapped = None;
        }
    }

    fn back_button(&mut self, ui: &mut Ui) {
        let from = self.trail.last().map(|p| ref_name(&p.book, p.chapter, p.verse));
        let label = from.as_ref().map_or("Back".to_owned(), |f| format!("Back to {f}"));
        let (button, colour) = symbol_button(ui, from.is_some(), &label);
        let (centre, stroke) = (button.rect.center(), Stroke::new(1.5, colour));
        let tip = centre - vec2(7.0, 0.0);
        ui.painter().line_segment([tip, centre + vec2(7.0, 0.0)], stroke);
        ui.painter().line(vec![tip + vec2(5.0, -5.0), tip, tip + vec2(5.0, 5.0)], stroke);
        if button.on_hover_text(label).clicked() {
            self.back();
        }
    }

    fn passage_pickers(&mut self, ui: &mut Ui) {
        let mut to = None;
        let here = library::book(&self.state.book);
        picker(ui, "Book", 150.0, &here.name, |ui| {
            for book in library::books() {
                if ui.selectable_label(book.id == here.id, &book.name).clicked() {
                    to = Some((book.id.as_str(), 1));
                }
            }
        });
        picker(ui, "Chapter", 58.0, &self.state.chapter.to_string(), |ui| {
            for chapter in 1..=here.chapters {
                if ui.selectable_label(chapter == self.state.chapter, chapter.to_string()).clicked() {
                    to = Some((here.id.as_str(), chapter));
                }
            }
        });
        if let Some((book, chapter)) = to {
            self.go(Ref { book, chapter, verse: 0 }, None);
        }
        if ui.button("‹").on_hover_text("Previous chapter").clicked() {
            self.step(false);
        }
        if ui.button("›").on_hover_text("Next chapter").clicked() {
            self.step(true);
        }
    }

    fn version_pickers(&mut self, ui: &mut Ui) {
        let versions = self.versions();
        let (mut version, mut second) = (self.state.version.clone(), self.state.second.clone());
        picker(ui, "Translation", 112.0, &translations::label(&version), |ui| {
            for v in &versions {
                ui.selectable_value(&mut version, v.clone(), translations::label(v));
            }
        });
        let shown = if second.is_empty() { "Compare with…".to_owned() } else { format!("+ {}", translations::label(&second)) };
        picker(ui, "Compare with another translation", 142.0, &shown, |ui| {
            if !second.is_empty() {
                ui.selectable_value(&mut second, String::new(), "Stop comparing");
            }
            for v in versions.iter().filter(|v| **v != self.state.version) {
                ui.selectable_value(&mut second, v.clone(), format!("+ {}", translations::label(v)));
            }
        });
        if (&version, &second) != (&self.state.version, &self.state.second) {
            self.set_versions(version, second);
        }
    }

    fn search_box(&mut self, ui: &mut Ui, spare: f32) {
        let scope_width = if ui.available_width() > 520.0 { 190.0 } else { 118.0 };
        let width = (ui.available_width() - scope_width - spare - 6.0).max(80.0);
        let id = self.id("search");
        let box_ = TextEdit::singleline(&mut self.query)
            .id(id)
            .hint_text("Search, or go to John 3:16")
            .margin(Margin::symmetric(10, 7))
            .desired_width(width);
        let response = ui.add(box_);
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let (query, scope) = (self.query.clone(), self.scope.clone());
            self.submit(ui.ctx(), &query, &scope);
        }
        let shown = library::commentary(&self.scope).map(|c| c.title.as_str())
            .or_else(|| library::work(&self.scope).map(|w| w.title.as_str())).unwrap_or("Bible");
        picker(ui, "Search in", scope_width, shown, |ui| {
            ui.selectable_value(&mut self.scope, "bible".into(), "Bible");
            // Luther on Galatians is there as a library work.
            let commentaries = MANIFEST.commentaries.iter().filter(|c| c.id != "luther").map(|c| (&c.group, &c.id, &c.title));
            let works = MANIFEST.library.iter().map(|w| (&w.group, &w.id, &w.title));
            for (group, items) in library::by_group(commentaries.chain(works), |(group, ..)| group.as_str()) {
                group_label(ui, &group);
                for (_, id, title) in items {
                    ui.selectable_value(&mut self.scope, id.clone(), title);
                }
            }
        });
    }

    fn open_settings(&mut self) {
        self.message.clear();
        self.settings_open = true;
        self.refresh_translations(); // picks up files copied into the folder by hand
    }

    pub fn toggle_panel(&mut self) {
        self.settings.panel_hidden = !self.settings.panel_hidden;
        self.save_settings();
    }

    pub fn command(&mut self, command: Command) {
        if self.note.is_some() || self.removing.is_some() {
            return; // finish that first
        }
        match command {
            Command::NewWindow | Command::NewTab | Command::ReopenTab | Command::Reopen => {}
            Command::Settings => self.open_settings(),
            Command::Panel => self.toggle_panel(),
            #[cfg(not(target_os = "android"))]
            Command::Import => {
                let files = platform::pick_translations();
                if !files.is_empty() {
                    self.import_files(files);
                }
            }
            #[cfg(not(target_os = "android"))]
            Command::Restore => {
                if let Some(path) = platform::pick_backup() {
                    self.restore(&std::fs::read_to_string(path).unwrap_or_default());
                }
            }
            Command::Export => match platform::export(&store::export(&self.marks)) {
                Ok(Some(message)) => self.message = message,
                Ok(None) => {}
                Err(e) => self.message = format!("Export failed: {e}"),
            },
            #[cfg(target_os = "android")]
            Command::Import | Command::Restore => {}
        }
    }

    fn header(&mut self, ui: &mut Ui, narrow: bool) {
        let p = theme::palette(ui.ctx());
        let frame = Frame::new().fill(p.panel).inner_margin(8.0);
        Panel::top("header").frame(frame).show(ui, |ui| {
            let one_line = ui.available_width() > 1100.0;
            ui.horizontal(|ui| {
                self.back_button(ui);
                self.passage_pickers(ui);
                if !narrow {
                    self.version_pickers(ui);
                }
                if one_line {
                    self.search_line(ui, narrow);
                }
            });
            if narrow {
                ui.horizontal(|ui| self.version_pickers(ui));
            }
            if !one_line {
                ui.horizontal(|ui| self.search_line(ui, narrow));
            }
        });
    }

    fn search_line(&mut self, ui: &mut Ui, narrow: bool) {
        let buttons = usize::from(!narrow) + usize::from(!self.in_menu_bar);
        self.search_box(ui, buttons as f32 * 40.0);
        if !narrow {
            self.panel_button(ui);
        }
        if !self.in_menu_bar && ui.button("⚙").on_hover_text("Settings and backup").clicked() {
            self.open_settings();
        }
    }

    fn panel_button(&mut self, ui: &mut Ui) {
        let hidden = self.settings.panel_hidden;
        let label = if hidden { "Show study panel" } else { "Hide study panel" };
        let (response, colour) = symbol_button(ui, true, label);
        // A window with its panel, filled in while that shows.
        let frame = Rect::from_center_size(response.rect.center(), vec2(18.0, 14.0));
        let panel = Rect::from_min_max(pos2(frame.max.x - 7.0, frame.min.y), frame.max);
        if !hidden {
            let right = egui::CornerRadius { ne: 3, se: 3, ..Default::default() };
            ui.painter().rect_filled(panel, right, colour.gamma_multiply(0.45));
        }
        let stroke = Stroke::new(1.5, colour);
        ui.painter().rect_stroke(frame, 3.0, stroke, egui::StrokeKind::Middle);
        ui.painter().vline(panel.min.x, frame.y_range(), stroke);
        let key = if cfg!(target_os = "macos") { "⌘\\" } else { "Ctrl+\\" };
        if response.on_hover_text(format!("{label} ({key})")).clicked() {
            self.toggle_panel();
        }
    }

    fn footer(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        Panel::bottom("footer").frame(Frame::new().fill(p.bg)).show(ui, |ui| {
            ui.columns(2, |columns| {
                for (ui, (label, reading)) in columns.iter_mut().zip([("Bible", true), ("Study", false)]) {
                    let on = self.reading == reading;
                    let text = RichText::new(label).family(theme::family(SANS, on)).color(if on { p.accent } else { p.muted });
                    if ui.add_sized([ui.available_width(), 46.0], Button::new(text).frame(false)).clicked() {
                        self.reading = reading;
                    }
                }
            });
        });
    }

    fn reader_pane(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        ui.painter().rect_filled(ui.max_rect(), 0.0, p.bg);
        let size = self.settings.size;
        let comparing = !self.state.second.is_empty();
        let page = Page { size, margin: 20.0, widest: size * if comparing { 64.0 } else { 38.0 }, top: 24.0 };
        let full = ui.available_width();
        if comparing && !page.stacks(full) {
            let width = page.text_width(full);
            let left = ui.cursor().min.x + (full - width) / 2.0;
            let y = ui.cursor().min.y;
            let font = egui::FontId::new(13.0, theme::family(SANS, true));
            for (i, version) in pages::versions(&self.state).iter().enumerate() {
                let x = left + i as f32 * (width + 1.4 * size) / 2.0;
                ui.painter().text(pos2(x, y + 15.0), egui::Align2::LEFT_CENTER, translations::label(version), font.clone(), p.accent);
            }
            ui.painter().hline(left..=left + width, y + 30.0, Stroke::new(1.0, p.line));
            ui.add_space(31.0);
        }
        if let Some(action) = self.reader.show(ui, &format!("{} reader", self.number), page) {
            self.act(action);
        }
    }

    fn study_pane(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        ui.painter().rect_filled(ui.max_rect(), 0.0, p.panel);
        ui.spacing_mut().item_spacing.y = 0.0;
        self.tabs(ui, p);
        ui.add_space(8.0);
        let inside = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            Frame::new().inner_margin(Margin::symmetric(18, 0)).show(ui, |ui| add(ui));
            ui.add_space(8.0);
        };
        match self.tab {
            Tab::Today => inside(ui, &mut |ui| self.day_picker(ui)),
            Tab::Commentary => inside(ui, &mut |ui| self.commentary_picker(ui)),
            Tab::Library if self.state.work.is_empty() => inside(ui, &mut |ui| {
                let edit = TextEdit::singleline(&mut self.find_work)
                    .hint_text("Find a book or author")
                    .margin(Margin::symmetric(10, 7))
                    .desired_width(f32::INFINITY);
                if ui.add(edit).changed() {
                    show(&mut self.shelf, pages::shelf(&self.find_work));
                }
            }),
            Tab::Library => inside(ui, &mut |ui| self.section_picker(ui)),
            _ => {}
        }
        let page = Page { size: self.settings.size - 1.0, margin: 18.0, widest: f32::INFINITY, top: 6.0 };
        let id = match self.tab {
            Tab::Library if self.state.work.is_empty() => "Shelf".to_owned(),
            tab => format!("{tab:?}"),
        };
        let id = format!("{} {id}", self.number);
        if let Some(action) = self.study().show(ui, &id, page) {
            self.act(action);
        }
    }

    /// The tabs share out the spare width, so that none has to wrap; in a very thin panel the text shrinks.
    fn tabs(&mut self, ui: &mut Ui, p: theme::Palette) {
        let width_at = |size: f32, label: &str| {
            let font = egui::FontId::new(size, theme::family(SANS, true)); // the wider, so that nothing shifts
            ui.painter().layout_no_wrap(label.to_owned(), font, p.ink).size().x
        };
        let full = ui.available_width();
        let total = |size| TABS.iter().map(|(_, label)| width_at(size, label)).sum::<f32>();
        let size = (15.0 * (full - 32.0) / total(15.0)).clamp(8.0, 15.0);
        let spare = (full - total(size)) / TABS.len() as f32;
        let widths = TABS.map(|(_, label)| width_at(size, label) + spare);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().button_padding.x = 0.0;
            for ((tab, label), width) in TABS.into_iter().zip(widths) {
                let on = self.tab == tab;
                let text = RichText::new(label).size(size).family(theme::family(SANS, on));
                let button = Button::new(text).frame(false).wrap_mode(egui::TextWrapMode::Extend);
                let response = ui.add_sized([width, 38.0], button);
                if on {
                    ui.painter().hline(response.rect.x_range(), response.rect.max.y - 1.0, Stroke::new(2.0, p.accent));
                }
                if response.clicked() {
                    self.show_tab(tab);
                }
            }
        });
    }

    fn commentary_picker(&mut self, ui: &mut Ui) {
        let shown = library::commentary(&self.state.commentary).map_or("", |c| c.title.as_str());
        let mut chosen = self.state.commentary.clone();
        let (covering, others): (Vec<_>, Vec<_>) =
            MANIFEST.commentaries.iter().partition(|c| c.books.contains(&self.state.book));
        picker(ui, "Commentary", ui.available_width(), shown, |ui| {
            for (group, items) in library::by_group(covering.into_iter(), |c| &c.group) {
                group_label(ui, &group);
                for c in items {
                    ui.selectable_value(&mut chosen, c.id.clone(), &c.title);
                }
            }
            // Keep commentaries that say nothing on this book out of the way.
            if !others.is_empty() {
                group_label(ui, &format!("Nothing on {}", library::book(&self.state.book).name));
                for c in others {
                    ui.selectable_value(&mut chosen, c.id.clone(), &c.title);
                }
            }
        });
        if chosen != self.state.commentary {
            self.state.commentary = chosen;
            self.save_state();
            self.render_commentary();
        }
    }

    fn section_picker(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 8.0;
        if ui.button("‹ All books").clicked() {
            self.state.work.clear();
            self.save_state();
            return;
        }
        let data = library::library_book(&self.state.work);
        let mut chosen = self.state.section;
        picker(ui, "Section", ui.available_width(), &data.sections[chosen].title, |ui| {
            let mut group = None;
            for (i, section) in data.sections.iter().enumerate() {
                if section.group.is_some() && section.group != group {
                    group = section.group.clone();
                    group_label(ui, section.group.as_deref().unwrap_or(""));
                }
                ui.selectable_value(&mut chosen, i, &section.title);
            }
        });
        if chosen != self.state.section {
            self.state.section = chosen;
            self.render_work();
        }
    }

    fn body(&mut self, ui: &mut Ui, narrow: bool) {
        let rect = ui.available_rect_before_wrap();
        let mut pane = |app: &mut Self, rect: Rect, id: &str, draw: fn(&mut Self, &mut Ui)| {
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(Layout::top_down(Align::Min)));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            draw(app, &mut child);
        };
        if narrow {
            if self.reading { pane(self, rect, "reader", Self::reader_pane) } else { pane(self, rect, "study", Self::study_pane) }
            return;
        }
        if self.settings.panel_hidden {
            pane(self, rect, "reader", Self::reader_pane);
            return;
        }
        let study = (rect.width() * self.settings.panel_width / 100.0).max(280.0).min(rect.width() - 320.0);
        let x = rect.max.x - study;
        pane(self, Rect::from_min_max(rect.min, pos2(x - 9.0, rect.max.y)), "reader", Self::reader_pane);
        pane(self, Rect::from_min_max(pos2(x, rect.min.y), rect.max), "study", Self::study_pane);
        self.divider(ui, rect, x - 4.5);
    }

    fn divider(&mut self, ui: &mut Ui, rect: Rect, x: f32) {
        let p = theme::palette(ui.ctx());
        let strip = Rect::from_center_size(pos2(x, rect.center().y), vec2(9.0, rect.height()));
        let response = ui.interact(strip, self.id("divider"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, "Resize the study panel"));
        ui.painter().rect_filled(strip, 0.0, p.bg);
        let lit = response.hovered() || response.dragged() || response.has_focus();
        ui.painter().vline(x, rect.y_range(), Stroke::new(if lit { 5.0 } else { 1.0 }, p.line));
        let before = self.settings.panel_width;
        if response.dragged() && let Some(pos) = response.interact_pointer_pos() {
            self.settings.panel_width = (rect.max.x - pos.x) / rect.width() * 100.0;
        }
        if response.double_clicked() {
            self.settings.panel_width = PANEL_WIDTH;
        }
        if response.clicked() {
            response.request_focus();
        }
        if response.has_focus() {
            let filter = EventFilter { horizontal_arrows: true, ..Default::default() }; // they turn pages elsewhere
            ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
            let arrow = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            self.settings.panel_width += 2.0 * (f32::from(arrow(Key::ArrowLeft)) - f32::from(arrow(Key::ArrowRight)));
        }
        self.settings.panel_width = self.settings.panel_width.clamp(20.0, 75.0);
        if response.drag_stopped() || (before != self.settings.panel_width && !response.dragged()) {
            self.save_settings();
        }
    }

    fn verse_bar(&mut self, ctx: &Context, narrow: bool) {
        if self.tapped.is_none() || (narrow && !self.reading) {
            return;
        }
        let p = theme::palette(ctx);
        let place = egui::Align2::CENTER_BOTTOM;
        egui::Area::new(self.id("versebar")).anchor(place, vec2(0.0, if narrow { -62.0 } else { -16.0 })).show(ctx, |ui| {
            Frame::popup(ui.style()).fill(p.panel).corner_radius(10).inner_margin(8.0).show(ui, |ui| {
                ui.set_max_width(ctx.content_rect().width() - 34.0);
                ui.horizontal_wrapped(|ui| {
                    let name = ref_name(&self.state.book, self.state.chapter, self.state.verse);
                    ui.label(RichText::new(name).family(theme::family(SANS, true)));
                    for (colour, label) in [("y", "Highlight yellow"), ("g", "Highlight green"), ("b", "Highlight blue")] {
                        let swatch = ui.add_sized([34.0, 32.0], Button::new("").fill(p.highlight(colour))).on_hover_text(label);
                        swatch.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                        if swatch.clicked() {
                            self.set_mark(|m| m.hl = colour.into());
                        }
                    }
                    if ui.button("Clear").clicked() {
                        self.set_mark(|m| m.hl.clear());
                    }
                    if ui.button("Note").clicked() {
                        self.note = Some(self.marks.get(&self.mark_key()).map(|m| m.note.clone()).unwrap_or_default());
                    }
                    if ui.button("Copy").clicked() {
                        if let Some(text) = self.verse_to_copy() {
                            platform::copy(ctx, text);
                        }
                        self.tapped = None;
                    }
                    if ui.button("×").on_hover_text("Close").clicked() {
                        self.tapped = None;
                    }
                });
            });
        });
    }

    fn note_dialog(&mut self, ctx: &Context) {
        let Some(mut text) = self.note.take() else { return };
        let (mut save, mut cancel) = (false, false);
        dialog(ctx, self.id("note")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() * 0.92 - 34.0).min(520.0));
            ui.heading(ref_name(&self.state.book, self.state.chapter, self.state.verse));
            let edit = ui.add(TextEdit::multiline(&mut text).id(self.id("note text")).desired_rows(8).desired_width(f32::INFINITY));
            edit.widget_info(|| {
                let mut info = egui::WidgetInfo::text_edit(true, "", &text, "");
                info.label = Some("Note".into());
                info
            });
            if !edit.has_focus() && ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                save = primary(ui, "Save").clicked();
                cancel = ui.button("Cancel").clicked();
            });
            cancel |= ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::NONE, Key::BrowserBack));
        });
        if save {
            self.set_mark(|m| m.note = text.trim().to_owned());
        } else if !cancel {
            self.note = Some(text);
        }
    }

    fn settings_dialog(&mut self, ctx: &Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        dialog(ctx, self.id("settings")).show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.set_width((screen.width() * 0.92 - 34.0).min(520.0));
            ui.heading("Settings");
            ScrollArea::vertical().max_height(screen.height() * 0.9 - 110.0).show(ui, |ui| self.settings_body(ui));
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                open = !primary(ui, "Done").clicked();
            });
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::NONE, Key::BrowserBack)) {
                open = false;
            }
        });
        self.settings_open = open;
        if !open {
            self.message.clear();
        }
    }

    fn settings_body(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let label = ui.label(format!("Text size {}", self.settings.size));
            ui.spacing_mut().slider_width = ui.available_width() - 10.0;
            let slider = egui::Slider::new(&mut self.settings.size, 14.0..=28.0).step_by(1.0).show_value(false);
            if ui.add(slider).labelled_by(label.id).changed() {
                self.save_settings();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Theme");
            let themes = [("", "System"), ("light", "Light"), ("dark", "Dark")];
            let shown = themes.iter().find(|t| t.0 == self.settings.theme).map_or("System", |t| t.1);
            let before = self.settings.theme.clone();
            picker(ui, "Theme", 130.0, shown, |ui| {
                for (theme, label) in themes {
                    ui.selectable_value(&mut self.settings.theme, theme.into(), label);
                }
            });
            if before != self.settings.theme {
                self.apply_theme(ui.ctx());
                self.save_settings();
            }
        });
        subheading(ui, "Your translations");
        if self.files.is_empty() {
            ui.weak("None yet.");
        }
        for file in self.files.clone() {
            ui.horizontal(|ui| {
                ui.label(translations::label(&file));
                if ui.button("Remove").clicked() {
                    self.removing = Some(file);
                }
            });
        }
        subheading(ui, "Your reading plans");
        if self.plans.is_empty() {
            ui.weak("None yet.");
        }
        for plan in self.plans.clone().iter() {
            ui.horizontal(|ui| {
                ui.label(&plan.title);
                if ui.button("Remove").clicked() {
                    self.removing = Some(plan.file.clone());
                }
            });
        }
        subheading(ui, "Add translations and reading plans");
        if platform::HAS_FILE_DIALOGS {
            if ui.button("Add files…").clicked() {
                self.command(Command::Import);
            }
            ui.weak("Translations are XML files and reading plans are text files. You can also drop them anywhere on the window, or copy translations into this folder:");
            ui.add(egui::Label::new(RichText::new(translations::folder().display().to_string()).weak()).wrap());
        } else {
            ui.weak(platform::HOW_TO_ADD);
        }
        subheading(ui, "Backup notes and highlights");
        ui.horizontal(|ui| {
            if ui.button("Export…").clicked() {
                self.command(Command::Export);
            }
            if platform::HAS_FILE_DIALOGS && ui.button("Restore…").clicked() {
                self.command(Command::Restore);
            }
        });
        if !platform::HAS_FILE_DIALOGS {
            ui.weak(platform::HOW_TO_RESTORE);
        }
        subheading(ui, "Sources and licences");
        let sources = translations::BUILT_IN.iter().map(|b| (b.1, b.3))
            .chain(MANIFEST.commentaries.iter().map(|c| (c.title.as_str(), c.licence.as_str())))
            .chain(MANIFEST.library.iter().map(|w| (w.title.as_str(), w.licence.as_str())));
        for (title, licence) in sources {
            ui.label(format!("• {title}: {licence}"));
        }
        ui.label("• Symbols: Ubuntu font (Ubuntu Font Licence), Noto Emoji (SIL Open Font Licence), emoji-icon-font (MIT).");
    }

    fn remove_dialog(&mut self, ctx: &Context) {
        let Some(file) = self.removing.clone() else { return };
        let plan = self.plans.iter().find(|p| p.file == file).map(|p| p.title.clone());
        dialog(ctx, self.id("remove")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label(format!("Remove {} from this device?", plan.clone().unwrap_or_else(|| translations::label(&file))));
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if primary(ui, "Remove").clicked() {
                    if let Err(e) = if plan.is_some() { plan::remove(&file) } else { translations::remove(&file) } {
                        self.message = format!("Could not remove it: {e}");
                    }
                    self.removing = None;
                    self.refresh_translations();
                }
                if ui.button("Cancel").clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    self.removing = None;
                }
            });
        });
    }

    fn problem_bar(&mut self, ui: &mut Ui) {
        if self.problem.is_empty() {
            return;
        }
        let p = theme::palette(ui.ctx());
        Panel::top("problem").frame(Frame::new().fill(p.yellow).inner_margin(8.0)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(&self.problem);
                if ui.button("Dismiss").clicked() {
                    self.problem.clear();
                }
            });
        });
    }

    /// How an import or a backup went, unless settings are open to say so.
    fn message_bar(&mut self, ui: &mut Ui) {
        if self.message.is_empty() || self.settings_open {
            return;
        }
        let p = theme::palette(ui.ctx());
        Panel::top("message").frame(Frame::new().fill(p.panel).inner_margin(8.0)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(&self.message);
                if ui.button("Dismiss").clicked() {
                    self.message.clear();
                }
            });
        });
    }

    /// What to call the window, which is also the name on its tab.
    pub fn title(&self) -> String {
        ref_name(&self.state.book, self.state.chapter, 0)
    }

    fn note_window(&mut self, ctx: &Context) {
        let (frame, focused) = ctx.input(|i| {
            let v = i.viewport();
            let frame = v.outer_rect.zip(v.inner_rect).map(|(o, i)| (o, i.size()));
            (frame, v.focused == Some(true))
        });
        self.frame = frame.or(self.frame);
        let mut shared = self.shared.lock().unwrap();
        let id = ctx.viewport_id();
        if !shared.windows.contains(&id) {
            shared.windows.push(id);
        }
        if focused && shared.front != Some(id) {
            shared.front = Some(id);
            ctx.request_repaint_of(ViewportId::ROOT); // the menu follows the front window
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.note_window(&ctx);
        self.sync();
        self.note_date();
        let seen = self.seen;
        self.receive_results();
        self.keys(&ctx);
        // Files can be dropped anywhere on the window.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.import_files(dropped);
        }
        if platform::take_arrivals() {
            self.refresh_translations();
            self.message = platform::take_message();
            if let Some(text) = platform::take_backup() {
                self.restore(&text);
            }
        }
        let narrow = ui.available_width() <= NARROW;
        self.narrow = narrow;
        for command in std::mem::take(&mut self.pending) {
            self.command(command);
        }
        self.header(ui, narrow);
        self.problem_bar(ui);
        self.message_bar(ui);
        if narrow {
            self.footer(ui);
        }
        self.body(ui, narrow);
        self.verse_bar(&ctx, narrow);
        self.note_dialog(&ctx);
        self.remove_dialog(&ctx);
        if self.removing.is_none() {
            self.settings_dialog(&ctx);
        }
        if seen != self.seen {
            self.wake_others(&ctx);
        }
        if self.in_menu_bar && self.titled != self.title() {
            self.titled = self.title();
            ctx.send_viewport_cmd(ViewportCommand::Title(self.titled.clone()));
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        platform::describe_screen(ctx, input);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let free = ui.ctx().content_rect();
        if free == ui.ctx().viewport_rect() {
            return self.draw(ui);
        }
        // A phone's system bars and keyboard cover the rest.
        behind_system_bars(ui);
        ui.scope_builder(egui::UiBuilder::new().max_rect(free), |ui| self.draw(ui));
    }
}

/// Colour what the clock and the phone's own buttons stand on. Their symbols suit the phone's theme, not the app's.
fn behind_system_bars(ui: &Ui) {
    let (ctx, screen, free) = (ui.ctx(), ui.ctx().viewport_rect(), ui.ctx().content_rect());
    let p = if ctx.system_theme() == Some(egui::Theme::Dark) { theme::DARK } else { theme::LIGHT };
    ui.painter().rect_filled(screen, 0.0, p.bg);
    ui.painter().rect_filled(Rect::from_min_max(screen.min, pos2(screen.max.x, free.min.y)), 0.0, p.panel);
}

fn show(doc: &mut Doc, content: Content) {
    doc.set(content.blocks, content.open);
    doc.goto = Some(content.goto.unwrap_or(Goto::Offset(0.0)));
}

/// A button to draw a symbol on, in the colour given back. `label` names it for screen readers.
fn symbol_button(ui: &mut Ui, enabled: bool, label: &str) -> (egui::Response, egui::Color32) {
    let button = Button::new("").min_size(vec2(34.0, 32.0));
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let p = theme::palette(ui.ctx());
    let colour = if enabled { p.ink } else { p.muted.gamma_multiply(0.5) };
    (response, colour)
}

/// The identity of a control in the window with this number.
pub fn control(window: u64, name: &str) -> Id {
    Id::unique((window, name))
}

fn dialog(ctx: &Context, id: Id) -> egui::Modal {
    egui::Modal::new(id).frame(Frame::popup(&ctx.style_of(ctx.theme())).corner_radius(10).inner_margin(16.0))
}

fn picker(ui: &mut Ui, id: &str, width: f32, shown: &str, add: impl FnOnce(&mut Ui)) {
    let combo = ComboBox::from_id_salt(id).width(width).selected_text(shown).truncate();
    let response = combo.show_ui(ui, |ui| {
        ui.spacing_mut().interact_size.y = 26.0;
        ui.spacing_mut().button_padding = vec2(8.0, 4.0);
        add(ui);
    });
    response.response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, id);
        info.current_text_value = Some(shown.to_owned());
        info
    });
}

fn group_label(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).small().weak());
}

fn subheading(ui: &mut Ui, label: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(label).family(theme::family(SANS, true)));
}

fn primary(ui: &mut Ui, label: &str) -> egui::Response {
    let p = theme::palette(ui.ctx());
    ui.add(Button::new(RichText::new(label).color(p.bg)).fill(p.accent))
}
