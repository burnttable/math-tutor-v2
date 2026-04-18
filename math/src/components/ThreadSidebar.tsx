import type { ThreadDto } from "../types";

type Props = {
  threads: ThreadDto[];
  activeId: string | null;
  onSelect: (id: string) => void;
  onNew: () => void;
};

export function ThreadSidebar({ threads, activeId, onSelect, onNew }: Props) {
  return (
    <aside className="sidebar">
      <h2>Chats</h2>
      <button type="button" className="new-thread-btn" onClick={onNew}>
        + New chat
      </button>
      <div className="thread-list">
        {threads.map((t) => (
          <button
            key={t.id}
            type="button"
            className={`thread-item ${t.id === activeId ? "active" : ""}`}
            onClick={() => onSelect(t.id)}
          >
            {t.title}
          </button>
        ))}
      </div>
    </aside>
  );
}
