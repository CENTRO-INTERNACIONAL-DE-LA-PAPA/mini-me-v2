# Tasks

## 1. Setup

- [x] 1.1 Add `.tools/` to `.gitignore`, `webdriverio` as a dev dependency (installed by the user
  with `npm.cmd install -D webdriverio`) and a `drive` script running
  `node scripts/app-driver/drive.mjs`; verify `npm.cmd run drive` prints the list of commands.
- [x] 1.2 Add the `setup` command: read the WebView2 version, download and unpack the matching
  `msedgedriver` into `.tools/msedgedriver/<version>/` unless it is there, and print the version;
  verify a first run downloads 158.0.4370.45 and a second run downloads nothing.
- [x] 1.3 Document installing `tauri-driver` into `.tools/` and running `setup` in
  `docs/development.md`; verify the user installs it by following the text as written.

## 2. Session

- [x] 2.1 Add `start`: check the executable's product name is "Mini-Me Canary", Vite answers on
  port 1420, no other `mini-me.exe` from this checkout runs, and `tauri-driver` and the driver
  exist, each failing with a message that says what to do; then launch through `tauri-driver`
  and save the session to `.tools/app-driver/session.json`; verify by the user with `npm.cmd run
  dev` running: a Canary window opens, and with Vite stopped, start refuses and says to run it.
- [x] 2.2 Add `stop`: end the session, kill the processes `start` recorded and delete the session
  file, or say there was nothing to stop; verify no `mini-me.exe`, sidecar, `tauri-driver` or
  `msedgedriver` process is left.

## 3. Commands

- [x] 3.1 Add `click`, `type`, `read` and `screenshot`, attaching to the saved session and
  finding elements by accessible name or visible text, failing with the text looked for when none
  or several match; verify in a session: click "Settings", click "Models & keys", read shows the
  page, screenshot prints a PNG's path, and click "Nothing here" fails naming it.

## 4. Flow and skill

- [x] 4.1 Add `flow test-model`: open Settings → Models & keys, press "Test model", wait until
  the popover stops saying it is testing (up to the Custom wait for a Custom provider), and print
  its final text and a screenshot's path; verify with Canary set to Anthropic `claude-haiku-5-5`
  and to Custom on kiwanda.
- [x] 4.2 Write `.claude/skills/drive-mini-me/SKILL.md`: setup, start, commands, the flow, stop,
  and when to ask the user first (download, first start on a machine, flows that call a paid
  model); add the driver to `docs/development.md`; verify Claude follows the skill to check
  "Test model" end to end.

## Workflow follow-up

- No CHANGELOG line: users of the app see nothing new.
- Archive the change (`/openspec-archive-change`), syncing the `app-driver` spec.
- Ask the user, then open the pull request from `test/tauri-driver` into `dev`.
