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
    let has_any_images = history.iter().any(|m| {
        m.role == "user"
            && m
                .images
                .as_ref()
                .is_some_and(|imgs| !imgs.is_empty())
    });
    let mut system = prompt::SYSTEM_PROMPT.to_string();
    if has_any_images {
        system.push_str(
            "\n\n[Multimodal — required]\n\
Some user turns include image(s) in the API `images` field (base64). If your model supports vision, you MUST read those images and work from what is visible.\n\
Smaller vision models often misread dense or handwritten calculus: always start your answer with a short section titled \"Problem read from the image\" where you copy the visible text and equations into LaTeX line by line, then solve from that transcription.\n\
Do not say no image was attached, and do not ask the user to paste or describe the image, unless the images are clearly missing or unreadable.\n\
If you truly cannot access images (text-only model), say briefly that the user should switch to a vision-capable model in Settings (e.g. llava, llama3.2-vision) and pull it with ollama.",
        );
    }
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
        let imgs: Vec<&str> = m
            .images
            .as_ref()
            .map(|vec| vec.iter().map(|a| a.data.as_str()).collect::<Vec<_>>())
            .unwrap_or_default();
        let content_for_api = if imgs.is_empty() {
            m.content.clone()
        } else {
            let n = imgs.len();
            let hint = format!(
                "\n\n[The app attached {n} image(s) via the chat API. Start with a \"Problem read from the image\" section (LaTeX), then solve with full steps.]"
            );
            let base = m.content.trim();
            if base.is_empty() {
                format!(
                    "Use the image(s). First transcribe every visible problem and equation into LaTeX under the heading \"Problem read from the image\". Then solve completely with LaTeX ($inline$ and $$display$$).{hint}"
                )
            } else {
                format!("{base}{hint}")
            }
        };
        if !imgs.is_empty() {
            out.push(json!({
                "role": m.role,
                "content": content_for_api,
                "images": imgs,
            }));
        } else {
            out.push(json!({"role": m.role, "content": content_for_api}));
        }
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
            if let Err(e) = threads::insert_message(conn, &thread_id, "assistant", &full, None) {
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
