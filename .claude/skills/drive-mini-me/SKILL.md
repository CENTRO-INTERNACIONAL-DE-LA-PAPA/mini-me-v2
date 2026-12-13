---
name: drive-mini-me
description: Open Mini-Me Canary's debug build on Windows and click, type, read and take screenshots in its window, to check a change in the running app instead of asking the user to click. Use when a task's verification needs the app's UI (for example "Test model" in Settings), or when the user asks Claude to try something in Mini-Me.
---

# Driving Mini-Me Canary

`npm.cmd run drive -- <command>` (see `scripts/app-driver/` and `openspec/specs/app-driver/spec.md`)
opens the **debug build of Mini-Me Canary** through `tauri-driver` and keeps one session open
between commands. It works on Windows only. Add `-s` (`npm.cmd run drive -s -- …`) to hide npm's
banner so only the command's result is printed.

## Ask the user first

- Before `setup` when the driver is missing or WebView2 updated: it downloads `msedgedriver`
  (about 10 MB) from `msedgedriver.microsoft.com`.
- Before installing `tauri-driver` (`cargo install tauri-driver --locked --root .tools`).
- Before the first `start` on a machine: antivirus has blocked processes started by Claude there.
- Before a flow or click that calls a paid model (such as "Test model" with a cloud provider), and
  before saving anything in Canary's Settings: say what will be sent or changed.

If a command is blocked by antivirus or a permission check, stop and tell the user; do not retry
or work around it.

## Before starting

1. `.tools/bin/tauri-driver.exe` exists, and `npm.cmd run drive -s -- setup` reports the driver.
2. The debug build is Mini-Me Canary's: it comes from `npm.cmd run tauri:dev` (a plain
   `cargo build` produces Mini-Me instead, which `start` refuses). After changing Rust code, the
   user builds it with `tauri:dev` and then closes the window.
3. Nothing else runs Canary from this checkout (`tauri:dev` stopped), and the UI server runs:
   `npm.cmd run dev` in the background.

`start` checks all of this and says what is missing.

## Commands

| Command | What it does |
|---|---|
| `start` | Opens Canary and keeps the session |
| `click <text>` | Clicks the one visible button, link, tab or option whose text, aria-label or title is exactly `<text>` |
| `type <label> <text>` | Replaces the text of the field whose label, aria-label or placeholder is `<label>` |
| `read` | Prints the window's visible text |
| `screenshot` | Saves a PNG in `.tools/app-driver/screenshots/` and prints its path; open it with Read to see it |
| `flow test-model` | Settings → Models & keys → "Test model"; prints the popover's final text and a screenshot path |
| `stop` | Closes Canary, its sidecar and the driver |

A `click` or `type` that matches nothing, or more than one element, fails and changes nothing:
`read` the window to find the exact text. Clicking "Settings" while Settings is open closes it.
Changes in Settings fields are not kept unless "Save" is clicked; `stop` discards them.

## Example: checking "Test model"

```powershell
npm.cmd run drive -s -- start
npm.cmd run drive -s -- flow test-model
npm.cmd run drive -s -- stop
```

Always `stop` when done, even after a failure, so no window or driver is left running.
