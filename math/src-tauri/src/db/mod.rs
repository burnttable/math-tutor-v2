use rusqlite::Connection;
use std::path::Path;

const MIGRATION_001: &str = include_str!("migrations/001_initial.sql");

pub fn init_db(db_path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(db_path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v < 1 {
        conn.execute_batch(MIGRATION_001)?;
        conn.execute_batch("PRAGMA user_version = 1;")?;
    }
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn init_sets_user_version() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("t.db");
        let conn = init_db(&db).unwrap();
        let v: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 1);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(n >= 4);
    }

    #[test]
    fn settings_seeded() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("t.db");
        let conn = init_db(&db).unwrap();
        let url: String = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'ollama_base_url'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(url.contains("127.0.0.1"));
    }
}
