# Design

## Context

See `proposal.md` for why. Mini-Me is a Tauri 2 app; on Windows its window is a WebView2
webview. `tauri-driver` is Tauri's WebDriver server: it starts the app's executable and forwards
WebDriver commands to Edge's `msedgedriver`, which must match the WebView2 Runtime's version
exactly (158.0.4370.45 on the machine this was planned on). `npm.cmd run tauri:dev` builds
`src-tauri/target/debug/mini-me.exe` with `tauri.canary.conf.json`, so that executable is Mini-Me
Canary, and it loads the UI from Vite at `http://localhost:1420`. A plain `cargo build` writes the
same path with the base config, which is Mini-Me with Mini-Me's own data and keychain.

The UI's controls already carry what a user sees: visible text, or an accessible name on icon
buttons ("Test model", "Settings"). The skill runs on the developer's machine, where antivirus has
blocked builds started by Claude.

## Goals / Non-Goals

**Goals:**
- Claude can open Canary, act in its window and see the result without the user clicking.
- Nothing in the app, its bundle or its test suites changes.

**Non-Goals:**
- A test framework, assertions or reports: the driver acts and prints; Claude judges.
- Driving Canary while `tauri:dev` also runs it.

## Decisions

**Node with WebdriverIO's standalone API.** The repo already has Node and `npm.cmd`; WebdriverIO
is what Tauri's WebDriver guide uses, runs on Windows without system prerequisites, and its
standalone `remote()`/`attach()` API drives a session without a test runner. It is a dev
dependency only.
*Alternative:* `selenium-webdriver` (works too, but Tauri documents WebdriverIO); Python in the
sidecar's environment (would mix a developer tool into the shipped runtime).

**One CLI, `scripts/app-driver/drive.mjs`, with an `npm.cmd run drive -- <command>` script.**
Commands: `setup`, `start`, `click <text>`, `type <label> <text>`, `read`, `screenshot`,
`flow test-model`, `stop`. Each prints one plain result line (and a path for screenshots), so
Claude reads it from the terminal.

**Setup downloads the driver with Node's `fetch` and unpacks it with PowerShell's
`Expand-Archive`**, so it needs no unzip package. `setup` reads the WebView2 version from the
registry (`EdgeUpdate\Clients\{F3017226-…}`, machine then user), downloads
`edgedriver_win64.zip` for that version from `msedgedriver.microsoft.com` and unpacks it into
`.tools/msedgedriver/<version>/`. `start` uses the folder for the installed version.

**Start refuses anything but Canary's debug build.** Before launching, `start` reads the
executable's product name from its Windows version resource and refuses unless it is
"Mini-Me Canary", so a `cargo build` with the base config can never open Mini-Me's own data.
The `tauri:dev` build carries that name (checked: ProductName and FileDescription are both
"Mini-Me Canary").
It also checks that Vite answers on port 1420 and that `tauri-driver` and the driver exist.

**Elements are found by what the user sees.** `click` and `type` look for an element whose
accessible name or visible text equals the given text, preferring buttons, links, tabs and
fields, and fail naming the text when none or several match. No test IDs are added to the app.

**The skill asks before the first run on a machine.** `.claude/skills/drive-mini-me/SKILL.md`
explains setup, the session, the commands and the flow, and tells Claude to ask the user before
running `setup` (a download), before the first `start` on a machine (antivirus), and before a flow
that calls a paid model.

## Risks / Trade-offs

- [WebView2 updates itself and the driver stops matching] → `start` names the mismatch and says
  to run `setup` again.
- [Antivirus blocks `tauri-driver` or the driver] → found on the first run; the skill tells
  Claude to stop and ask rather than retry.
- [Text-based lookup breaks when wording changes] → acceptable for hand-run checks; a command
  that finds nothing says so instead of clicking something else.
- [Two Canary instances share Canary's data] → `start` refuses while another `mini-me.exe` from
  this checkout runs, and says to stop `tauri:dev` and run `npm.cmd run dev` instead.

**A kept session.** `start` leaves `tauri-driver` running in the background and saves the
WebDriver session's ID and the processes it started to `.tools/app-driver/session.json`; each
later command attaches to the session with WebdriverIO's `attach()`, and `stop` ends the session,
kills those processes and deletes the file. Claude can look, decide and act step by step, and a
loaded model stays loaded between steps.
*Alternative:* one run per flow, which opens the app, acts and closes it (no leftover processes,
but every check pays the app's start-up again and nothing can react mid-flow).

**`tauri-driver` lives in `.tools/`.** It is installed with
`cargo install tauri-driver --locked --root .tools`, so `start` knows its path and deleting the
gitignored folder removes it.
*Alternative:* the default `~/.cargo/bin` (on every project's PATH, outside this repo's control).
