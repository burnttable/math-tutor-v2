use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Incoming image from the UI (before validation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageUpload {
    pub data: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
}

/// Stored on a message and returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageAttachment {
    pub data: String,
    pub mime: String,
}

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<ImageAttachment>>,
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

fn parse_message_images(metadata: Option<String>) -> Option<Vec<ImageAttachment>> {
    let raw = metadata?.trim().to_string();
    if raw.is_empty() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let arr = v.get("images")?.as_array()?;
    let mut out = Vec::new();
    for item in arr {
        let data = item.get("data")?.as_str()?.to_string();
        let mime = item
            .get("mime")
            .and_then(|x| x.as_str())
            .unwrap_or("image/png")
            .to_string();
        out.push(ImageAttachment { data, mime });
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

pub fn get_messages(conn: &Connection, thread_id: &str) -> rusqlite::Result<Vec<MessageDto>> {
    let mut stmt = conn.prepare(
        "SELECT id, thread_id, role, content, created_at, metadata FROM messages WHERE thread_id = ?1 ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map(params![thread_id], |r| {
        let metadata: Option<String> = r.get(5)?;
        Ok(MessageDto {
            id: r.get(0)?,
            thread_id: r.get(1)?,
            role: r.get(2)?,
            content: r.get(3)?,
            created_at: r.get(4)?,
            images: parse_message_images(metadata),
        })
    })?;
    rows.collect()
}

pub fn insert_message(
    conn: &Connection,
    thread_id: &str,
    role: &str,
    content: &str,
    images: Option<Vec<ImageAttachment>>,
) -> rusqlite::Result<MessageDto> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let metadata: Option<String> = match &images {
        Some(imgs) if !imgs.is_empty() => Some(serde_json::json!({ "images": imgs }).to_string()),
        _ => None,
    };
    conn.execute(
        "INSERT INTO messages (id, thread_id, role, content, created_at, metadata) VALUES (?, ?, ?, ?, ?, ?)",
        params![&id, thread_id, role, content, &now, metadata],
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
        images: images.filter(|v| !v.is_empty()),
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

/// Deletes all messages in a thread; keeps the thread and resets its title.
pub fn clear_thread_messages(conn: &Connection, thread_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM messages WHERE thread_id = ?1",
        params![thread_id],
    )?;
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE threads SET title = 'New chat', updated_at = ?1 WHERE id = ?2",
        params![&now, thread_id],
    )?;
    Ok(())
}

/// Deletes every thread (messages cascade), then creates one empty thread.
pub fn clear_all_chat_history(conn: &Connection) -> rusqlite::Result<ThreadDto> {
    conn.execute("DELETE FROM threads", [])?;
    create_thread(conn, None)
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
        insert_message(&conn, &t.id, "user", "hello", None).unwrap();
        let msgs = get_messages(&conn, &t.id).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].content, "hello");
    }

    #[test]
    fn clear_thread_messages_empties_chat() {
        let dir = tempdir().unwrap();
        let conn = db::init_db(&dir.path().join("d2.db")).unwrap();
        let t = create_thread(&conn, Some("Old title".into())).unwrap();
        insert_message(&conn, &t.id, "user", "hello", None).unwrap();
        clear_thread_messages(&conn, &t.id).unwrap();
        assert!(get_messages(&conn, &t.id).unwrap().is_empty());
        let list = list_threads(&conn).unwrap();
        let row = list.iter().find(|x| x.id == t.id).unwrap();
        assert_eq!(row.title, "New chat");
    }

    #[test]
    fn clear_all_chat_history_leaves_one_thread() {
        let dir = tempdir().unwrap();
        let conn = db::init_db(&dir.path().join("d3.db")).unwrap();
        let _ = create_thread(&conn, Some("a".into())).unwrap();
        let _ = create_thread(&conn, Some("b".into())).unwrap();
        assert!(list_threads(&conn).unwrap().len() >= 2);
        let fresh = clear_all_chat_history(&conn).unwrap();
        let list = list_threads(&conn).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, fresh.id);
        assert!(get_messages(&conn, &fresh.id).unwrap().is_empty());
    }
}
