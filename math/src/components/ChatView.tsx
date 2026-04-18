import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ImageAttachmentDto, MessageDto, SettingsDto } from "../types";
import { looksLikeVisionOllamaModel } from "../utils/ollamaVisionModel";
import { SafeMathMessage } from "./SafeMathMessage";

const MAX_ATTACHMENTS = 4;

type PendingImage = { data: string; mimeType: string };

function fileToRawBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => {
      const s = r.result as string;
      const i = s.indexOf("base64,");
      resolve(i >= 0 ? s.slice(i + "base64,".length) : s);
    };
    r.onerror = () => reject(r.error);
    r.readAsDataURL(file);
  });
}

type AppTab = "chat" | "topics" | "settings";

type Props = {
  threadId: string;
  /** Refetch saved Ollama model when this changes (e.g. user returns from Settings). */
  appTab: AppTab;
  /** Incremented in App after Settings > Save. */
  settingsBump: number;
  topicContext: string | null;
  onConsumeTopicContext: () => void;
  onError: (msg: string) => void;
  onThreadUpdated: () => void;
};

export function ChatView({
  threadId,
  appTab,
  settingsBump,
  topicContext,
  onConsumeTopicContext,
  onError,
  onThreadUpdated,
}: Props) {
  const [messages, setMessages] = useState<MessageDto[]>([]);
  const [input, setInput] = useState("");
  const [pendingImages, setPendingImages] = useState<PendingImage[]>([]);
  const [ollamaModelName, setOllamaModelName] = useState("");
  const [streaming, setStreaming] = useState(false);
  const [partial, setPartial] = useState("");
  const partialRef = useRef("");
  const fileInputRef = useRef<HTMLInputElement>(null);

  const reload = useCallback(async () => {
    const msgs = await invoke<MessageDto[]>("get_messages", {
      threadId,
    });
    setMessages(msgs);
  }, [threadId]);

  useEffect(() => {
    void reload();
  }, [reload]);

  useEffect(() => {
    void (async () => {
      try {
        const s = await invoke<SettingsDto>("get_settings");
        setOllamaModelName(s.ollama_model ?? "");
      } catch {
        setOllamaModelName("");
      }
    })();
  }, [threadId, pendingImages.length, appTab, settingsBump]);

  useEffect(() => {
    const un: UnlistenFn[] = [];
    let cancelled = false;

    const setup = async () => {
      un.push(
        await listen<{ thread_id: string; chunk: string }>("ollama-chunk", (e) => {
          if (e.payload.thread_id !== threadId) return;
          partialRef.current += e.payload.chunk;
          setPartial(partialRef.current);
        }),
      );
      un.push(
        await listen<{ thread_id: string }>("ollama-done", (e) => {
          if (e.payload.thread_id !== threadId) return;
          partialRef.current = "";
          setPartial("");
          setStreaming(false);
          void reload();
          onThreadUpdated();
        }),
      );
      un.push(
        await listen<{ thread_id: string; message: string }>("ollama-error", (e) => {
          if (e.payload.thread_id !== threadId) return;
          partialRef.current = "";
          setPartial("");
          setStreaming(false);
          onError(e.payload.message);
        }),
      );
    };
    void setup();
    return () => {
      cancelled = true;
      void cancelled;
      un.forEach((f) => void f());
    };
  }, [threadId, reload, onError, onThreadUpdated]);

  const addImageFile = useCallback(async (file: File) => {
    if (!file.type.startsWith("image/")) return;
    try {
      const data = await fileToRawBase64(file);
      setPendingImages((prev) =>
        [...prev, { data, mimeType: file.type }].slice(0, MAX_ATTACHMENTS),
      );
    } catch (e) {
      onError(String(e));
    }
  }, [onError]);

  const send = async () => {
    const text = input.trim();
    if ((!text && pendingImages.length === 0) || streaming) return;
    setInput("");
    const imagesPayload = pendingImages.length > 0 ? pendingImages : null;
    setPendingImages([]);
    partialRef.current = "";
    setPartial("");
    setStreaming(true);
    try {
      if (messages.filter((m) => m.role === "user").length === 0) {
        let title: string;
        if (text.length > 0) {
          title = text.length > 48 ? `${text.slice(0, 45)}…` : text;
        } else {
          title = "Image / photo question";
        }
        await invoke("update_thread_meta", {
          threadId,
          title,
          clearTopicId: false,
        });
        onThreadUpdated();
      }
      const ctx = topicContext;
      await invoke("send_user_message", {
        threadId,
        content: text,
        images: imagesPayload,
        topicContext: ctx,
      });
      if (ctx) onConsumeTopicContext();
      await reload();
    } catch (e) {
      setStreaming(false);
      onError(String(e));
    }
  };

  const showAssistant = streaming && partial.length > 0;

  const renderMessageImages = (imgs: ImageAttachmentDto[] | null | undefined) => {
    if (!imgs?.length) return null;
    return (
      <div className="message-images">
        {imgs.map((im, i) => (
          <img
            key={`${i}-${im.data.slice(0, 12)}`}
            src={`data:${im.mime};base64,${im.data}`}
            alt="attachment"
          />
        ))}
      </div>
    );
  };

  return (
    <div className="main">
      <div className="chat-area">
        {messages.map((m) => (
          <div key={m.id} className={`message ${m.role}`}>
            <div className="message-role">{m.role}</div>
            <div className="message-body">
              {renderMessageImages(m.images)}
              {m.content.trim().length > 0 && <SafeMathMessage content={m.content} />}
              {m.content.trim().length === 0 && m.images?.length ? (
                <p className="message-image-only-hint">(Photo — see reply below)</p>
              ) : null}
            </div>
          </div>
        ))}
        {showAssistant && (
          <div className="message assistant">
            <div className="message-role">assistant (streaming)</div>
            <div className="message-body">
              <SafeMathMessage content={partial} />
            </div>
          </div>
        )}
      </div>
      <div className="composer">
        <div className="composer-stack">
          {pendingImages.length > 0 && (
            <>
              {!looksLikeVisionOllamaModel(ollamaModelName) && (
                <p className="vision-model-hint">
                  <strong>Vision model required for photos.</strong> This app is currently set to use{" "}
                  <code>{ollamaModelName.trim() || "(no model name saved)"}</code> — that name does not look like a
                  vision model. Open <strong>Settings</strong>, set <strong>Model name</strong> to a vision tag from{" "}
                  <code>ollama list</code> (e.g. <code>llava</code>, <code>llama3.2-vision</code>), click{" "}
                  <strong>Save</strong>, then come back to <strong>Chat</strong> so the banner refreshes.{" "}
                  <code>ollama pull …</code> only downloads; it does not change the saved name by itself.
                </p>
              )}
              {looksLikeVisionOllamaModel(ollamaModelName) && (
                <p className="vision-model-ok">
                  Model <code>{ollamaModelName.trim() || "(unset)"}</code> looks vision-capable. If replies still ignore
                  the image, confirm the name matches <code>ollama list</code> and Ollama is running.
                </p>
              )}
              <div className="pending-images">
                {pendingImages.map((p, i) => (
                  <div key={i} className="pending-image-tile">
                    <img src={`data:${p.mimeType};base64,${p.data}`} alt="" />
                    <button
                      type="button"
                      className="pending-image-remove"
                      aria-label="Remove image"
                      onClick={() =>
                        setPendingImages((prev) => prev.filter((_, j) => j !== i))
                      }
                    >
                      ×
                    </button>
                  </div>
                ))}
              </div>
            </>
          )}
          <textarea
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder="Ask a calculus question… Paste or attach a screenshot. Shift+Enter for newline."
            onPaste={(e) => {
              const items = e.clipboardData?.items;
              if (!items) return;
              for (const item of items) {
                if (item.kind === "file" && item.type.startsWith("image/")) {
                  e.preventDefault();
                  const f = item.getAsFile();
                  if (f) void addImageFile(f);
                }
              }
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void send();
              }
            }}
          />
          <div className="composer-actions">
            <button
              type="button"
              className="clear-chat-btn"
              disabled={streaming}
              onClick={() => {
                if (
                  !window.confirm(
                    "Remove all messages in this chat? The thread stays open with a fresh title.",
                  )
                ) {
                  return;
                }
                void (async () => {
                  try {
                    await invoke("clear_thread_messages", { threadId });
                    await reload();
                    onThreadUpdated();
                  } catch (e) {
                    onError(String(e));
                  }
                })();
              }}
            >
              Clear this chat
            </button>
            <input
              ref={fileInputRef}
              type="file"
              accept="image/*"
              multiple
              className="visually-hidden"
              onChange={(e) => {
                const files = e.target.files;
                if (!files?.length) return;
                for (const f of files) void addImageFile(f);
                e.target.value = "";
              }}
            />
            <button
              type="button"
              className="attach-btn"
              disabled={streaming || pendingImages.length >= MAX_ATTACHMENTS}
              onClick={() => fileInputRef.current?.click()}
            >
              Attach image
            </button>
            <button
              type="button"
              disabled={
                streaming || (input.trim().length === 0 && pendingImages.length === 0)
              }
              onClick={() => void send()}
            >
              Send
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
