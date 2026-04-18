use serde_json::{json, Value};
use tauri::Emitter;

use crate::ollama;
use crate::prompt;
use crate::settings;
use crate::threads::{self, MessageDto};

pub fn build_ollama_messages(
    topic_context: Option<&str>,
    history: &[MessageDto],
) -> Vec<Value> {
    let mut system = prompt::SYSTEM_PROMPT.to_string();
    if let Some(ctx) = topic_context {
        system.push_str("\n\n");
        system.push_str(ctx);
    }
    let mut out = vec![json!({"role": "system", "content": system})];
    for m in history {
        if m.role == "system" {
            continue;
        }
        if m.role != "user" && m.role != "assistant" {
            continue;
        }
        out.push(json!({"role": m.role, "content": m.content}));
    }
    out
}

pub async fn run_assistant_turn(
    app: tauri::AppHandle,
    conn_slot: std::sync::Arc<std::sync::Mutex<Option<rusqlite::Connection>>>,
    thread_id: String,
    topic_context: Option<String>,
) {
    let client = reqwest::Client::new();
    let (base, model, msgs) = {
        let mut g = match conn_slot.lock() {
            Ok(x) => x,
            Err(_) => return,
        };
        let conn = match g.as_mut() {
            Some(c) => c,
            None => return,
        };
        let s = match settings::get_settings(conn) {
            Ok(x) => x,
            Err(_) => return,
        };
        let history = match threads::get_messages(conn, &thread_id) {
            Ok(x) => x,
            Err(_) => return,
        };
        let msgs = build_ollama_messages(topic_context.as_deref(), &history);
        (s.ollama_base_url, s.ollama_model, msgs)
    };
    let tid = thread_id.clone();
    let app2 = app.clone();
    let res = ollama::stream_chat(
        &client,
        &base,
        &model,
        msgs,
        |ch| {
            let _ = app2.emit(
                "ollama-chunk",
                json!({ "thread_id": tid, "chunk": ch }),
            );
        },
    )
    .await;
    let mut g = match conn_slot.lock() {
        Ok(x) => x,
        Err(_) => return,
    };
    let conn = match g.as_mut() {
        Some(c) => c,
        None => return,
    };
    match res {
        Ok(full) => {
            if let Err(e) = threads::insert_message(conn, &thread_id, "assistant", &full) {
                let _ = app.emit(
                    "ollama-error",
                    json!({ "thread_id": thread_id, "message": e.to_string() }),
                );
                return;
            }
            let _ = app.emit("ollama-done", json!({ "thread_id": thread_id }));
        }
        Err(e) => {
            let _ = app.emit(
                "ollama-error",
                json!({ "thread_id": thread_id, "message": e }),
            );
        }
    }
}
