use std::io::Write;
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

// Ignore editor-only history before allocating its image and attachment payloads.
pub(crate) fn reader_document(reader: impl std::io::Read) -> Result<serde_json::Value, String> {
    #[derive(serde::Deserialize)]
    struct ReaderDocument {
        #[serde(rename = "pageHistory", default)]
        _history: Option<serde::de::IgnoredAny>,
        #[serde(rename = "trash", default)]
        _trash: Option<serde::de::IgnoredAny>,
        #[serde(flatten)]
        live: serde_json::Map<String, serde_json::Value>,
    }
    let project: ReaderDocument = serde_json::from_reader(reader).map_err(|e| e.to_string())?;
    Ok(serde_json::Value::Object(project.live))
}

fn uri(path: &str) -> Result<FilePath, String> {
    let url = reqwest::Url::parse(path).map_err(|e| e.to_string())?;
    Ok(FilePath::Url(url))
}

#[tauri::command]
pub(super) async fn open_project(app: tauri::AppHandle, path: String) -> Result<String, String> {
    let file = if path.starts_with("content://") {
        let mut options = OpenOptions::new();
        options.read(true);
        app.fs().open(uri(&path)?, options).map_err(|e| e.to_string())?
    } else {
        std::fs::File::open(super::project_file(&path)?).map_err(|e| e.to_string())?
    };
    Ok(reader_document(std::io::BufReader::new(file))?.to_string())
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
