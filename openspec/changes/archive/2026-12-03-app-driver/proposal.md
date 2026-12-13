# Proposal

## Why

Checking a change in the running app means a developer clicking through it: Claude can write the
code but cannot press "Test model" or read the popover, so every check waits on a person and
their description of what they saw. A driver that opens Mini-Me Canary and clicks, types and reads
in its window lets Claude check a change itself and show a screenshot of the result.

## What Changes

- **A developer-only app driver** in `scripts/app-driver/`, for Windows: it opens the debug build
  of Mini-Me Canary through `tauri-driver` and Edge's WebDriver (`msedgedriver`), and drives its
  window with WebdriverIO.
- **A setup script** that reads the installed WebView2 version and downloads the matching
  `msedgedriver` from Microsoft into a gitignored folder, again whenever WebView2 updates.
- **General commands** that act on one open session: start it, click an element by its visible
  text or accessible name, type into a field by its label, read the window's text, take a
  screenshot, and end it.
- **One example flow**: open Settings → Models & keys, press "Test model" and report what the
  popover says.
- **A project skill**, `.claude/skills/drive-mini-me/`, telling Claude how to set up, start, use
  and stop the driver, and when to ask the user first.
- **Docs**: `docs/development.md` gains how to install and run the driver.

## Capabilities

### New Capabilities

- `app-driver`: developer-run automation of the Mini-Me Canary window: its setup, its session
  and commands, the example flow, and what keeps it out of the app, the test suites and CI.

### Modified Capabilities

(None.)

## Out of scope

- macOS (`tauri-driver` does not support it) and Linux (needs WebKitWebDriver); Windows only.
- Release builds and the installed Mini-Me: the driver opens only the debug Canary build, with
  Canary's own data, settings and keychain entries.
- End-to-end tests in CI or in `npm.cmd test`; flows are run by hand.
- Any change to the app's code, such as test IDs; elements are found by what the user sees.
- Flows other than "Test model".

## Impact

- **New folder `scripts/app-driver/`** and the skill `.claude/skills/drive-mini-me/`.
- **Dependencies:** `webdriverio`, a new dev dependency installed with `npm.cmd`; `tauri-driver`,
  installed once with `cargo install`; `msedgedriver`, downloaded by the setup script. None ship
  with the app.
- **New external service:** the setup script downloads from `msedgedriver.microsoft.com`.
- **Cost:** a flow that uses an AI model, such as "Test model", calls the provider saved in
  Canary's Settings with that key, as clicking it by hand would.
- **`.gitignore`:** the driver's download and screenshot folders.
