# shotmark-rune — project notes

Rewrite of shotmark (Tauri, `~/workspace/tool/shotmark`) on [Rune](https://github.com/anomalyco/rune),
a pre-release Rust GPU UI framework. Windows is the target. Edit in WSL, build and run on Windows.

- `core/` — pure annotation logic (model, tools, history, hit-test, hand-drawn geometry). No Rune;
  `cargo test -p shotmark-core` runs anywhere.
- `app/` — the Rune app: `state.rs` (editor state machine, unit-tested), `view.rs`, `actions.rs`
  (paste/open/copy/save), `system.rs` (tray, notifications, autostart), `capture.rs` (Snipping Tool
  clipboard owner check).

## Rune

- Pinned to one `dev` rev in `app/Cargo.toml`. Rune needs Rust **1.99.1** (`rust-toolchain.toml`);
  older cargo silently skips its manifests and reports "no matching package named `rune`".
- Grep the API index in a Rune checkout (`docs/api-index.md`) before writing a method name. Its
  README names APIs that don't exist (`App::tray` → `rune::Tray`, `App::single_instance` →
  `rune::single_instance`).
- `Color` is linear and `Color::hex` formats one to a string; build colours with
  `Color::srgb(0xRRGGBB)` / `srgba(0xRRGGBBAA)`.

## Build and run

All scripts derive Windows paths from `%USERPROFILE%` (`tools/env.sh`).

| Command | What it does |
|---|---|
| `cargo check -p shotmark` / `cargo test` | Fast loop in WSL. `cfg(windows)` code is not checked here. |
| `tools/win-cargo build -p shotmark [--release]` | Windows cargo on this checkout; target dir `%USERPROFILE%\shotmark-rune-target`. |
| `tools/win-run [--hidden]` | Restart the debug build with the inspector pipe. Stops only this build, never the installed Tauri shotmark (same exe name). `EXE=<path>` runs another build. |
| `tools/inspect <subcommand>` | `rune inspect` against the running app (`hello`, `tree`, `snap <file.png>`, `input <json>`). |
| `tools/e2e` / `tools/e2e-more` | End-to-end checks; run on a fresh `tools/win-run`, `e2e` first. `W=3840 H=2160 tools/e2e` for 4K. |

Package: `rune bundle --bin-path <release exe> --format win-zip --id com.shotmark.rune` from `app/`
(the `win-setup` installer needs `rune-update` wired into `main`).

## MCP

`.mcp.json` registers `rune.exe inspect --socket \\.\pipe\shotmark-dev mcp` (snap, tree, input,
wait…). It connects per call, so start the app with `tools/win-run` first. Release builds expose
the pipe only with `--features rune/tooling`.

## Gotchas

- **Export must capture the always-mounted copy.** `view.rs` keeps an unzoomed copy of the paper
  (`EXPORT_KEY`) behind the UI. Capturing the zoomed on-screen paper resamples the screenshot;
  mounting the copy only for the capture returns a 2-bit placeholder. `tools/e2e` checks pixels.
- **Copy/save encode on a worker thread** (`actions::export`); PNG for a 4K shot blocks for seconds
  otherwise.
- **Closing hides the window** (`on_close_request` → `Defer` + `AppHandle::hide`) so the tray
  reopens it without rebuilding the GPU surface.
- **App id is `com.shotmark.rune`** (`.dev` suffix in debug builds), distinct from the Tauri
  build's `com.shotmark.app`. A shared id makes `single_instance` hand the launch to the other
  running copy and exit, so a debug run would just pop the installed app's window.
- **Icons come from the exe's resources** (`build.rs` embeds `icons/icon.ico` and the manifest;
  `main` calls `set_app_icon_resource`). Rune sets no window or taskbar icon on its own.
- **Inspector scripts:** key steps take `"name"` (`{"type":"key","name":"Enter"}`); a multi-char
  `"type"` step drops characters, so use `{"type":"ime","commit":"…"}`. Under `--inspect-socket`
  file dialogs are virtual: answer with `{"type":"file-dialog","path":"C:/…"}`.
- Launching from WSL: start the exe through `powershell Start-Process` with stdio redirected (see
  `tools/win-run`), or the interop pipe keeps the shell waiting; `\\.\pipe\…` needs single quotes.
