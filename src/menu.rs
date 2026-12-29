//! The Mac's menu bar.
use crate::{TITLE, app::Command};
use eframe::egui;
use muda::{
    AboutMetadata, MenuEvent, MenuItem, PredefinedMenuItem as Standard, Submenu,
    accelerator::{Accelerator, Code, Modifiers},
};
use objc2::{
    runtime::{AnyObject, Bool, Imp, Sel},
    sel,
};
use objc2_app_kit::NSApplication;
use objc2_foundation::MainThreadMarker;
use std::sync::Mutex;

pub struct Menu {
    _bar: muda::Menu, // the menu bar goes when this does
    panel: MenuItem,
    reopen: MenuItem,
    shown: (bool, bool, bool),
}

fn item(id: &str, label: &str, key: Option<(Modifiers, Code)>) -> MenuItem {
    MenuItem::with_id(id, label, true, key.map(|(modifiers, code)| Accelerator::new(modifiers, code)))
}

/// Ask macOS to say when the Dock icon is clicked. winit's delegate leaves that out.
fn watch_dock() {
    extern "C-unwind" fn reopen(_: &AnyObject, _: Sel, _: &AnyObject, has_windows: Bool) -> Bool {
        if !has_windows.as_bool() {
            send(Command::Reopen);
        }
        Bool::YES
    }
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    let Some(delegate) = app.delegate() else { return };
    let object: &AnyObject = delegate.as_ref();
    let types = if cfg!(target_arch = "aarch64") { c"B@:@B" } else { c"c@:@c" };
    // SAFETY: the function has the signature that AppKit documents for this method, and `types` says so.
    unsafe {
        let reopen = reopen as extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool;
        let class = std::ptr::from_ref(object.class()).cast_mut();
        let method = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
        objc2::ffi::class_addMethod(class, method, std::mem::transmute::<_, Imp>(reopen), types.as_ptr());
    }
    app.setDelegate(Some(&delegate)); // it looks at what the delegate can do only here
}

/// Commands on their way to `Windows`, with what to wake when one comes.
static QUEUE: Mutex<(Vec<Command>, Option<egui::Context>)> = Mutex::new((Vec::new(), None));

fn send(command: Command) {
    let mut queue = QUEUE.lock().unwrap();
    queue.0.push(command);
    if let Some(ctx) = &queue.1 {
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
}

impl Menu {
    /// Call on the main thread, once the app has started.
    pub fn new(ctx: &egui::Context) -> muda::Result<Self> {
        let about = AboutMetadata {
            name: Some(TITLE.into()),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            ..Default::default()
        };
        let line = Standard::separator;
        let app = Submenu::with_items(TITLE, true, &[
            &Standard::about(None, Some(about)),
            &line(),
            &item("settings", "Settings…", Some((Modifiers::META, Code::Comma))),
            &line(),
            &Standard::services(None),
            &line(),
            &Standard::hide(None),
            &Standard::hide_others(None),
            &Standard::show_all(None),
            &line(),
            &Standard::quit(None),
        ])?;
        let reopen = item("reopen", "Reopen Closed Tab", Some((Modifiers::META | Modifiers::SHIFT, Code::KeyT)));
        let file = Submenu::with_items("File", true, &[
            &item("new", "New Window", Some((Modifiers::META, Code::KeyN))),
            &item("tab", "New Tab", Some((Modifiers::META, Code::KeyT))),
            &reopen,
            &line(),
            &Standard::close_window(Some("Close Window")),
            &line(),
            &item("import", "Import Translations or Reading Plans…", Some((Modifiers::META, Code::KeyO))),
            &line(),
            &item("export", "Export Notes…", Some((Modifiers::META | Modifiers::SHIFT, Code::KeyE))),
            &item("restore", "Restore Notes…", None),
        ])?;
        let panel = item("panel", "Hide Study Panel", Some((Modifiers::META, Code::Backslash)));
        // macOS adds full screen itself.
        let view = Submenu::with_items("View", true, &[&panel])?;
        let window = Submenu::with_items("Window", true, &[&Standard::minimize(Some("Minimise")), &Standard::maximize(None)])?;
        let bar = muda::Menu::with_items(&[&app, &file, &view, &window])?;
        bar.init_for_nsapp();
        window.set_as_windows_menu_for_nsapp();

        QUEUE.lock().unwrap().1 = Some(ctx.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(|event: MenuEvent| {
            let command = match event.id().as_ref() {
                "new" => Command::NewWindow,
                "tab" => Command::NewTab,
                "reopen" => Command::ReopenTab,
                "settings" => Command::Settings,
                "import" => Command::Import,
                "export" => Command::Export,
                "restore" => Command::Restore,
                "panel" => Command::Panel,
                _ => return,
            };
            send(command);
        })));
        watch_dock();
        Ok(Self { _bar: bar, panel, reopen, shown: (true, true, true) })
    }

    /// What has been chosen since the last call. `front` says of the front window whether its study panel
    /// is hidden, and whether there is room for it; `closed`, whether there is a tab to reopen.
    pub fn update(&mut self, front: Option<(bool, bool)>, closed: bool) -> Vec<Command> {
        let (hidden, usable) = front.unwrap_or((false, false));
        if self.shown != (!hidden, usable, closed) {
            self.shown = (!hidden, usable, closed);
            self.reopen.set_enabled(closed);
            self.panel.set_text(if hidden { "Show Study Panel" } else { "Hide Study Panel" });
            self.panel.set_enabled(usable);
        }
        std::mem::take(&mut QUEUE.lock().unwrap().0)
    }
}
