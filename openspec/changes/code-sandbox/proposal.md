# Proposal

## Why

The most complex data Traits are to be replaced by Traits that write and run Python for each
request, as Mini-Me v1 did (#96). v1 ran that code on the user's computer with no sandbox and
asked before every command. This change builds the piece v1 never had: a sandbox that keeps
model-written code away from the network and from every file it was not given, on Windows,
macOS and Linux, plus a code adapter and a test Mini-Me to exercise it. Converting the data
Traits is a later change.

## What Changes

- **A code sandbox owned by the Rust core**, behind one contract: run this Python code on these
  files, within these limits; return what it printed, its error and the files it saved. The
  first backend runs locally; the contract is shaped so a hosted backend can be added later
  without changing its callers.
- **The local backend is Pyodide** (Python compiled to WebAssembly) in a hidden app window, the
  code running in a Web Worker. A strict content security policy blocks the network, and the
  window may call only the commands that hand it a job and take back the result. It ships a
  fixed set of packages: pandas, numpy, scipy, scikit-learn, statsmodels and openpyxl. Nothing
  is installed at run time.
- **Files in, files out.** The code gets copies of the files it was given. Files it saves
  become new Assets of the reply, written by the core under Project-folder confinement; no
  existing file is changed or deleted.
- **Limits**: run time, the size of the files given, and the size of the output and of each
  saved file. Running out of memory fails the run without crashing the app.
- **A code adapter.** A Trait using it has its AI model write Python for the Trait's task, runs
  it in the sandbox, reads the result, and may run fixed code again, up to three runs per Step,
  before writing its answer.
- **Approval.** A setting chooses between asking before every run (the default) and running
  automatically. The reply always shows the code and its output.
- **A test Mini-Me with one code Trait**, behind a new feature flag, to try the sandbox in the
  app.
- The link protocol gains the request a code Trait uses to ask the core for a run.
- `openspec/config.yaml` moves Python code execution out of "Not in scope yet" and records that
  model-written code runs only in the core-owned sandbox.

## Capabilities

### New Capabilities

- `code-sandbox`: running Python code in isolation: the contract, what the code can and cannot
  reach, files in and out, limits, and failure.
- `code-traits`: Traits whose adapter writes and runs code: the run loop, approval, and what
  the user and the model see.

### Modified Capabilities

- `trait-execution`: the request for a code run, and the link protocol version.
- `interactive-components`: the component kinds that show a code run and its output, which only
  the core adds.
- `feature-flags`: the release carries the new flag.
- `mini-mes`: the test Mini-Me among the predefined Mini-Mes, behind the new flag.

## Out of scope

- Converting the data Traits (Exploratory Data Analysis, Diagnostic Analytics and their eight
  Traits) to code Traits, and their Workflow conditions.
- A shared package of tested analysis helpers for code Traits.
- A hosted sandbox backend. When it comes, it sends Project files to an outside service and may
  cost money, so it will need the user's confirmation first.
- A native sandbox around the sidecar's own Python (for example Microsoft's MXC), until it
  covers the Windows versions CIP uses and its telemetry is cleared.
- R.
- Code Traits made by users in the Trait editor.
- Packages beyond the fixed set, or installing packages at run time.
- Code that keeps state between runs: each run starts a fresh interpreter.

## Impact

- **Rust core:** the sandbox contract and its local backend (the hidden window, the job queue,
  limits, saving output files); the code-run request; the approval wait and setting; the two
  component kinds; restricting app commands per window, which touches the capability files and
  the build script.
- **UI:** the sandbox window's page and worker (a second Vite entry), the two component
  renderers, and the approval setting.
- **Sidecar:** the code adapter.
- **Library:** the test Mini-Me and its Trait in `builtin.json`, and the new flag in
  `features.rs`.
- **New dependency:** Pyodide and the wheels of the six packages, shipped with the app (an
  estimated 40–70 MB, measured in the first task). It runs in WebView2, WebKit and WebKitGTK
  with no system-level prerequisite.
- **No new external service, credential or cost.** A run costs only the model calls the reply
  already makes.
- **Security:** the first time the app runs code a model wrote. The sandbox window's content
  security policy and capability are the boundary; they get a Safety test and a careful review.
