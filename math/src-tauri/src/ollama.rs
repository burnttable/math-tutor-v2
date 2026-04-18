use futures_util::StreamExt;
use reqwest::Client;
use serde_json::{json, Value};

pub async fn stream_chat(
    client: &Client,
    base_url: &str,
    model: &str,
    messages: Vec<Value>,
    mut on_chunk: impl FnMut(&str),
) -> Result<String, String> {
    let base = base_url.trim_end_matches('/');
    let url = format!("{base}/api/chat");
    let body = json!({
        "model": model,
        "messages": messages,
        "stream": true,
    });
    let res = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Could not reach Ollama ({url}): {e}"))?;
    if !res.status().is_success() {
        let txt = res.text().await.unwrap_or_default();
        return Err(format!("Ollama returned HTTP error: {txt}"));
    }
    let mut stream = res.bytes_stream();
    let mut accumulated = String::new();
    let mut buf = String::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Stream error: {e}"))?;
        buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = buf.find('\n') {
            let line = buf[..pos].trim().to_string();
            let rest = pos + 1;
            buf.drain(..rest);
            if line.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(&line)
                .map_err(|e| format!("Invalid Ollama stream line: {e} — {line}"))?;
            let done = v.get("done").and_then(|d| d.as_bool()).unwrap_or(false);
            if let Some(c) = v.pointer("/message/content").and_then(|x| x.as_str()) {
                if !c.is_empty() {
                    accumulated.push_str(c);
                    on_chunk(c);
                }
            }
            if done {
                return Ok(accumulated);
            }
        }
    }
    Ok(accumulated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::StatusCode, response::Response, routing::post, Router};
    use std::net::SocketAddr;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn parses_streaming_deltas() {
        let app = Router::new().route(
            "/api/chat",
            post(|| async {
                let body = concat!(
                    r#"{"message":{"role":"assistant","content":"He"},"done":false}"#,
                    "\n",
                    r#"{"message":{"role":"assistant","content":"llo"},"done":true}"#,
                    "\n"
                );
                Response::builder()
                    .status(StatusCode::OK)
                    .body(Body::from(body))
                    .unwrap()
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let _jh = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let client = Client::new();
        let mut chunks = Vec::new();
        let out = stream_chat(
            &client,
            &format!("http://{addr}"),
            "test",
            vec![json!({"role":"user","content":"hi"})],
            |c| chunks.push(c.to_string()),
        )
        .await
        .unwrap();
        assert_eq!(out, "Hello");
        assert_eq!(chunks.join(""), "Hello");
    }
}
