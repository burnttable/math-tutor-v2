# Math Tutor (desktop)

Personal **Calculus 1–3** tutor: **chat-first** UI, **local Ollama** only, **SQLite** storage, optional **topics** outline, **ZIP export/import** (replace).

## Requirements

- [Node.js](https://nodejs.org/) (LTS) and npm (in PowerShell, use `npm.cmd` if script execution is blocked)  
- [Rust](https://rustup.rs/) (stable), default **Windows MSVC** host (`x86_64-pc-windows-msvc`)  
- **Visual Studio Build Tools** with **Desktop development with C++** (installs `link.exe` and the Windows SDK). This is required for Tauri on Windows; plain MinGW is not supported for this project.  
  - Download: [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) → enable workload **Desktop development with C++** → restart the terminal after install.  
- [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (usually already present on Windows 10/11)  
- [Ollama](https://ollama.com/) running locally with a chat model pulled (e.g. `ollama pull llama3.2`).  
  To **solve problems from photos or screenshots**, pick a **vision** model in Settings and pull it first (e.g. `ollama pull llava` or `ollama pull llama3.2-vision`).

See also: [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

## Run in development

```powershell
cd C:\Users\Oit-student\Downloads\math
npm.cmd install
npm.cmd run tauri dev
```

## Data and backup

- Database: Windows `%APPDATA%\com.mathtutor.app\math-tutor.db` (see Tauri `identifier` in `src-tauri/tauri.conf.json`).
- **Export:** Settings → Export backup (ZIP).
- **Import:** toolbar **Import backup…** — replaces the database after renaming the current file to `*.sqlite.bak.<timestamp>`. Restart the app if anything looks off.

## Ollama URL

Only `http://127.0.0.1:...` or `http://localhost:...` is accepted (v1 security rule). Change model and URL under **Settings**.

## Scripts

| Command           | Description                |
|-------------------|----------------------------|
| `npm run dev`     | Vite only (browser shell)  |
| `npm run tauri dev` | Full desktop app        |
| `npm run build`   | Frontend production build  |
| `npm test`        | Vitest (UI unit tests)     |

## License

Private / your choice.
