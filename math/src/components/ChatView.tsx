import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { MessageDto } from "../types";
import { SafeMathMessage } from "./SafeMathMessage";

type Props = {
  threadId: string;
  topicContext: string | null;
  onConsumeTopicContext: () => void;
  onError: (msg: string) => void;
  onThreadUpdated: () => void;
};

export function ChatView({
  threadId,
  topicContext,
  onConsumeTopicContext,
  onError,
  onThreadUpdated,
}: Props) {
  const [messages, setMessages] = useState<MessageDto[]>([]);
  const [input, setInput] = useState("");
  const [streaming, setStreaming] = useState(false);
  const [partial, setPartial] = useState("");
  const partialRef = useRef("");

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

  const send = async () => {
    const text = input.trim();
    if (!text || streaming) return;
    setInput("");
    partialRef.current = "";
    setPartial("");
    setStreaming(true);
    try {
      if (messages.filter((m) => m.role === "user").length === 0) {
        const title = text.length > 48 ? `${text.slice(0, 45)}…` : text;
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

  return (
    <div className="main">
      <div className="chat-area">
        {messages.map((m) => (
          <div key={m.id} className={`message ${m.role}`}>
            <div className="message-role">{m.role}</div>
            <div className="message-body">
              <SafeMathMessage content={m.content} />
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
        <textarea
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="Ask a calculus question… (Shift+Enter for newline)"
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <button type="button" disabled={streaming} onClick={() => void send()}>
          Send
        </button>
      </div>
    </div>
  );
}
