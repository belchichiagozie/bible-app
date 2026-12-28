//! The Mac's windows. Closing the last one leaves the app open, as in a browser.
//!
//! eframe ends the app when its own window closes, so that one stays hidden and draws nothing. Every
//! window the user sees is a child of it, with an `App` of its own.
use crate::{
    TITLE,
    app::{App, Command, Shared},
    menu::Menu,
};
use eframe::egui::{self, Context, IconData, Rect, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, vec2};
use objc2::{
    ClassType, msg_send,
    rc::Retained,
    runtime::{AnyClass, Imp, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSUserInterfaceItemIdentification, NSWindow, NSWindowOcclusionState, NSWindowOrderingMode,
};
use objc2_foundation::{MainThreadMarker, NSString};
use std::sync::{Arc, Mutex};

const SIZE: egui::Vec2 = vec2(1200.0, 820.0);
/// How many closed windows and tabs to keep for reopening.
const KEPT: usize = 20;

struct Window {
    id: ViewportId,
    /// Finds the window among AppKit's.
    name: String,
    app: Arc<Mutex<App>>,
    builder: ViewportBuilder,
    /// Where to show the window, until it has been.
    spot: Arc<Mutex<Option<Spot>>>,
}

/// Where a window that has just been made belongs.
struct Spot {
    /// The window to be a tab of.
    beside: Option<String>,
    /// The size, its bars included.
    size: Option<Vec2>,
}

struct Closed {
    app: Arc<Mutex<App>>,
    /// If it was a tab, another tab of the same window.
    beside: Option<String>,
}

pub struct Windows {
    list: Vec<Window>,
    menu: Menu,
    shared: Arc<Mutex<Shared>>,
    made: u64,
    /// The last to close is at the end.
    closed: Vec<Closed>,
    started: bool,
}

/// The window that eframe needs, which must never be noticed.
pub fn hidden_window() -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size([1.0, 1.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_active(false)
        .with_visible(false)
        .with_icon(IconData::default()) // none, or eframe puts its own in place of the app's
}

/// Have a tab count as hidden from the moment another covers it.
///
/// macOS takes a little longer to say so. A tab painted meanwhile waits a second for the screen to
/// take the picture, and the whole app waits with it, with the new tab still blank. wgpu does not
/// paint a window that says it is hidden.
fn skip_covered_tabs() {
    extern "C-unwind" fn occlusion_state(window: &NSWindow, _: Sel) -> NSWindowOcclusionState {
        // SAFETY: this is the method of NSWindow that this one stands in for, with the type it has there.
        let state: NSWindowOcclusionState = unsafe { msg_send![super(window, NSWindow::class()), occlusionState] };
        let covered = window.tabGroup().and_then(|g| g.selectedWindow()).is_some_and(|front| &*front != window);
        if covered { state.difference(NSWindowOcclusionState::Visible) } else { state }
    }
    let class = AnyClass::get(c"WinitWindow"); // what winit calls the class of its windows
    debug_assert!(class.is_some(), "winit has renamed its class");
    let Some(class) = class else { return };
    // SAFETY: the function has the signature that AppKit documents for this method, and the types say so.
    unsafe {
        let function = occlusion_state as extern "C-unwind" fn(&NSWindow, Sel) -> NSWindowOcclusionState;
        let class = std::ptr::from_ref(class).cast_mut();
        objc2::ffi::class_addMethod(class, sel!(occlusionState), std::mem::transmute::<_, Imp>(function), c"Q@:".as_ptr());
    }
}

fn find(name: &str) -> Option<Retained<NSWindow>> {
    let windows = NSApplication::sharedApplication(MainThreadMarker::new()?).windows();
    windows.iter().find(|w| w.identifier().is_some_and(|i| i.to_string() == name))
}

/// Another tab of the window with this name.
fn neighbour(name: &str) -> Option<String> {
    let tabs = find(name)?.tabbedWindows()?;
    tabs.iter().filter_map(|w| w.identifier()).map(|i| i.to_string()).find(|other| other != name)
}

impl Spot {
    /// Show a window for the first time. Until now its title has been its name.
    fn show(self, name: &str, title: &str) {
        let Some(main) = MainThreadMarker::new() else { return };
        let windows = NSApplication::sharedApplication(main).windows();
        let Some(window) = windows.iter().find(|w| w.title().to_string() == name) else { return };
        window.setIdentifier(Some(&NSString::from_str(name)));
        window.setTitle(&NSString::from_str(title));
        let mut frame = window.frame();
        if let Some(beside) = self.beside.and_then(|name| find(&name)) {
            if beside.isMiniaturized() {
                beside.deminiaturize(None);
            }
            frame = beside.frame();
            beside.addTabbedWindow_ordered(&window, NSWindowOrderingMode::Above);
        } else if let Some(size) = self.size {
            frame.origin.y += frame.size.height - f64::from(size.y); // y goes up; keep the top where it is
            (frame.size.width, frame.size.height) = (size.x.into(), size.y.into());
        }
        // macOS makes a window taller to fit a tab bar and leaves it so, once for every tab opened.
        window.setFrame_display(frame, true);
        window.makeKeyAndOrderFront(None);
    }
}

impl Windows {
    pub fn new(ctx: &Context) -> muda::Result<Self> {
        let shared = Arc::new(Mutex::new(Shared::load()));
        let menu = Menu::new(ctx)?;
        skip_covered_tabs();
        if let Some(main) = MainThreadMarker::new() {
            // New Window and New Tab do as they say, whatever the Mac is set to prefer.
            NSWindow::setAllowsAutomaticWindowTabbing(false, main);
        }
        let mut windows = Self { list: Vec::new(), menu, shared, made: 0, closed: Vec::new(), started: false };
        windows.open(ctx, false);
        Ok(windows)
    }

    /// The window in front, or the last that was.
    fn front(&self) -> Option<&Window> {
        let front = self.shared.lock().unwrap().front;
        self.list.iter().find(|w| Some(w.id) == front).or(self.list.last())
    }

    /// Open a tab of the front window, or a window a little below and to the right of it, at the passage
    /// it shows. With no window open, open one as the last to close was.
    fn open(&mut self, ctx: &Context, tab: bool) {
        let front = self.front();
        let beside = front.filter(|_| tab).map(|w| w.name.clone());
        let step = if front.is_some() && !tab { 28.0 } else { 0.0 };
        let from = front.map(|w| &w.app).or(self.closed.last().map(|c| &c.app)).map(|app| {
            let app = app.lock().unwrap();
            (app.state.clone(), app.frame)
        });
        let (state, frame) = from.unzip();
        let mut app = App::in_window(ctx, self.shared.clone(), self.made + 1, state);
        app.in_menu_bar = true;
        let frame = frame.flatten().map(|(outer, inner)| (outer.translate(vec2(step, step)), inner));
        self.add(ctx, Arc::new(Mutex::new(app)), beside, frame);
    }

    /// Bring back the last window or tab to close, a tab in the window it was in if that is still open.
    fn reopen(&mut self, ctx: &Context) {
        let Some(Closed { app, beside }) = self.closed.pop() else { return };
        let beside = beside.and_then(|name| self.list.iter().find(|w| w.name == name).or(self.front())).map(|w| w.name.clone());
        let frame = {
            let mut app = app.lock().unwrap();
            app.reopen();
            app.frame
        };
        self.add(ctx, app, beside, frame);
    }

    fn add(&mut self, ctx: &Context, app: Arc<Mutex<App>>, mut beside: Option<String>, frame: Option<(Rect, Vec2)>) {
        // A tab asked for a moment ago may not be there yet, so join the window it is to join.
        while let Some(window) = self.list.iter().find(|w| Some(&w.name) == beside.as_ref())
            && let Some(Spot { beside: Some(further), .. }) = &*window.spot.lock().unwrap()
        {
            beside = Some(further.clone());
        }
        self.made += 1;
        let id = ViewportId::from_hash_of(("window", self.made));
        let name = format!("study-bible-{}", self.made);
        let mut builder = ViewportBuilder::default()
            .with_title(&name)
            .with_visible(false) // `Spot::show` shows it, once it knows whether it is a tab
            .with_inner_size(SIZE)
            .with_min_inner_size([360.0, 500.0])
            .with_transparent(false); // or it takes after the hidden window, and the title bar is see-through
        if let Some((outer, inner)) = frame {
            builder = builder.with_position(outer.min).with_inner_size(inner);
        }
        self.shared.lock().unwrap().front = Some(id);
        ctx.send_viewport_cmd_to(id, ViewportCommand::RequestPaintWhileHidden);
        let spot = Arc::new(Mutex::new(Some(Spot { beside, size: frame.map(|f| f.0.size()) })));
        self.list.push(Window { id, name, app, builder, spot });
    }

    pub fn count(&self) -> usize {
        self.list.len()
    }

    fn obey(&mut self, ctx: &Context, command: Command) {
        match command {
            Command::NewWindow => self.open(ctx, false),
            Command::NewTab => self.open(ctx, true),
            Command::ReopenTab => self.reopen(ctx),
            // The Dock icon was clicked with nothing to show; a minimised window comes back by itself.
            Command::Reopen if !self.list.is_empty() => {}
            Command::Reopen => self.open(ctx, false),
            command => {
                if self.list.is_empty() {
                    self.open(ctx, false);
                }
                if let Some(window) = self.front() {
                    window.app.lock().unwrap().pending.push(command);
                    ctx.request_repaint_of(window.id);
                }
            }
        }
    }
}

impl eframe::App for Windows {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let before = (self.made, self.list.len());
        let closed = &mut self.closed;
        self.list.retain(|window| {
            let gone = window.app.lock().unwrap().closed;
            if gone {
                closed.push(Closed { app: window.app.clone(), beside: neighbour(&window.name) });
            }
            !gone
        });
        self.closed.drain(..self.closed.len().saturating_sub(KEPT));
        let panel = self.front().map(|w| {
            let app = w.app.lock().unwrap();
            (app.settings.panel_hidden, !app.narrow)
        });
        for command in self.menu.update(panel, !self.closed.is_empty()) {
            self.obey(ctx, command);
        }
        if !self.started || before != (self.made, self.list.len()) {
            // `ui` has to run for a window to come or go, though its own is hidden.
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx();
        if !self.started {
            self.started = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false)); // eframe shows it after the first frame
        }
        for window in &self.list {
            let (app, spot, name) = (window.app.clone(), window.spot.clone(), window.name.clone());
            ctx.show_viewport_deferred(window.id, window.builder.clone(), move |ui, _| {
                let mut app = app.lock().unwrap();
                app.draw(ui);
                if let Some(spot) = spot.lock().unwrap().take() {
                    spot.show(&name, &app.title());
                }
                if ui.input(|i| i.viewport().close_requested()) {
                    app.close();
                    ui.ctx().request_repaint_of(ViewportId::ROOT);
                }
            });
        }
    }
}
