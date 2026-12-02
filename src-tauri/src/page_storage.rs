use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(crate) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

// Keep page identity and hierarchy in the manifest; share identical canvas bodies across revisions.
fn visit(
    doc: &mut Value,
    mut f: impl FnMut(&mut Value) -> Result<(), String>,
) -> Result<(), String> {
    for field in ["pages", "trash", "pageHistory"] {
        if let Some(rows) = doc.get_mut(field).and_then(Value::as_array_mut) {
            for row in rows {
                f(if field == "pageHistory" {
                    &mut row["page"]
                } else {
                    row
                })?;
            }
        }
    }
    Ok(())
}

pub(crate) fn split(doc: &mut Value) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut bodies = BTreeMap::new();
    visit(doc, |page| {
        let map = page.as_object_mut().ok_or("Invalid page")?;
        let items = map.remove("items").ok_or("Missing page objects")?;
        let bytes = serde_json::to_vec_pretty(&items).map_err(|e| e.to_string())?;
        let key = hash(&bytes);
        map.insert("canvasFile".into(), json!(key));
        bodies.entry(key).or_insert(bytes);
        Ok(())
    })?;
    doc["version"] = json!(2);
    Ok(bodies)
}

pub(crate) fn expand(
    doc: &mut Value,
    mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    if doc["version"] != 2 {
        return Ok(());
    }
    visit(doc, |page| {
        let key = page["canvasFile"]
            .as_str()
            .ok_or("Missing canvas reference")?;
        if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid canvas reference".into());
        }
        let bytes = read(key)?;
        if hash(&bytes) != key {
            return Err("Canvas file does not match the project revision".into());
        }
        page["items"] = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        page.as_object_mut().unwrap().remove("canvasFile");
        Ok(())
    })?;
    doc.as_object_mut().unwrap().remove("canvasBlobs");
    doc["version"] = json!(1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revisions_share_a_body_and_round_trip() {
        let page = json!({"id":"p","items":[{"kind":"Note","body":"hello"}]});
        let original = json!({"version":1,"pages":[page],"trash":[],"pageHistory":[{"page":page}]});
        let mut manifest = original.clone();
        let bodies = split(&mut manifest).unwrap();
        assert_eq!(bodies.len(), 1);
        assert!(expand(&mut manifest.clone(), |_| Ok(b"[]".to_vec())).is_err());
        expand(&mut manifest, |key| Ok(bodies[key].clone())).unwrap();
        assert_eq!(manifest, original);
    }
}

pub(crate) fn local_images(
    doc: &mut Value,
    folder: &std::path::Path,
    saving: bool,
) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::{fs, io::Write};
    visit(doc, |page| {
        for item in page["items"].as_array_mut().into_iter().flatten() {
            if item["kind"] != "Image" {
                continue;
            }
            if saving {
                let Some(src) = item["source"].as_str() else {
                    continue;
                };
                let Some((header, data)) = src.split_once(',') else {
                    continue;
                };
                if !header.starts_with("data:image/") || !header.ends_with(";base64") {
                    continue;
                }
                let bytes = STANDARD
                    .decode(data)
                    .map_err(|_| "Invalid embedded image")?;
                let key = hash(&bytes);
                let path = folder.join(format!("{key}.image"));
                if !fs::read(&path).is_ok_and(|stored| stored == bytes) {
                    let mut tmp =
                        tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
                    tmp.write_all(&bytes)
                        .and_then(|_| tmp.as_file().sync_all())
                        .map_err(|e| e.to_string())?;
                    tmp.persist(path).map_err(|e| e.to_string())?;
                }
                item["storedImage"] = json!({"key":key,"header":header});
                item.as_object_mut().unwrap().remove("source");
            } else if let Some(reference) = item.get("storedImage") {
                let key = reference["key"]
                    .as_str()
                    .filter(|k| k.len() == 64 && k.bytes().all(|c| c.is_ascii_hexdigit()))
                    .ok_or("Invalid image reference")?;
                let header = reference["header"]
                    .as_str()
                    .filter(|v| v.starts_with("data:image/") && v.ends_with(";base64"))
                    .ok_or("Invalid image type")?;
                let bytes =
                    fs::read(folder.join(format!("{key}.image"))).map_err(|e| e.to_string())?;
                if hash(&bytes) != key {
                    return Err("Invalid stored image".into());
                }
                item["source"] = json!(format!("{header},{}", STANDARD.encode(bytes)));
                item.as_object_mut().unwrap().remove("storedImage");
            }
        }
        Ok(())
    })
}
