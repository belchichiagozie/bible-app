//! What differs between computers and Android: file dialogs, the clipboard and arriving files.
#[cfg(not(target_os = "android"))]
pub use desktop::*;

#[cfg(target_os = "android")]
pub use crate::android::*;

#[cfg(not(target_os = "android"))]
mod desktop {
    use eframe::egui;
    use std::path::PathBuf;

    pub const HAS_FILE_DIALOGS: bool = true;
    pub const HOW_TO_ADD: &str = "";
    pub const HOW_TO_RESTORE: &str = "";

    pub fn pick_translations() -> Vec<PathBuf> {
        rfd::FileDialog::new().add_filter("XML Bibles and reading plans", &["xml", "txt"]).pick_files().unwrap_or_default()
    }

    pub fn pick_backup() -> Option<PathBuf> {
        rfd::FileDialog::new().add_filter("Notes backup", &["json"]).pick_file()
    }

    /// Save a backup where the user chooses. `None` if they change their mind.
    pub fn export(json: &str) -> std::io::Result<Option<String>> {
        let Some(path) = rfd::FileDialog::new().set_file_name("study-bible-notes.json").save_file() else {
            return Ok(None);
        };
        std::fs::write(path, json)?;
        Ok(Some("Notes exported.".into()))
    }

    pub fn copy(ctx: &egui::Context, text: String) {
        ctx.copy_text(text);
    }

    pub fn describe_screen(_ctx: &egui::Context, _input: &mut egui::RawInput) {}

    /// Whether files have come from another app.
    pub fn take_arrivals() -> bool {
        false
    }

    pub fn take_message() -> String {
        String::new()
    }

    pub fn take_backup() -> Option<String> {
        None
    }
}
