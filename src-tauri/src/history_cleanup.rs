use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize)]
pub struct FileInfo {
    name: String,
    bytes: u64,
}
#[derive(Serialize)]
pub struct Preview {
    revision: String,
    files: Vec<FileInfo>,
    warnings: Vec<String>,
}

pub(super) fn lock(target: &Path) -> Result<fs::File, String> {
    let dir = target.with_extension("pages");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".storage.lock"))
        .map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(file)
}

fn pages(doc: &Value) -> impl Iterator<Item = &Value> {
    ["pages", "trash", "pageHistory"]
        .into_iter()
        .flat_map(move |field| {
            doc[field].as_array().into_iter().flatten().map(move |row| {
                if field == "pageHistory" {
                    &row["page"]
                } else {
                    row
                }
            })
        })
}

fn references(target: &Path, doc: &Value) -> Result<BTreeMap<PathBuf, String>, String> {
    let mut paths = BTreeMap::new();
    let folder = target.with_extension("pages");
    for page in pages(doc) {
        let body;
        let items = if doc["version"] == 2 {
            let key = page["canvasFile"]
                .as_str()
                .filter(|s| valid_key(s))
                .ok_or("Invalid canvas reference")?;
            let path = folder.join(format!("{key}.json"));
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            if crate::page_storage::hash(&bytes) != key {
                return Err("Canvas changed on disk".into());
            }
            body = serde_json::from_slice::<Value>(&bytes).map_err(|e| e.to_string())?;
            paths.insert(
                path,
                format!("{} · canvas", page["name"].as_str().unwrap_or("Page")),
            );
            &body
        } else {
            &page["items"]
        };
        for item in items.as_array().ok_or("Invalid canvas objects")? {
            let name = item["name"].as_str().unwrap_or("File").to_owned();
            if let Some(key) = item["storedImage"]["key"].as_str().filter(|s| valid_key(s)) {
                paths.insert(folder.join(format!("{key}.image")), name.clone());
            }
            if let Some(raw) = item["attachment"]["path"].as_str() {
                let p = Path::new(raw);
                if item["attachment"]["local"] == true {
                    if !p
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
                    {
                        return Err("Invalid project copy".into());
                    }
                    paths.insert(target.with_extension("assets").join(p), name);
                } else if p.is_absolute() {
                    paths.insert(p.to_owned(), String::new());
                }
            }
        }
    }
    Ok(paths)
}
fn collect_files(
    path: &Path,
    name: &str,
    protected: &[PathBuf],
    out: &mut BTreeMap<PathBuf, String>,
) -> Result<(), String> {
    if protected.iter().any(|keep| path.starts_with(keep)) {
        return Ok(());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
        return Ok(());
    }
    if meta.is_file() {
        out.insert(path.to_owned(), name.to_owned());
    } else if meta.is_dir() {
        for child in fs::read_dir(path).map_err(|e| e.to_string())? {
            let child = child.map_err(|e| e.to_string())?;
            collect_files(
                &child.path(),
                &format!("{name}/{}", child.file_name().to_string_lossy()),
                protected,
                out,
            )?;
        }
    }
    Ok(())
}

fn valid_key(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[tauri::command]
pub async fn cleanup_local_history(
    path: String,
    ids: Vec<String>,
    expected: Option<String>,
) -> Result<Preview, String> {
    tauri::async_runtime::spawn_blocking(move || run(&path, &ids, expected.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}
fn run(path: &str, ids: &[String], expected: Option<&str>) -> Result<Preview, String> {
    let target = crate::project_file(path)?;
    let _guard = lock(target)?;
    let raw = fs::read(target).map_err(|e| e.to_string())?;
    let mut doc: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let previous = references(target, &doc)?;
    let ids: BTreeSet<_> = ids.iter().map(String::as_str).collect();
    let history = doc["pageHistory"]
        .as_array_mut()
        .ok_or("No saved history")?;
    let before = history.len();
    history.retain(|v| !v["id"].as_str().is_some_and(|id| ids.contains(id)));
    if before - history.len() != ids.len() {
        return Err("History changed. Reopen the project.".into());
    }
    let mut retained = references(target, &doc)?;
    let backup = target.with_extension("tkv.v1-backup");
    if backup.exists() {
        let old = serde_json::from_slice(&fs::read(backup).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        retained.extend(references(target, &old)?);
    }
    let protected: Vec<_> = retained
        .keys()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    let parent = target
        .parent()
        .ok_or("Invalid project location")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let mut candidates = BTreeMap::new();
    for (p, name) in previous {
        if name.is_empty() || retained.contains_key(&p) {
            continue;
        }
        let Ok(real) = p.canonicalize() else {
            continue;
        };
        let Some(rel) = p.strip_prefix(target.parent().unwrap()).ok() else {
            continue;
        };
        if real != parent.join(rel) || protected.iter().any(|keep| real.starts_with(keep)) {
            continue;
        }
        let owned = p.starts_with(target.with_extension("pages"))
            || p.starts_with(target.with_extension("assets"));
        if owned {
            collect_files(&real, &name, &protected, &mut candidates)?;
        }
    }
    let mut files = Vec::new();
    for (p, name) in &candidates {
        files.push(FileInfo {
            name: name.clone(),
            bytes: fs::metadata(p).map_err(|e| e.to_string())?.len(),
        });
    }
    let mut fingerprint = crate::page_storage::hash(&raw);
    for ((p, _), file) in candidates.iter().zip(&files) {
        fingerprint.push_str(&format!("{:?}:{};", p, file.bytes));
    }
    let revision = crate::page_storage::hash(fingerprint.as_bytes());
    if expected.is_some_and(|s| s != revision) {
        return Err("The cleanup preview changed. Preview the cleanup again.".into());
    }
    let mut warnings = Vec::new();
    if expected.is_some() {
        let mut tmp =
            tempfile::NamedTempFile::new_in(target.parent().unwrap()).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(&mut tmp, &doc).map_err(|e| e.to_string())?;
        tmp.flush()
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        tmp.persist(target).map_err(|e| e.to_string())?;
        for (p, name) in candidates {
            if let Err(e) = fs::remove_file(p) {
                warnings.push(format!("{name}: {e}"));
            }
        }
    }
    Ok(Preview {
        revision,
        files,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn preview_then_remove_only_unreferenced_copies() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("History.tkv");
        let assets = target.with_extension("assets");
        fs::create_dir(&assets).unwrap();
        for name in ["unused.pdf", "trash.pdf", "backup.pdf"] {
            fs::write(assets.join(name), name).unwrap();
        }
        let page = |id: &str, files: &[&str]| json!({"id":id,"items":files.iter().map(|name|json!({"name":name,"attachment":{"local":true,"path":name}})).collect::<Vec<_>>()});
        let doc = json!({"version":1,"pages":[page("p",&[])],"trash":[page("t",&["trash.pdf"])],"pageHistory":[{"id":"v","page":page("p",&["unused.pdf","trash.pdf","backup.pdf"])}]});
        fs::write(&target, doc.to_string()).unwrap();
        fs::write(
            target.with_extension("tkv.v1-backup"),
            json!({"version":1,"pages":[page("b",&["backup.pdf"])]}).to_string(),
        )
        .unwrap();
        let ids = vec!["v".to_string()];
        let path = target.to_str().unwrap();
        let plan = run(path, &ids, None).unwrap();
        assert_eq!(plan.files.len(), 1);
        assert!(assets.join("unused.pdf").exists());
        assert!(run(path, &ids, Some("stale")).is_err());
        run(path, &ids, Some(&plan.revision)).unwrap();
        assert!(!assets.join("unused.pdf").exists());
        assert!(assets.join("backup.pdf").exists() && assets.join("trash.pdf").exists());
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(target).unwrap()).unwrap()["pageHistory"],
            json!([])
        );
    }
}
