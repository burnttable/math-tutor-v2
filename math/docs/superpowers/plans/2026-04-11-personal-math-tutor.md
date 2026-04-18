# Personal Math Tutor — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship a Tauri desktop app with chat-first UI, local Ollama streaming, SQLite persistence, bundled Calc 1–3 curriculum outline, lesson progress, and ZIP export/import (replace-only).

**Architecture:** React + Vite UI calls Tauri commands for data; Rust owns SQLite, curriculum file reads, ZIP backup, and HTTP to Ollama on loopback only. Assistant tokens stream from Rust to the UI via Tauri **events** (`ollama-chunk`, `ollama-done`, `ollama-error`). On stream failure, **discard** the partial assistant message (nothing written for that turn).

**Tech stack:** Tauri 2, Rust (tokio, rusqlite, reqwest, serde, zip, uuid), React 18 + TypeScript + Vite, KaTeX + `react-katex` or `katex` direct (no raw HTML), Vitest + Testing Library for UI; `cargo test` for Rust.

---

## File map (repo root = `math/`)

| Path | Responsibility |
|------|------------------|
| `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html` | Frontend build |
| `src/main.tsx`, `src/App.tsx` | App shell, routes or view switcher |
| `src/components/ChatView.tsx` | Thread + messages + composer |
| `src/components/ThreadSidebar.tsx` | Thread list, new thread |
| `src/components/TopicsView.tsx` | Curriculum tree, lesson status, “new chat from topic” |
| `src/components/SettingsView.tsx` | Ollama URL/model, theme |
| `src/components/SafeMathMessage.tsx` | Escape text, split LaTeX delimiters, KaTeX render |
| `src/lib/tauri.ts` | Thin wrappers around `invoke` / `listen` |
| `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/build.rs` | Tauri project |
| `src-tauri/src/lib.rs` | Plugin init, command registration, DB path |
| `src-tauri/src/db/mod.rs` | Connection, migrations, queries |
| `src-tauri/src/db/migrations/001_initial.sql` | Schema |
| `src-tauri/src/settings.rs` | get/set settings, URL validation |
| `src-tauri/src/threads.rs` | thread + message CRUD |
| `src-tauri/src/ollama.rs` | HTTP stream, parse Ollama chat NDJSON |
| `src-tauri/src/chat.rs` | Compose system prompt + history, orchestrate stream, insert messages |
| `src-tauri/src/curriculum.rs` | Load `curriculum.json` from resource dir |
| `src-tauri/src/progress.rs` | lesson_progress upserts |
| `src-tauri/src/backup.rs` | export/import ZIP |
| `src-tauri/resources/curriculum.json` | Bundled curriculum (committed) |

**Locked decisions from spec:** React + TS; streaming via **events**; **discard** partial assistant on error; **`tags` JSON column** on `threads`.

---

### Task 1: Scaffold Tauri 2 + React + TypeScript

**Files:**
- Create: project files via official scaffold (see steps)
- Test: manual `npm run tauri dev` launches empty window

- [ ] **Step 1: Create project**

From repo root `math/` (parent if `math` already has `docs/` only, scaffold *inside* `math` or merge — prefer commands that do not delete `docs/`).

If `math` contains only `docs/`, run from `math`:

```bash
npm create tauri-app@latest . -- --template react-ts --manager npm --yes
```

If the tool refuses current dir, create `app/` subfolder and adjust all later paths to `app/` **or** use `npm create tauri-app` in a temp dir and move `src`, `src-tauri`, configs into `math/`. End state: `math/package.json`, `math/src-tauri/`, `math/src/` exist alongside `math/docs/`.

- [ ] **Step 2: Verify dev**

```bash
cd math
npm install
npm run tauri dev
```

Expected: desktop window opens, default React content.

- [ ] **Step 3: Commit (if git initialized)**

```bash
git add package.json package-lock.json vite.config.ts tsconfig.json index.html src src-tauri docs
git commit -m "chore: scaffold Tauri React app for math tutor"
```

---

### Task 2: SQLite schema and migrations

**Files:**
- Create: `src-tauri/src/db/mod.rs`, `src-tauri/src/db/migrations/001_initial.sql`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`

- [ ] **Step 1: Add dependencies** (`src-tauri/Cargo.toml`)

```toml
rusqlite = { version = "0.32", features = ["bundled"] }
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
```

- [ ] **Step 2: Write migration** `src-tauri/src/db/migrations/001_initial.sql`

```sql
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
```

- [ ] **Step 3: Implement `init_db(app_data_dir) -> Result<Connection>`** in `db/mod.rs`

- Apply migration if `PRAGMA user_version` is less than 1: read embedded SQL, `conn.execute_batch`, then set `PRAGMA user_version = 1`.
- Return `Connection` wrapped in `Mutex` pattern for Tauri state.

- [ ] **Step 4: Rust unit test** — temp dir, `init_db`, `PRAGMA user_version` is 1, tables exist.

```bash
cd math/src-tauri && cargo test db::
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/db src-tauri/src/lib.rs
git commit -m "feat(db): add SQLite schema and migrations"
```

---

### Task 3: Tauri commands — threads and messages

**Files:**
- Create: `src-tauri/src/threads.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Define commands**

`list_threads`, `create_thread`, `get_messages`, `append_message`, `update_thread_meta` (title/tags/topic_id).

Use RFC3339 strings for timestamps (`chrono::Utc::now().to_rfc3339()`).

- [ ] **Step 2: `create_thread`** returns new UUID; title default `"New chat"`.

- [ ] **Step 3: Tests** in `threads.rs` with in-memory or temp file DB: create thread, append user message, list messages.

```bash
cargo test threads::
```

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/threads.rs src-tauri/src/lib.rs
git commit -m "feat: add thread and message Tauri commands"
```

---

### Task 4: Settings — get/set with loopback-only URL

**Files:**
- Create: `src-tauri/src/settings.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Implement validation** `fn validate_ollama_url(url: &str) -> Result<(), String>`

- Parse with `url` crate (`url = "2"` in Cargo.toml).
- Scheme must be `http` or `https`.
- Host must be `127.0.0.1` or `localhost` (case-insensitive host).
- Reject others with clear error string.

- [ ] **Step 2: Commands** `get_settings`, `set_settings` (partial updates OK: only provided keys).

- [ ] **Step 3: Tests** — accept `http://127.0.0.1:11434`, reject `http://192.168.1.1:11434`.

```bash
cargo test settings::
```

- [ ] **Step 4: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/settings.rs src-tauri/src/lib.rs
git commit -m "feat: add settings commands with loopback URL validation"
```

---

### Task 5: Ollama client — streaming NDJSON

**Files:**
- Create: `src-tauri/src/ollama.rs`
- Modify: `Cargo.toml` — `reqwest = { version = "0.12", features = ["json", "stream"] }`, `tokio = { version = "1", features = ["full"] }`, `futures-util = "0.3"`

- [ ] **Step 1: Implement** `stream_chat(base_url, model, messages: Vec<OllamaMessage>, on_chunk: impl FnMut(&str)) -> Result<String, String>`

- POST `{base_url}/api/chat` with body:

```json
{
  "model": "<model>",
  "messages": [{"role":"system","content":"..."},{"role":"user","content":"..."}],
  "stream": true
}
```

- Read bytes line-by-line; each line JSON with `message.content` optional; concatenate deltas into full assistant text; call `on_chunk` for each delta.
- Return final full text on normal completion; map `reqwest` errors to user-readable strings.

- [ ] **Step 2: Unit test with mock server** — `axum` or `tiny_http` in `dev-dependencies`, or `mockito`: return two NDJSON lines with content deltas; assert concatenation.

```bash
cargo test ollama::
```

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/ollama.rs src-tauri/Cargo.toml
git commit -m "feat: add Ollama streaming HTTP client"
```

---

### Task 6: Chat orchestration — events, persist, discard on error

**Files:**
- Create: `src-tauri/src/chat.rs`, `src-tauri/src/prompt.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: System prompt constant** in `prompt.rs`

```rust
pub const SYSTEM_PROMPT: &str = r"You are a patient calculus tutor for Calculus 1–3. \
Use clear step-by-step reasoning. Use LaTeX for mathematics ($inline$ and $$display$$). \
If the problem statement is ambiguous, ask a brief clarifying question before solving. \
Do not claim to have run code or tools unless the app provides tool results.";
```

- [ ] **Step 2: Command** `send_user_message { thread_id, content, topic_context: Option<String> }`

- Insert **user** row in `messages`.
- Build Ollama `messages`: system (concat `SYSTEM_PROMPT` + optional `topic_context` paragraph), then last N (e.g. 40) messages from DB excluding the new user line for history (include roles user/assistant only in API payload; strip or map `system` stored rows if any).
- Spawn `tokio::spawn` async task with `AppHandle`; inside, call `stream_chat`; for each chunk `app.emit("ollama-chunk", payload)`.
- On success: insert **assistant** row with full text; `emit("ollama-done", { thread_id })`.
- On error: **do not** insert assistant row; `emit("ollama-error", { thread_id, message })`.

- [ ] **Step 3: Integration test** (optional mock Ollama) — if too heavy, document manual test in Task 10.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/chat.rs src-tauri/src/prompt.rs src-tauri/src/lib.rs
git commit -m "feat: wire chat send with streaming events and persistence"
```

---

### Task 7: Bundled curriculum JSON + load command

**Files:**
- Create: `src-tauri/resources/curriculum.json`, `src-tauri/src/curriculum.rs`
- Modify: `tauri.conf.json` bundle resources if required; `lib.rs`

**Minimal curriculum shape (example top-level):**

```json
{
  "version": 1,
  "courses": [
    {
      "id": "calc1",
      "title": "Calculus 1",
      "topics": [
        {
          "id": "calc1-limits",
          "title": "Limits and continuity",
          "lessons": [
            {
              "id": "eps-delta-intuition",
              "title": "Epsilon-delta intuition",
              "objective": "Explain the formal limit using epsilon-delta language.",
              "suggested_prompts": [
                "Explain epsilon-delta definition of a limit with a concrete numerical example."
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

Add similar skeleton entries for Calc 2 and Calc 3 (3–5 topics each with 2–4 lessons) — content can be minimal; structure matters.

- [ ] **Step 1: Command** `get_curriculum() -> serde_json::Value` reads bundled file at runtime (`include_str!` for tests; `std::fs::read_to_string` from resource path resolved via `tauri::api::path::resource_dir` or Tauri 2 resource resolver).

- [ ] **Step 2: Test** — parse JSON, `version == 1`.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/resources/curriculum.json src-tauri/src/curriculum.rs src-tauri/src/lib.rs src-tauri/tauri.conf.json
git commit -m "feat: add bundled calculus curriculum JSON"
```

---

### Task 8: Lesson progress commands

**Files:**
- Create: `src-tauri/src/progress.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Commands** `get_progress`, `set_lesson_status { topic_id, lesson_id, status }`

- [ ] **Step 2: Tests** upsert and read.

```bash
cargo test progress::
```

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/progress.rs src-tauri/src/lib.rs
git commit -m "feat: add lesson progress commands"
```

---

### Task 9: Export / import ZIP (replace-only, zip-slip safe)

**Files:**
- Create: `src-tauri/src/backup.rs`
- Modify: `Cargo.toml` — `zip = { version = "2", default-features = false, features = ["deflate"] }`

- [ ] **Step 1: Export command** `export_backup(path: String) -> Result<(), String>`

- Create temp zip; add `manifest.json`:

```json
{
  "app": "math-tutor",
  "app_version": "<from crate VERSION or const>",
  "schema_version": 1,
  "curriculum_version": 1,
  "exported_at": "<RFC3339>"
}
```

- Copy current DB file path (from app data) into zip as `database.sqlite`; `finish()`.

- [ ] **Step 2: Import command** `import_backup(path: String) -> Result<(), String>` (UI must confirm before invoke)

- Open zip; iterate entries; **only** allow exact names `manifest.json` and `database.sqlite` (reject `../` paths).
- Validate manifest `schema_version` supported (e.g. `== 1` for v1).
- Rename live DB to `*.bak` timestamp; write extracted DB to app data path; app may need to **restart DB connection** or instruct user to restart app — document: call internal `reopen_db()` if implemented, else `emit("db-restarted")` and frontend reload.

- [ ] **Step 3: Tests** — zip-slip attempt with `evil/../database.sqlite` must fail; good zip succeeds on temp dir.

```bash
cargo test backup::
```

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/backup.rs src-tauri/Cargo.toml src-tauri/src/lib.rs
git commit -m "feat: add ZIP backup export and replace import"
```

---

### Task 10: React UI — shell, sidebar, chat, settings

**Files:**
- Modify/create under `src/`

- [ ] **Step 1: State** — use React state + `invoke` for threads/messages/settings; `listen('ollama-chunk', ...)` and `listen('ollama-done'|'ollama-error', ...)` registered in `ChatView` mount, cleaned up on unmount.

- [ ] **Step 2: Layout** — `ThreadSidebar` left, main area `ChatView` or `TopicsView` or `SettingsView` via tabs or buttons.

- [ ] **Step 3: ChatView** — list messages asc; composer; on send call `send_user_message`; buffer streaming assistant text in state until `ollama-done`.

- [ ] **Step 4: SettingsView** — inputs for base URL/model; save via `set_settings`; show validation error string from backend.

- [ ] **Step 5: Manual verify** — with Ollama running, send message, see stream.

- [ ] **Step 6: Commit**

```bash
git add src
git commit -m "feat: add React shell with chat and settings"
```

---

### Task 11: Safe math rendering (KaTeX)

**Files:**
- Create: `src/components/SafeMathMessage.tsx`, `src/components/SafeMathMessage.test.tsx`
- Modify: `package.json` — add `katex`, `@types/katex`

- [ ] **Step 1: Escape HTML** — user content: replace `&`, `<`, `>` first.

- [ ] **Step 2: Parse delimiters** — split by `$...$` and `$$...$$` (simple state machine or regex with care); non-math segments as plain text nodes; math segments through KaTeX `renderToString` with `{ throwOnError: false, output: 'html' }`; assemble **sanitized** fragment (React: `dangerouslySetInnerHTML` only for KaTeX output segments, not raw user HTML — prefer rendering KaTeX to string per segment and composing under a wrapper that never injects raw user HTML). Safer pattern: render each math block via `katex.renderToString` and plain text in `<span>` children only.

- [ ] **Step 3: Vitest** — input with `<script>` must not execute (JSDOM); math segment renders without throw.

```bash
cd math && npm test
```

- [ ] **Step 4: Commit**

```bash
git add src/components/SafeMathMessage.tsx src/components/SafeMathMessage.test.tsx package.json package-lock.json
git commit -m "feat: add safe KaTeX message rendering with tests"
```

---

### Task 12: Topics view + new thread with topic context

**Files:**
- Create: `src/components/TopicsView.tsx`
- Modify: `src/App.tsx`, possibly `chat.rs` / frontend only

- [ ] **Step 1:** `invoke('get_curriculum')`, render tree.

- [ ] **Step 2:** On lesson click: `create_thread`, then optional `append_message` with `role: system` **or** pass `topic_context` on first user message only — align with backend: use `topic_context` string built from lesson title + objective + suggested prompt index 0.

Example `topic_context`:

```
Context: The student opened lesson "Epsilon-delta intuition" in Calculus 1.
Objective: Explain the formal limit using epsilon-delta language.
Prefer to relate explanations to this lesson unless the student changes topic.
```

- [ ] **Step 3:** Lesson status dropdown calls `set_lesson_status`.

- [ ] **Step 4: Commit**

```bash
git add src/components/TopicsView.tsx src/App.tsx
git commit -m "feat: add topics browser and topic-scoped chats"
```

---

### Task 13: Polish, error UI, README

**Files:**
- Create: `README.md`
- Modify: error banners for `ollama-error`, empty states, thread title auto-update from first user message (call `update_thread_meta` after first send).

- [ ] **Step 1: README** — prerequisites (Node, Rust, Ollama), `npm install`, `npm run tauri dev`, where data lives on Windows, export/import warnings.

- [ ] **Step 2: Commit**

```bash
git add README.md src
git commit -m "docs: add README and chat UX polish"
```

---

## Plan self-review

- **Spec coverage:** Chat, Ollama local, SQLite, curriculum, progress, export/import replace, loopback URL, safe math, stream discard on error — each has tasks.
- **Placeholders:** None intentional; subagents must replace `math` paths if scaffold used `app/` subfolder and update plan paths consistently.
- **Types:** `schema_version` in manifest matches DB `user_version` convention — keep both integer `1` for v1.

---

## Subagent-driven execution (your choice)

**Controller (this session or you):**

1. Read this plan once; create **TodoWrite** with one item per **Task** (1–13).
2. For each task in order: dispatch an **implementer** subagent with **full task section text** + “repo root is `.../math`” + link to spec `docs/superpowers/specs/2026-04-11-personal-math-tutor-design.md`.
3. After each implementer completion: dispatch **spec reviewer** (compare to spec + task), then **code quality reviewer**; fix loops until both pass.
4. **Do not** run two implementer subagents in parallel on the same repo.
5. After Task 13: optional **finishing-a-development-branch** skill; final reviewer pass.

If Git is not initialized, implementer **skips commit steps** but keeps changes staged or notes “no git”.

---

**Plan complete and saved to** `docs/superpowers/plans/2026-04-11-personal-math-tutor.md`.

You chose **subagent-driven** execution: follow **subagent-driven-development** (implementer → spec review → code quality review per task, then next task).

When you want implementation to start, say **“start Task 1”** (or **“run the plan”**) and execution can proceed task by task.
