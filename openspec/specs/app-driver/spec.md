# app-driver Specification

## Purpose

Lets a developer, or Claude working for one, open Mini-Me Canary's debug build on Windows and
click, type, read and take screenshots in its window, to check a change in the running app.

## Requirements

### Requirement: Matching Edge driver
The setup command SHALL read the installed WebView2 Runtime version and, unless that version's
`msedgedriver` is already in the driver folder, download it from Microsoft into that folder, which
git ignores. It SHALL print the version it uses, and fail with a message that says what to do when
WebView2 is not installed or the download fails.

#### Scenario: First setup
- **WHEN** WebView2 158.0.4370.45 is installed and the driver folder is empty
- **THEN** setup downloads `msedgedriver` 158.0.4370.45 into the driver folder and prints that
  version

#### Scenario: Already set up
- **WHEN** the driver folder already holds the driver for the installed WebView2 version
- **THEN** setup downloads nothing

#### Scenario: WebView2 updated
- **WHEN** WebView2 has updated to a version the driver folder does not hold
- **THEN** setup downloads the driver for the new version

### Requirement: Starting a session
The start command SHALL open the debug build of Mini-Me Canary through `tauri-driver` and keep
the session open for later commands until the stop command ends it. It SHALL refuse to start,
with a message naming what is missing, when `tauri-driver`, the matching `msedgedriver`, the debug
build or the UI's development server is not available.

#### Scenario: Ready to start
- **WHEN** everything the driver needs is available and start runs
- **THEN** a Mini-Me Canary window opens and start prints that the session is ready

#### Scenario: UI server not running
- **WHEN** nothing listens on the UI's development address and start runs
- **THEN** no window opens, and the message says to start the UI's development server

#### Scenario: No debug build
- **WHEN** the debug build does not exist and start runs
- **THEN** no window opens, and the message says how to build it

### Requirement: Acting in the window
While a session is open, commands SHALL click an element by its visible text or accessible name,
type into a field by its label, read the window's visible text, and save a screenshot to a
gitignored folder, printing the screenshot's path. A command whose element is not found SHALL fail
and say which text it looked for, without changing anything in the window.

#### Scenario: Clicking by accessible name
- **WHEN** Settings is open on Models & keys and the click command is given "Test model"
- **THEN** the "Test model" button is pressed

#### Scenario: Nothing matches
- **WHEN** the click command is given text that no element in the window shows or is named
- **THEN** the command fails and its message names that text

#### Scenario: Screenshot
- **WHEN** the screenshot command runs
- **THEN** a PNG of the window is saved in the screenshot folder and its path is printed

### Requirement: Ending a session
The stop command SHALL close the Mini-Me Canary window it opened, its sidecar and the driver
processes, and SHALL report that there was nothing to stop when no session is open.

#### Scenario: Stopping
- **WHEN** a session is open and stop runs
- **THEN** the window, its sidecar, `tauri-driver` and `msedgedriver` are no longer running

### Requirement: Testing the model flow
The "Test model" flow SHALL open Settings → Models & keys, press "Test model", wait until the
popover no longer says it is testing, up to the longest wait Mini-Me allows for a model test,
and print the popover's final text and a screenshot's path.

#### Scenario: A model that works
- **WHEN** Canary's saved model works and the flow runs
- **THEN** it prints "This model works with Mini-Me." and a screenshot's path

#### Scenario: A model that fails
- **WHEN** Canary's saved key is rejected and the flow runs
- **THEN** it prints the popover's error message and a screenshot's path

### Requirement: The driver stays out of the app
The driver SHALL change nothing in the app's code, run only when a developer starts it, and never
run in CI, `npm.cmd test`, `cargo test` or `uv run pytest`. It SHALL open only Mini-Me Canary, so
it uses Canary's data, settings and keychain entries and never Mini-Me's.

#### Scenario: Test suites
- **WHEN** a developer runs `npm.cmd test`
- **THEN** no driver code runs and no window opens

#### Scenario: Which app opens
- **WHEN** both Mini-Me and Mini-Me Canary are installed and start runs
- **THEN** the window that opens is Mini-Me Canary's debug build
