PRAGMA foreign_keys = ON;

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

INSERT INTO settings (key, value) VALUES
  ('schema_version', '1'),
  ('ollama_base_url', 'http://127.0.0.1:11434'),
  ('ollama_model', 'llama3.2'),
  ('curriculum_version', '1'),
  ('theme', 'system');

CREATE TABLE threads (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  topic_id TEXT,
  tags TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE messages (
  id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
  content TEXT NOT NULL,
  created_at TEXT NOT NULL,
  metadata TEXT,
  UNIQUE (id)
);

CREATE INDEX idx_messages_thread ON messages(thread_id, created_at);

CREATE TABLE lesson_progress (
  topic_id TEXT NOT NULL,
  lesson_id TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('not_started', 'in_progress', 'done', 'review')),
  updated_at TEXT NOT NULL,
  PRIMARY KEY (topic_id, lesson_id)
);
