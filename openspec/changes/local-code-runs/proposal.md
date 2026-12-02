# Proposal

## Why

The most complex data Traits are to be replaced by Traits that write and run Python for each
request, as Mini-Me v1 did (#96). A sandbox was planned first (Pyodide, parked on
`feat/code-sandbox`), but it was too limiting for now: slow to load, a fixed and older package
set, and a heavy bundle. This change runs the code on the user's computer instead, with the
Python the app already ships, limited and approved but not sandboxed, behind a contract that a
sandboxed backend can serve later.

## What Changes

- **One contract for a code run, owned by the Rust core**: run this Python code on these files,
  within these limits; return what it printed, its error and the files it saved. Its first
  backend runs on the device; a sandboxed backend (Pyodide, a native OS sandbox) can replace it
  later without changing its callers.
- **Each run is a fresh process of the bundled Python**, started by the core, never by the
  sidecar. It gets an emptied environment (no secrets, no API keys) and its own folder,
  `sandboxes/<run-id>/` inside the Project, holding the code, copies of its input files and the
  files it saves. The folders are kept.
- **A guard inside Python** refuses network access, starting other programs, writing files
  outside the run's folder, and reading files in the user's home folder or the Mini-Me Data
  folder outside the run's folder and the Python install. It stops careless code, not hostile code; it is not a security boundary, and the
  plan says so.
- **Files in, files out.** The code works on copies; files it saves become new Assets of the
  reply. No existing Asset is changed or deleted.
- **Limits**: run time, the size of the code and of the files given, the number and size of
  saved files, and the output shown to the model and in the reply.
- **A code adapter.** A Trait using it has its AI model write Python for the Trait's task, runs
  it, reads the result, and may run fixed code again, up to three runs per Step, before writing
  its answer.
- **Approval.** A setting chooses between asking before every run (the default) and running
  automatically. The reply always shows the code and its output.
- **A test Mini-Me with one code Trait**, behind a new feature flag.
- The link protocol gains the request a code Trait uses to ask the core for a run.
- `openspec/config.yaml` moves Python code execution out of "Not in scope yet" and records that
  model-written code runs only through the core's code-run contract, on the device and
  unsandboxed for now.

## Capabilities

### New Capabilities

- `code-runs`: running Python code an AI model wrote: the contract, the run's process and
  folder, what the guard refuses, files in and out, limits, and failure.
- `code-traits`: Traits whose adapter writes and runs code: the run loop, approval, and what the
  user and the model see.

### Modified Capabilities

- `trait-execution`: the request for a code run, pausing and resuming inside a Step, and the link
  protocol version.
- `interactive-components`: the component kinds that show a code run and its output, which only
  the core adds.
- `feature-flags`: the release carries the new flag.
- `mini-mes`: the test Mini-Me among the predefined Mini-Mes, behind the new flag.

## Out of scope

- A sandbox of any kind: Pyodide, native OS sandboxes, Microsoft's MXC or a hosted backend. They
  come later behind the same contract; a hosted one would send Project files to an outside
  service and need the user's confirmation first.
- Converting the data Traits (Exploratory Data Analysis, Diagnostic Analytics and their eight
  Traits) to code Traits, and their Workflow conditions.
- A shared package of tested analysis helpers for code Traits.
- R.
- Code Traits made by users in the Trait editor.
- Installing packages at run time.
- Code that keeps state between runs: each run is a fresh process in a fresh folder.
- Cleaning up old run folders.
- Reusing an identical file instead of importing a second copy (a separate change).

## Impact

- **Rust core:** the contract and its on-device backend (folder, process, environment, limits,
  stop), the `code.run` request, the approval wait and setting, the two component kinds.
- **Runner script:** a small Python file the core starts for each run, which installs the guard
  and runs the code. It ships with the app next to the bundled Python; the sidecar never
  imports it.
- **Sidecar:** the code adapter, sharing the prompt adapter's tool loop.
- **UI:** the two component renderers and the approval setting.
- **Library:** the test Mini-Me and its Trait in `builtin.json`, and the new flag in
  `features.rs`.
- **No new dependency:** the bundled Python and its packages (pandas, numpy, scipy,
  scikit-learn, statsmodels, openpyxl) are already shipped for the sidecar, on Windows, macOS
  and Linux, with no system prerequisite.
- **No new external service, credential or cost.** A run costs only the model calls the reply
  already makes.
- **Security:** the first time the app runs code a model wrote, on the user's computer, without
  a sandbox. Approval, the emptied environment, the separate process and the guard are the
  limits; the guard gets Safety tests and a careful review, and its limits are stated plainly.
- **Disk:** run folders, with copies of their inputs, stay in the Project until it is deleted.
