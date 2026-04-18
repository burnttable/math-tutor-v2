import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ChatView } from "./components/ChatView";
import { SettingsView } from "./components/SettingsView";
import { ThreadSidebar } from "./components/ThreadSidebar";
import { TopicsView } from "./components/TopicsView";
import type { ThreadDto } from "./types";
import "./App.css";

type Tab = "chat" | "topics" | "settings";

function App() {
  const [tab, setTab] = useState<Tab>("chat");
  const [threads, setThreads] = useState<ThreadDto[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pendingTopic, setPendingTopic] = useState<{
    threadId: string;
    ctx: string;
  } | null>(null);
  /** Bumped after Settings > Save so ChatView refetches Ollama model (covers edge cases without remount). */
  const [settingsBump, setSettingsBump] = useState(0);

  const refreshThreads = useCallback(async () => {
    try {
      const list = await invoke<ThreadDto[]>("list_threads");
      setThreads(list);
      setPendingTopic((p) => {
        if (!p) return null;
        return list.some((t) => t.id === p.threadId) ? p : null;
      });
      setActiveId((prev) => {
        if (prev && list.some((t) => t.id === prev)) return prev;
        return list[0]?.id ?? null;
      });
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        const list = await invoke<ThreadDto[]>("list_threads");
        setThreads(list);
        if (list.length === 0) {
          const t = await invoke<ThreadDto>("create_thread", { title: null });
          setThreads([t]);
          setActiveId(t.id);
        } else {
          setActiveId(list[0].id);
        }
      } catch (e) {
        setError(String(e));
      }
    })();
  }, []);

  const newThread = async () => {
    try {
      const t = await invoke<ThreadDto>("create_thread", { title: null });
      setPendingTopic(null);
      setActiveId(t.id);
      setTab("chat");
      await refreshThreads();
    } catch (e) {
      setError(String(e));
    }
  };

  const startLessonChat = async (ctx: string) => {
    try {
      const t = await invoke<ThreadDto>("create_thread", { title: null });
      setActiveId(t.id);
      setPendingTopic({ threadId: t.id, ctx });
      setTab("chat");
      await refreshThreads();
    } catch (e) {
      setError(String(e));
    }
  };

  const importBackup = async () => {
    if (
      !window.confirm(
        "Import replaces your local database. Continue? (The current file is renamed to .bak.)",
      )
    ) {
      return;
    }
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "Zip", extensions: ["zip"] }],
      });
      if (path === null) return;
      const p = Array.isArray(path) ? path[0] : path;
      await invoke("import_backup", { zipPath: p });
      setPendingTopic(null);
      await refreshThreads();
      window.alert("Import finished. If the UI looks stale, restart the app.");
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="app-shell">
      <ThreadSidebar
        threads={threads}
        activeId={activeId}
        onSelect={(id) => {
          setActiveId(id);
          setTab("chat");
          setPendingTopic((p) => (p && p.threadId !== id ? null : p));
        }}
        onNew={() => void newThread()}
      />
      <div style={{ flex: 1, display: "flex", flexDirection: "column", minWidth: 0 }}>
        <header className="toolbar">
          <button
            type="button"
            className={tab === "chat" ? "active" : ""}
            onClick={() => setTab("chat")}
          >
            Chat
          </button>
          <button
            type="button"
            className={tab === "topics" ? "active" : ""}
            onClick={() => setTab("topics")}
          >
            Topics
          </button>
          <button
            type="button"
            className={tab === "settings" ? "active" : ""}
            onClick={() => setTab("settings")}
          >
            Settings
          </button>
          <button type="button" onClick={() => void importBackup()}>
            Import backup…
          </button>
        </header>
        {error && (
          <div className="error-banner" role="alert">
            {error}{" "}
            <button type="button" onClick={() => setError(null)}>
              Dismiss
            </button>
          </div>
        )}
        {tab === "chat" && activeId && (
          <ChatView
            threadId={activeId}
            appTab={tab}
            settingsBump={settingsBump}
            topicContext={
              pendingTopic?.threadId === activeId ? pendingTopic.ctx : null
            }
            onConsumeTopicContext={() => setPendingTopic(null)}
            onError={(m) => setError(m)}
            onThreadUpdated={() => void refreshThreads()}
          />
        )}
        {tab === "topics" && (
          <TopicsView
            onStartLesson={(ctx) => void startLessonChat(ctx)}
            onError={(m) => setError(m)}
          />
        )}
        {tab === "settings" && (
          <SettingsView
            onError={(m) => setError(m)}
            onChatsCleared={() => void refreshThreads()}
            onSettingsSaved={() => setSettingsBump((n) => n + 1)}
          />
        )}
      </div>
    </div>
  );
}

export default App;
