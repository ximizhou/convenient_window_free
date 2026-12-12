//! Desktop-owned compare-and-save path; the sync helper never writes this file.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
fn revision(v: &Value) -> Result<String, String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).map_err(|_| "storageFailed")?)
    ))
}
pub fn read(path: &Path) -> Result<Value, String> {
    let settings = crate::storage::read_json_with_backup(path).map_err(|_| "storageFailed")?;
    let settings = settings.unwrap_or(Value::Null);
    Ok(json!({"revision":revision(&settings)?,"settings":settings}))
}
pub fn commit(
    path: &Path,
    backup: &Path,
    settings: Value,
    expected: &str,
    preferences: Value,
    fallback: Value,
) -> Result<Value, String> {
    let before = read(path)?;
    if before["revision"] != expected {
        return Err("localChanged".into());
    }
    if settings["schemaVersion"] != 9 || !settings["enabled"].is_boolean() {
        return Err("invalidSnapshot".into());
    }
    let previous = if before["settings"].is_null() {
        fallback
    } else {
        before["settings"].clone()
    };
    crate::storage::write_json_with_backup(
        backup,
        &json!({"settings":previous,"preferences":preferences}),
    )
    .map_err(|_| "storageFailed")?;
    // Serialize ordinary saves and downloads with the same host write lock.
    crate::storage::write_json_with_backup(path, &settings).map_err(|_| "storageFailed")?;
    read(path)
}
pub fn restore(path: &Path, backup: &Path, expected: &str) -> Result<Value, String> {
    let before = read(path)?;
    if before["revision"] != expected {
        return Err("localChanged".into());
    }
    let old = crate::storage::read_json_with_backup(backup)?.ok_or("noBackup")?;
    let mut settings = old["settings"].clone();
    if !settings.is_object() {
        return Err("noBackup".into());
    }
    for key in ["enabled", "monitorProfiles"] {
        settings[key] = before["settings"][key].clone();
    }
    settings["edgeHide"]["monitorProfiles"] =
        before["settings"]["edgeHide"]["monitorProfiles"].clone();
    crate::storage::write_json_with_backup(path, &settings)?;
    let mut r = read(path)?;
    r["preferences"] = old["preferences"].clone();
    Ok(r)
}
