use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ProgressDto {
    pub topic_id: String,
    pub lesson_id: String,
    pub status: String,
    pub updated_at: String,
}

pub fn get_progress(conn: &Connection) -> rusqlite::Result<Vec<ProgressDto>> {
    let mut stmt = conn.prepare(
        "SELECT topic_id, lesson_id, status, updated_at FROM lesson_progress ORDER BY topic_id, lesson_id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ProgressDto {
            topic_id: r.get(0)?,
            lesson_id: r.get(1)?,
            status: r.get(2)?,
            updated_at: r.get(3)?,
        })
    })?;
    rows.collect()
}

pub fn set_lesson_status(
    conn: &Connection,
    topic_id: &str,
    lesson_id: &str,
    status: &str,
) -> rusqlite::Result<()> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO lesson_progress (topic_id, lesson_id, status, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(topic_id, lesson_id) DO UPDATE SET status = excluded.status, updated_at = excluded.updated_at",
        params![topic_id, lesson_id, status, now],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    #[test]
    fn upsert_progress() {
        let dir = tempdir().unwrap();
        let conn = db::init_db(&dir.path().join("d.db")).unwrap();
        set_lesson_status(&conn, "t1", "l1", "done").unwrap();
        set_lesson_status(&conn, "t1", "l1", "review").unwrap();
        let p = get_progress(&conn).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].status, "review");
    }
}
