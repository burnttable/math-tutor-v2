# Personal Math Tutor (Calculus) — Design Specification

**Date:** 2026-04-11  
**Status:** Approved by sections 1–4 (conversation); pending final review of this document.

---

## 1. Purpose and success criteria

**Purpose:** A **personal** desktop tutor for **Calculus 1–3** that is **chat-first**, uses **local Ollama** only in v1, persists data **locally**, and supports **optional structured topics** plus **backup export/import**.

**Success for v1:**

- User can have a **default chat** with streamed assistant replies from a **configurable local Ollama** model.
- User can browse a **bundled Calc 1–3 outline**, open a topic, and start or continue chats with **injected topic context** (lightweight, not a full LMS).
- User can mark **lesson progress** (minimal states) and organize threads with optional **tags**.
- User can **export** a ZIP backup and **import** it with a **replace** strategy and validation.
- App fails **clearly** when Ollama is down or the model is missing; math renders **safely** in the UI.

---

## 2. Product scope and UX (Section 1)

### 2.1 In scope (v1)

- **Chat-first:** Primary screen is a message thread; LaTeX-friendly rendering for user and assistant content.
- **Local LLM only:** Settings for **Ollama base URL** and **model name**; all generation via local HTTP (see Architecture).
- **Structured add-on:** **Topics** view: Calc 1–3 units → lessons with short objectives and suggested prompts. Opening a topic may start a **new thread** with **system/topic context** prepended (implementation detail: either hidden system messages or server-side prompt assembly in Rust).
- **Light progress:** Per-lesson status: `not_started`, `in_progress`, `done`, `review`.
- **Thread metadata:** Title (auto from first user line or default), optional `topic_id`, optional **tags** (stored as JSON array on thread or normalized table—implementation choice).
- **Backup:** Export ZIP (manifest + SQLite). Import with validation; **replace-only** for v1 (current DB renamed to `.bak` then replaced), with explicit user confirmation.

### 2.2 Out of scope (v1)

- Cloud LLM APIs, accounts, multi-user sync.
- Mobile apps, automated grading of handwritten work, integrated CAS/symbolic engine.
- Full adaptive/spaced-repetition engine; merge-import; attachments in ZIP.

---

## 3. Architecture and Ollama (Section 2)

### 3.1 Stack

- **Shell:** **Tauri** desktop app (Windows primary target), WebView UI.
- **UI:** Web frontend (framework choice deferred to implementation plan; e.g. React or Vue).
- **Data:** **SQLite** in the application data directory; all DB access from **Rust** via **Tauri commands**.
- **Inference:** Rust HTTP client to Ollama (default `http://127.0.0.1:11434`), streaming; forward tokens to UI via **Tauri events** or equivalent streaming pattern (single chosen pattern in plan).

### 3.2 Components

1. **Chat (Rust):** Assembles prompt from: fixed **system instructions** (tutor persona for Calc 1–3, step-by-step, LaTeX, clarify ambiguities) + optional **topic context** + recent **messages** from SQLite; calls Ollama; streams response; persists final assistant message on completion.
2. **Curriculum (static):** Bundled **JSON** (or split files) under app resources; read-only at runtime; referenced by `topic_id` / `lesson_id` strings stable across app versions where possible.
3. **Backup (Rust):** Export writes manifest + DB copy to ZIP; import validates, confirms replace, performs atomic swap after backup of existing DB.

### 3.3 Configuration

- Persist `ollama_base_url`, `ollama_model`, UI preferences, `schema_version` (settings row or dedicated table).
- No cloud API secrets in v1.

### 3.4 Failure handling (conceptual)

- **Ollama unreachable:** Clear UI copy; optional “copy diagnostics.”
- **Invalid model:** Settings hint to pull/select model.
- **Stream interrupted:** Implementation plan chooses: discard partial vs save failed partial vs “retry”; must be consistent and documented in plan.

---

## 4. Data model, persistence, export/import (Section 3)

### 4.1 SQLite tables (v1)

| Table            | Purpose |
|------------------|---------|
| `settings`       | Key-value or typed columns: Ollama URL/model, UI prefs, `schema_version`. |
| `threads`        | `id`, `title`, `created_at`, `updated_at`, optional `topic_id`, optional `tags` (JSON) or `thread_tags` table. |
| `messages`       | `id`, `thread_id`, `role` (`user` \| `assistant` \| `system`), `content`, `created_at`, optional `metadata` JSON. |
| `lesson_progress`| `topic_id`, `lesson_id`, `status`, `updated_at`; unique (`topic_id`, `lesson_id`). |

### 4.2 Curriculum assets

- Shipped with app: `curriculum_version` in manifest on export.
- Not stored in SQLite unless a future feature requires user-authored curriculum.

### 4.3 Export ZIP layout

- `manifest.json`: app version, `schema_version`, `curriculum_version`, export timestamp.
- `database.sqlite` (single file) or agreed filename; no arbitrary extra paths in v1.

### 4.4 Import

- **Replace-only (v1):** Validate manifest and allowed schema range; confirm dialog; copy current DB to `*.bak`; extract and place new DB; restart or reopen connections as needed.

### 4.5 Migrations

- Numbered migrations run on app startup; bump `schema_version` when schema changes.

---

## 5. Testing, security, v1 boundary (Section 4)

### 5.1 Testing

- **Rust:** migrations; export/import edge cases (bad ZIP, bad manifest, missing DB in ZIP); Ollama client with **mock server** or injected transport (timeout, partial stream).
- **Frontend:** render tests for messages + LaTeX path; thread list behavior.
- **Manual smoke:** no Ollama, wrong model, long chat, export → import replace.

### 5.2 Security

- **Math/UI:** Do not render untrusted HTML; use **KaTeX** (or equivalent) on **escaped** content with controlled LaTeX delimiters only.
- **Ollama URL:** v1 **restrict to loopback** (`127.0.0.1` / `localhost`) unless product explicitly adds “advanced” later.
- **Import:** Prevent zip-slip; allowlist extracted paths to `manifest.json` and `database.sqlite` only.

---

## 6. Open decisions (to lock in implementation plan)

| Topic | Decision space |
|-------|----------------|
| Frontend framework | React vs Vue vs Svelte (team preference / defaults). |
| Streaming API | Tauri events vs channel; exact Ollama API endpoints for chosen model flow. |
| Partial stream on error | Discard vs persist failed row. |
| `tags` | JSON column vs `thread_tags` table. |

---

## 7. Next step

After you approve this document as written, the next superpowers phase is **writing-plans**: produce `docs/superpowers/plans/2026-04-11-<feature>.md` with bite-sized tasks (Tauri init, DB, Ollama client, UI, curriculum seed, export/import, tests).
