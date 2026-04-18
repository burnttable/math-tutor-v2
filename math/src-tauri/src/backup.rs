use chrono::Utc;
use rusqlite::{backup::Backup, Connection};
use serde_json::json;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::settings::SettingsDto;

const MANIFEST: &str = "manifest.json";
const DB_FILE: &str = "database.sqlite";
pub const APP_MANIFEST_NAME: &str = "math-tutor";

pub fn export_db_file(
    src_conn: &Connection,
    zip_path: &Path,
    settings: &SettingsDto,
) -> Result<(), String> {
    let tmp_dir = std::env::temp_dir().join(format!("math-tutor-export-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let tmp_db = tmp_dir.join("snap.sqlite");
    {
        let mut dst = Connection::open(&tmp_db).map_err(|e| e.to_string())?;
        let bk = Backup::new(src_conn, &mut dst).map_err(|e: rusqlite::Error| e.to_string())?;
        bk.run_to_completion(100, Duration::from_millis(0), None)
            .map_err(|e: rusqlite::Error| e.to_string())?;
    }
    let file = File::create(zip_path).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let manifest = json!({
        "app": APP_MANIFEST_NAME,
        "app_version": env!("CARGO_PKG_VERSION"),
        "schema_version": 1,
        "curriculum_version": settings.curriculum_version.parse::<i64>().unwrap_or(1),
        "exported_at": Utc::now().to_rfc3339(),
    });
    zip.start_file(MANIFEST, opts)
        .map_err(|e| e.to_string())?;
    zip.write_all(
        serde_json::to_string_pretty(&manifest)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    zip.start_file(DB_FILE, opts).map_err(|e| e.to_string())?;
    let mut dbf = File::open(&tmp_db).map_err(|e| e.to_string())?;
    std::io::copy(&mut dbf, &mut zip).map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(())
}

/// Replace `dest_db_path` with DB from zip. Caller must close all `Connection`s to that path first.
pub fn import_to_path(dest_db_path: &Path, zip_path: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut manifest_json: Option<Vec<u8>> = None;
    let mut db_sqlite: Option<Vec<u8>> = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name();
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            return Err("Invalid backup archive (path traversal)".into());
        }
        match name {
            MANIFEST => {
                let mut v = Vec::new();
                std::io::copy(&mut entry, &mut v).map_err(|e| e.to_string())?;
                manifest_json = Some(v);
            }
            DB_FILE => {
                let mut v = Vec::new();
                std::io::copy(&mut entry, &mut v).map_err(|e| e.to_string())?;
                db_sqlite = Some(v);
            }
            _ => {
                return Err(format!("Unexpected entry in backup: {name}"));
            }
        }
    }
    let manifest_raw = manifest_json.ok_or_else(|| "Missing manifest.json".to_string())?;
    let db_raw = db_sqlite.ok_or_else(|| "Missing database.sqlite".to_string())?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&manifest_raw).map_err(|e| e.to_string())?;
    let schema_ok = manifest["schema_version"].as_i64() == Some(1)
        || manifest["schema_version"].as_u64() == Some(1);
    if !schema_ok {
        return Err("Unsupported backup schema_version (expected 1)".into());
    }
    if dest_db_path.exists() {
        let bak = dest_db_path.with_extension(format!(
            "sqlite.bak.{}",
            Utc::now().format("%Y%m%d%H%M%S")
        ));
        std::fs::rename(dest_db_path, &bak).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = dest_db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(dest_db_path, &db_raw).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    #[test]
    fn export_import_roundtrip() {
        let dir = tempdir().unwrap();
        let dbp = dir.path().join("live.sqlite");
        let zip_path = dir.path().join("out.zip");
        {
            let conn = db::init_db(&dbp).unwrap();
            let settings = crate::settings::get_settings(&conn).unwrap();
            export_db_file(&conn, &zip_path, &settings).unwrap();
        }
        import_to_path(&dbp, &zip_path).unwrap();
        let conn3 = db::init_db(&dbp).unwrap();
        let n: i64 = conn3
            .query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert!(n > 0);
    }

    #[test]
    fn rejects_slip() {
        use std::io::Write;
        let dir = tempdir().unwrap();
        let zpath = dir.path().join("bad.zip");
        let f = File::create(&zpath).unwrap();
        let mut zw = ZipWriter::new(f);
        let opts = SimpleFileOptions::default();
        zw.start_file("../evil.sqlite", opts).unwrap();
        zw.write_all(b"x").unwrap();
        zw.finish().unwrap();
        let dbp = dir.path().join("d.sqlite");
        let _c = db::init_db(&dbp).unwrap();
        assert!(import_to_path(&dbp, &zpath).is_err());
    }
}
