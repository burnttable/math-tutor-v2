import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import type { SettingsDto } from "../types";

type Props = {
  onError: (msg: string) => void;
  /** Called after all conversations are wiped so the sidebar can refresh. */
  onChatsCleared?: () => void;
  /** Called after Ollama settings save so Chat can refetch the model name. */
  onSettingsSaved?: () => void;
};

export function SettingsView({ onError, onChatsCleared, onSettingsSaved }: Props) {
  const [s, setS] = useState<SettingsDto | null>(null);
  const [url, setUrl] = useState("");
  const [model, setModel] = useState("");
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    void (async () => {
      try {
        const v = await invoke<SettingsDto>("get_settings");
        setS(v);
        setUrl(v.ollama_base_url);
        setModel(v.ollama_model);
      } catch (e) {
        onError(String(e));
      }
    })();
  }, [onError]);

  const saveSettings = async () => {
    setSaved(false);
    try {
      await invoke("set_settings", {
        ollamaBaseUrl: url,
        ollamaModel: model,
      });
      setSaved(true);
      onSettingsSaved?.();
    } catch (e) {
      onError(String(e));
    }
  };

  const clearAllChats = async () => {
    if (
      !window.confirm(
        "Delete every conversation and all messages? This cannot be undone. One empty chat will remain.",
      )
    ) {
      return;
    }
    try {
      await invoke("clear_all_chat_history");
      onChatsCleared?.();
    } catch (e) {
      onError(String(e));
    }
  };

  const exportZip = async () => {
    try {
      const path = await save({
        defaultPath: "math-tutor-backup.zip",
        filters: [{ name: "Zip", extensions: ["zip"] }],
      });
      if (!path) return;
      await invoke("export_backup", { outPath: path });
    } catch (e) {
      onError(String(e));
    }
  };

  if (!s) return <div className="main chat-area">Loading settings…</div>;

  return (
    <div className="main chat-area">
      <h2 style={{ marginTop: 0 }}>Settings</h2>
      <p style={{ color: "#8b949e", maxWidth: "36rem" }}>
        Ollama listens on your PC at <strong>http://127.0.0.1:11434</strong> by default. This
        app only allows that host (or <code>localhost</code>). The field below is that
        address unless you changed Ollama’s port.
      </p>
      <form
        className="settings-form"
        onSubmit={(e) => {
          e.preventDefault();
          void saveSettings();
        }}
      >
        <fieldset>
          <legend>Ollama connection</legend>
          <label htmlFor="ollama-base-url">Base URL</label>
          <span className="field-hint">
            Full URL including port (default <code>http://127.0.0.1:11434</code>).
          </span>
          <input
            id="ollama-base-url"
            name="ollamaBaseUrl"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder="http://127.0.0.1:11434"
            autoComplete="off"
            spellCheck={false}
          />
          <label htmlFor="ollama-model">Model name</label>
          <span className="field-hint">
            Same name as in <code>ollama list</code> (e.g. <code>llama3.2</code>). For{" "}
            <strong>photo / screenshot</strong> questions, use a <strong>vision</strong> model
            (e.g. <code>llava</code>, <code>llama3.2-vision</code>) — run{" "}
            <code>ollama pull &lt;model&gt;</code> first.
          </span>
          <input
            id="ollama-model"
            name="ollamaModel"
            value={model}
            onChange={(e) => setModel(e.target.value)}
            placeholder="llama3.2"
            autoComplete="off"
            spellCheck={false}
          />
        </fieldset>
        <button type="submit">Save</button>
        {saved && (
          <span style={{ marginLeft: "1rem", color: "#3fb950" }}>Saved.</span>
        )}
      </form>
      <hr style={{ borderColor: "#30363d", margin: "2rem 0" }} />
      <h3>Chat history</h3>
      <p style={{ color: "#8b949e", maxWidth: "36rem", marginTop: 0 }}>
        To clear only the chat you are viewing, use <strong>Clear this chat</strong> on the Chat tab.
        Use the button below to remove <strong>all</strong> threads at once.
      </p>
      <button type="button" className="danger-btn" onClick={() => void clearAllChats()}>
        Clear all conversations…
      </button>
      <hr style={{ borderColor: "#30363d", margin: "2rem 0" }} />
      <h3>Backup</h3>
      <button type="button" className="new-thread-btn" onClick={() => void exportZip()}>
        Export backup (ZIP)
      </button>
    </div>
  );
}
