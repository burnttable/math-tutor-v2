mod backup;
mod chat;
mod curriculum;
mod db;
mod ollama;
mod progress;
mod prompt;
mod settings;
mod threads;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};

pub struct DbState(pub Arc<Mutex<Option<Connection>>>);

#[derive(Clone)]
pub struct PathsState {
    pub db_path: PathBuf,
}

fn strip_base64_data_url(s: &str) -> String {
    let s = s.trim();
    if let Some(pos) = s.find(";base64,") {
        if s.starts_with("data:") {
            return s[pos + ";base64,".len()..].to_string();
        }
    }
    s.to_string()
}

fn validate_image_uploads(
    uploads: Vec<threads::ImageUpload>,
) -> Result<Option<Vec<threads::ImageAttachment>>, String> {
    const MAX_BYTES: usize = 4 * 1024 * 1024;
    const MAX_COUNT: usize = 4;
    if uploads.is_empty() {
        return Ok(None);
    }
    if uploads.len() > MAX_COUNT {
        return Err(format!("Attach at most {MAX_COUNT} images per message."));
    }
    let mut out = Vec::new();
    for u in uploads {
        let data = strip_base64_data_url(&u.data);
        let decoded = STANDARD
            .decode(data.trim())
            .map_err(|_| "Invalid image (base64 decode failed).".to_string())?;
        if decoded.len() > MAX_BYTES {
            return Err("Each image must be at most 4 MiB.".to_string());
        }
        let mime = u.mime_type.trim();
        let mime = if mime.is_empty() {
            "image/png".to_string()
        } else {
            mime.to_string()
        };
        if !mime.starts_with("image/") {
            return Err("Only image attachments are allowed.".to_string());
        }
        out.push(threads::ImageAttachment { data, mime });
    }
    Ok(Some(out))
}

fn with_conn<T, F>(state: &DbState, f: F) -> Result<T, String>
where
    F: FnOnce(&Connection) -> Result<T, rusqlite::Error>,
{
    let mut g = state.0.lock().map_err(|e| e.to_string())?;
    let c = g
        .as_mut()
        .ok_or_else(|| "Database is not available".to_string())?;
    f(c).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_threads(state: State<DbState>) -> Result<Vec<threads::ThreadDto>, String> {
    with_conn(&state, |c| threads::list_threads(c))
}

#[tauri::command]
fn create_thread(state: State<DbState>, title: Option<String>) -> Result<threads::ThreadDto, String> {
    with_conn(&state, |c| threads::create_thread(c, title))
}

#[tauri::command]
fn get_messages(state: State<DbState>, thread_id: String) -> Result<Vec<threads::MessageDto>, String> {
    with_conn(&state, |c| threads::get_messages(c, &thread_id))
}

#[tauri::command]
fn update_thread_meta(
    state: State<DbState>,
    thread_id: String,
    title: Option<String>,
    topic_id: Option<String>,
    clear_topic_id: Option<bool>,
    tags: Option<Vec<String>>,
) -> Result<(), String> {
    let topic_change = match clear_topic_id {
        Some(true) => Some(None),
        _ => topic_id.map(Some),
    };
    with_conn(&state, |c| {
        threads::update_thread_meta(c, &thread_id, title, topic_change, tags)
    })
}

#[tauri::command]
fn clear_thread_messages(state: State<DbState>, thread_id: String) -> Result<(), String> {
    with_conn(&state, |c| threads::clear_thread_messages(c, &thread_id))
}

#[tauri::command]
fn clear_all_chat_history(state: State<DbState>) -> Result<threads::ThreadDto, String> {
    with_conn(&state, |c| threads::clear_all_chat_history(c))
}

#[tauri::command]
fn get_settings(state: State<DbState>) -> Result<settings::SettingsDto, String> {
    with_conn(&state, |c| settings::get_settings(c))
}

#[tauri::command]
fn set_settings(
    state: State<DbState>,
    ollama_base_url: Option<String>,
    ollama_model: Option<String>,
    theme: Option<String>,
) -> Result<(), String> {
    let mut g = state.0.lock().map_err(|e| e.to_string())?;
    let c = g
        .as_mut()
        .ok_or_else(|| "Database is not available".to_string())?;
    settings::set_settings(c, ollama_base_url, ollama_model, theme)
}

#[tauri::command]
fn get_curriculum() -> Result<serde_json::Value, String> {
    curriculum::get_curriculum_parsed()
}

#[tauri::command]
fn get_progress(state: State<DbState>) -> Result<Vec<progress::ProgressDto>, String> {
    with_conn(&state, |c| progress::get_progress(c))
}

#[tauri::command]
fn set_lesson_status(
    state: State<DbState>,
    topic_id: String,
    lesson_id: String,
    status: String,
) -> Result<(), String> {
    with_conn(&state, |c| progress::set_lesson_status(c, &topic_id, &lesson_id, &status))
}

#[tauri::command]
fn export_backup(state: State<DbState>, out_path: String) -> Result<(), String> {
    let mut g = state.0.lock().map_err(|e| e.to_string())?;
    let conn = g
        .as_mut()
        .ok_or_else(|| "Database is not available".to_string())?;
    let s = settings::get_settings(conn).map_err(|e| e.to_string())?;
    backup::export_db_file(conn, std::path::Path::new(&out_path), &s)
}

#[tauri::command]
fn import_backup(state: State<DbState>, paths: State<PathsState>, zip_path: String) -> Result<(), String> {
    {
        let mut g = state.0.lock().map_err(|e| e.to_string())?;
        *g = None;
    }
    backup::import_to_path(&paths.db_path, std::path::Path::new(&zip_path))?;
    let conn = db::init_db(&paths.db_path).map_err(|e| e.to_string())?;
    let mut g = state.0.lock().map_err(|e| e.to_string())?;
    *g = Some(conn);
    Ok(())
}

#[tauri::command]
async fn send_user_message(
    app: AppHandle,
    state: State<'_, DbState>,
    thread_id: String,
    content: String,
    images: Option<Vec<threads::ImageUpload>>,
    topic_context: Option<String>,
) -> Result<(), String> {
    let content_trim = content.trim().to_string();
    let attachments = match images {
        Some(uploads) if !uploads.is_empty() => validate_image_uploads(uploads)?,
        _ => None,
    };
    if content_trim.is_empty() && attachments.is_none() {
        return Err("Message is empty.".to_string());
    }
    with_conn(&state, |c| {
        threads::insert_message(
            c,
            &thread_id,
            "user",
            &content_trim,
            attachments,
        )?;
        Ok(())
    })?;
    let slot = state.0.clone();
    let tid = thread_id.clone();
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        chat::run_assistant_turn(app2, slot, tid, topic_context).await;
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let resolver = app.path();
            let dir = resolver.app_data_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let db_path = dir.join("math-tutor.db");
            let conn = db::init_db(&db_path).map_err(|e| e.to_string())?;
            app.manage(DbState(Arc::new(Mutex::new(Some(conn)))));
            app.manage(PathsState { db_path });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_threads,
            create_thread,
            get_messages,
            update_thread_meta,
            clear_thread_messages,
            clear_all_chat_history,
            get_settings,
            set_settings,
            get_curriculum,
            get_progress,
            set_lesson_status,
            export_backup,
            import_backup,
            send_user_message,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
