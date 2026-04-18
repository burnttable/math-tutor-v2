use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;
use url::Url;

#[derive(Debug, Serialize)]
pub struct SettingsDto {
    pub ollama_base_url: String,
    pub ollama_model: String,
    pub curriculum_version: String,
    pub theme: String,
    pub schema_version: String,
}

pub fn validate_ollama_url(raw: &str) -> Result<(), String> {
    let u = Url::parse(raw).map_err(|e| format!("Invalid URL: {e}"))?;
    let scheme = u.scheme();
    if scheme != "http" && scheme != "https" {
        return Err("URL must use http or https".into());
    }
    let host = u
        .host_str()
        .ok_or_else(|| "URL must include a host".to_string())?
        .to_ascii_lowercase();
    if host != "127.0.0.1" && host != "localhost" {
        return Err("Only localhost / 127.0.0.1 is allowed for Ollama in v1".into());
    }
    Ok(())
}

pub fn get_settings(conn: &Connection) -> rusqlite::Result<SettingsDto> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut map = HashMap::new();
    for row in rows {
        let (k, v) = row?;
        map.insert(k, v);
    }
    Ok(SettingsDto {
        ollama_base_url: map
            .get("ollama_base_url")
            .cloned()
            .unwrap_or_else(|| "http://127.0.0.1:11434".into()),
        ollama_model: map
            .get("ollama_model")
            .cloned()
            .unwrap_or_else(|| "llama3.2".into()),
        curriculum_version: map
            .get("curriculum_version")
            .cloned()
            .unwrap_or_else(|| "1".into()),
        theme: map
            .get("theme")
            .cloned()
            .unwrap_or_else(|| "system".into()),
        schema_version: map
            .get("schema_version")
            .cloned()
            .unwrap_or_else(|| "1".into()),
    })
}

pub fn set_settings(
    conn: &Connection,
    ollama_base_url: Option<String>,
    ollama_model: Option<String>,
    theme: Option<String>,
) -> Result<(), String> {
    if let Some(ref u) = ollama_base_url {
        validate_ollama_url(u)?;
    }
    if let Some(u) = ollama_base_url {
        let u = u.trim().to_string();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('ollama_base_url', ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![u],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(m) = ollama_model {
        let m = m.trim().to_string();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('ollama_model', ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![m],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(t) = theme {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('theme', ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![t],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    #[test]
    fn accepts_loopback() {
        assert!(validate_ollama_url("http://127.0.0.1:11434").is_ok());
        assert!(validate_ollama_url("http://LOCALHOST:11434").is_ok());
    }

    #[test]
    fn rejects_lan() {
        assert!(validate_ollama_url("http://192.168.1.1:11434").is_err());
    }

    #[test]
    fn set_and_get_roundtrip() {
        let dir = tempdir().unwrap();
        let dbp = dir.path().join("db.sqlite");
        let conn = db::init_db(&dbp).unwrap();
        set_settings(
            &conn,
            Some("http://127.0.0.1:11434".into()),
            Some("mistral".into()),
            None,
        )
        .unwrap();
        let s = get_settings(&conn).unwrap();
        assert_eq!(s.ollama_model, "mistral");
    }
}
