use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct ThreadDto {
    pub id: String,
    pub title: String,
    pub topic_id: Option<String>,
    pub tags: Vec<String>,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct MessageDto {
    pub id: String,
    pub thread_id: String,
    pub role: String,
    pub content: String,
    pub created_at: String,
}

pub fn list_threads(conn: &Connection) -> rusqlite::Result<Vec<ThreadDto>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, topic_id, tags, updated_at FROM threads ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        let tags_json: String = r.get(3)?;
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
        Ok(ThreadDto {
            id: r.get(0)?,
            title: r.get(1)?,
            topic_id: r.get(2)?,
            tags,
            updated_at: r.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn create_thread(conn: &Connection, title: Option<String>) -> rusqlite::Result<ThreadDto> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let title = title.unwrap_or_else(|| "New chat".into());
    conn.execute(
        "INSERT INTO threads (id, title, topic_id, tags, created_at, updated_at) VALUES (?, ?, NULL, '[]', ?, ?)",
        params![&id, &title, &now, &now],
    )?;
    Ok(ThreadDto {
        id,
        title,
        topic_id: None,
        tags: vec![],
        updated_at: now,
    })
}

pub fn get_messages(conn: &Connection, thread_id: &str) -> rusqlite::Result<Vec<MessageDto>> {
    let mut stmt = conn.prepare(
        "SELECT id, thread_id, role, content, created_at FROM messages WHERE thread_id = ?1 ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map(params![thread_id], |r| {
        Ok(MessageDto {
            id: r.get(0)?,
            thread_id: r.get(1)?,
            role: r.get(2)?,
            content: r.get(3)?,
            created_at: r.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn insert_message(
    conn: &Connection,
    thread_id: &str,
    role: &str,
    content: &str,
) -> rusqlite::Result<MessageDto> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO messages (id, thread_id, role, content, created_at) VALUES (?, ?, ?, ?, ?)",
        params![&id, thread_id, role, content, &now],
    )?;
    let now_thread = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE threads SET updated_at = ?1 WHERE id = ?2",
        params![&now_thread, thread_id],
    )?;
    Ok(MessageDto {
        id,
        thread_id: thread_id.to_string(),
        role: role.to_string(),
        content: content.to_string(),
        created_at: now,
    })
}

pub fn update_thread_meta(
    conn: &Connection,
    thread_id: &str,
    title: Option<String>,
    topic_id: Option<Option<String>>,
    tags: Option<Vec<String>>,
) -> rusqlite::Result<()> {
    let now = Utc::now().to_rfc3339();
    if let Some(t) = title {
        conn.execute(
            "UPDATE threads SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![t, &now, thread_id],
        )?;
    }
    if let Some(opt) = topic_id {
        match opt {
            Some(v) => conn.execute(
                "UPDATE threads SET topic_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![v, &now, thread_id],
            )?,
            None => conn.execute(
                "UPDATE threads SET topic_id = NULL, updated_at = ?1 WHERE id = ?2",
                params![&now, thread_id],
            )?,
        };
    }
    if let Some(tag_list) = tags {
        let json = serde_json::to_string(&tag_list).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "UPDATE threads SET tags = ?1, updated_at = ?2 WHERE id = ?3",
            params![json, &now, thread_id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    #[test]
    fn create_and_messages() {
        let dir = tempdir().unwrap();
        let conn = db::init_db(&dir.path().join("d.db")).unwrap();
        let t = create_thread(&conn, None).unwrap();
        insert_message(&conn, &t.id, "user", "hello").unwrap();
        let msgs = get_messages(&conn, &t.id).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].content, "hello");
    }
}
