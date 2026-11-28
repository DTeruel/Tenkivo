use std::io::Write;
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

fn uri(path: &str) -> Result<FilePath, String> {
    let url = reqwest::Url::parse(path).map_err(|e| e.to_string())?;
    Ok(FilePath::Url(url))
}

#[tauri::command]
pub(super) async fn open_project(app: tauri::AppHandle, path: String) -> Result<String, String> {
    if !path.starts_with("content://") { return super::open_project(path); }
    app.fs().read_to_string(uri(&path)?).map_err(|e| e.to_string())
}
#[tauri::command]
pub(super) async fn save_project(app: tauri::AppHandle, path: String, document: String) -> Result<(), String> {
    if !path.starts_with("content://") { return super::save_project(path, document); }
    let mut options = OpenOptions::new();
    options.write(true).truncate(true);
    let mut file = app.fs().open(uri(&path)?, options).map_err(|e| e.to_string())?;
    file.write_all(document.as_bytes()).and_then(|_| file.flush()).map_err(|e| e.to_string())
}
#[tauri::command]
pub(super) async fn project_availability(app: tauri::AppHandle, path: String) -> Result<&'static str, String> {
    if !path.starts_with("content://") { return super::project_availability(path); }
    let mut options = OpenOptions::new();
    options.read(true);
    Ok(if app.fs().open(uri(&path)?, options).is_ok() { "Available" } else { "Unavailable" })
}
