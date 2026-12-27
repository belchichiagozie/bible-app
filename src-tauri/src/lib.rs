use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

/// The folder holding the user's own XML translations.
fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("translations");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// A plain XML file name inside that folder; anything that could leave it is refused.
fn file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    if name.starts_with('.') || name.contains(['/', '\\']) || !name.to_lowercase().ends_with(".xml") {
        return Err(format!("not a translation file name: {name}"));
    }
    Ok(folder(app)?.join(name))
}

#[tauri::command]
fn translations_folder(app: AppHandle) -> Result<String, String> {
    Ok(folder(&app)?.display().to_string())
}

#[tauri::command]
fn list_translations(app: AppHandle) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(folder(&app)?).map_err(|e| e.to_string())?;
    Ok(entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| file(&app, name).is_ok())
        .collect())
}

#[tauri::command]
fn read_translation(app: AppHandle, name: String) -> Result<String, String> {
    fs::read_to_string(file(&app, &name)?).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_translation(app: AppHandle, name: String, text: String) -> Result<(), String> {
    fs::write(file(&app, &name)?, text).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_translation(app: AppHandle, name: String) -> Result<(), String> {
    fs::remove_file(file(&app, &name)?).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            translations_folder,
            list_translations,
            read_translation,
            save_translation,
            remove_translation
        ])
        .run(tauri::generate_context!())
        .expect("error while running Study Bible");
}
