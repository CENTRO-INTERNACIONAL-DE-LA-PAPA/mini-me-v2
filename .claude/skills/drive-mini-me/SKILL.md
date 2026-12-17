---
name: drive-mini-me
description: Open Mini-Me Canary's debug build on Windows and click, type, read and take screenshots in its window, to check a change in the running app instead of asking the user to click. Use when a task's verification needs the app's UI (for example "Test model" in Settings), or when the user asks Claude to try something in Mini-Me.
---

# Driving Mini-Me Canary

`npm.cmd run drive -s -- <command>` opens the debug build of Mini-Me Canary through `tauri-driver`
and keeps one session between commands. Windows only. `-s` hides npm's banner. Everything it
installs or writes goes to the gitignored `.tools/`.

## Ask the user first

- Before installing `tauri-driver`: `cargo install tauri-driver --locked --root .tools`.
- Before `setup` (first time, or after WebView2 updates; `start` says when): it downloads the
  matching `msedgedriver` (about 10 MB) from `msedgedriver.microsoft.com`.
- Before the first `start` on a machine: antivirus has blocked processes Claude started.
- Before anything that calls a paid model or saves Canary's Settings: say what will be sent or
  changed.

If antivirus or a permission check blocks a command, stop and tell the user. Don't retry or work
around it.

## Before starting

1. `.tools/bin/tauri-driver.exe` exists and `setup` reports the driver.
2. The debug build comes from `npm.cmd run tauri:dev` (a plain `cargo build` makes Mini-Me, which
   `start` refuses). After Rust changes, the user rebuilds with `tauri:dev` and closes the window.
3. Nothing else runs Canary from this checkout, and `npm.cmd run dev` runs in the background.

`start` checks all of this and says what's missing.

## Commands

| Command | Does |
|---|---|
| `start` | Opens Canary, keeps the session |
| `click <text>` | Clicks the one visible button, link, tab or option whose text, aria-label or title is exactly `<text>` |
| `type <label> <text>` | Replaces the text of the field with that label, aria-label or placeholder |
| `read` | Prints the window's visible text |
| `screenshot` | Saves a PNG in `.tools/app-driver/screenshots/`, prints the path; open it with Read |
| `flow test-model` | Settings, Models & keys, "Test model"; prints the result and a screenshot path |
| `stop` | Closes Canary, its sidecar and the driver |

- `click` or `type` matching nothing or several elements fails without acting: `read` for the
  exact text.
- Clicking "Settings" while it's open closes it. Settings changes need "Save"; `stop` discards
  them.
- Always `stop` when done, even after a failure.
