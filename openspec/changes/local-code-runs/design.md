# Design

## Context

See proposal.md for why. What this builds on:

- **Trait calls ask the core through `core.request`.** `Runs::answer` in
  `src-tauri/src/sidecar/runs/requests.rs` dispatches each method; a request is answered on its
  own thread, so one may block without holding up the link. `asset.write` saves through
  `conversations::attach_generated`, which stores each file under its own Asset ID inside the
  Project and rejects names with paths.
- **Approvals are Workflow Steps.** At one, the sidecar sends `run.paused` with the run's state
  (the Workflow graph interrupts), the core saves the run and adds an `approval` component, and
  the answer resumes it with `run.start` and `resume`.
- **The prompt adapter** (`sidecar/src/mini_me_sidecar/adapters/prompt.py`) runs a tool loop:
  it offers its model tools through function calling, runs the calls and feeds the results back
  until the model answers.
- **The core already starts the bundled Python.** `Launch` in `src-tauri/src/sidecar.rs` starts
  the sidecar with `uv run --project sidecar python -I` in development and with
  `resources/sidecar/python/…/python3 -I` plus `launch.py`, which puts `packages/` on
  `sys.path`, in a release. The bundle (`sidecar/scripts/bundle.py`) holds a standalone CPython
  3.14 with pandas, numpy, scipy, scikit-learn, statsmodels and openpyxl.
- **Project folders** are `<Mini-Me Data>/<project-id>/` with `project.sqlite` and
  `assets/<asset-id>/<name>`; every path goes through `ProjectPaths::resolve`. Nothing in the
  app lists a Project folder's contents: files are listed from `project.sqlite`, and the
  Projects list reads only one level of the Mini-Me Data folder, so a `sandboxes/` folder is
  never picked up as anything.
- **Feature flags** can hide built-in Mini-Mes and Traits (`features.rs`, `library.rs`).
- **Settings** persist in `settings.json` (`src-tauri/src/accounts/settings.rs`) and show in
  `src/components/settings/GeneralPage.tsx`.
- **The parked sandbox plan** (`openspec/changes/code-sandbox/` on `feat/code-sandbox`) holds
  the contract, adapter, approval and component design this change reuses, and the Pyodide
  backend it does not.
- **Mini-Me v1** ran model-written commands on the user's machine with no sandbox, asked before
  every command, and cut long output to its start and end (32,000 bytes).

## Goals / Non-Goals

**Goals:**
- Model-written Python runs on Windows, macOS and Linux with the Python the app already ships,
  with the same packages and versions as the sidecar.
- The Rust core keeps owning every Asset read and write; a run touches only its own folder.
- One contract, so a sandboxed backend can replace this one later without changing its callers.
- What the guard does and does not protect is stated plainly in the code.

**Non-Goals:**
- Isolation. The guard limits careless code; approval is the safety line.
- Making runs fast beyond starting a process; no warm interpreter is kept between runs.

## Decisions

### Settled with the user

1. **Code runs on the device, not in a sandbox, for now.** The Pyodide plan is parked on
   `feat/code-sandbox` as the basis for a later sandboxed backend behind the same contract.
2. **A fresh process per run, started by the Rust core.** Not inside the sidecar: code would
   share the process that requests secrets and serves the link, and a crash or hang would take
   it down.
3. **Limits:** separate process, emptied environment, the run's own folder, a time-out, and a
   guard inside Python built on audit hooks. The guard stops careless code, not hostile code.
4. **Approval:** "Ask before each run" (default) or "Run automatically".
5. **Each run's folder is `<project>/sandboxes/<run-id>/`**, one per run, kept after the run;
   removed only with the Project.
6. **Inputs are copied** into the run's folder, whatever their size; no links to the Asset
   files.
7. Reused from the parked plan: one contract; a `code` adapter offering its model one private
   run-Python tool and nothing else; a test Mini-Me with one code Trait behind a feature flag;
   asking pauses the run as an approval Step does, the answer resuming it inside the same Step;
   up to three runs per Step; Python only, nothing installed at run time.

### Approach

8. **Who owns what.**
   - **Sidecar:** the `code` adapter. It builds the model's material and runs the tool loop with
     the prompt adapter's code (shared, not copied), offering only run Python, which sends
     `code.run` and returns the result to the model, up to three times. On `needs_approval` it
     pauses the run.
   - **Rust core:** the `code.run` request (checks, approval, components, saving outputs), the
     paused run and its resume, the contract and its on-device backend (folder, process, job
     queue, limits, stop), and the approval setting.
   - **Runner script:** a short Python file the core starts for each run. It installs the guard,
     then runs `run.py` and writes the result. It holds nothing between runs.
   - **UI:** the `code-run` and `code-output` renderers and the approval setting.

9. **The contract.** A Rust trait in a new `src-tauri/src/code_runs/` module:
   `run(job, stop) -> Result<Outcome, RunError>`, where a job is code, input files (name and
   bytes) and limits, and an outcome is printed text, error and saved files. The on-device
   backend implements it; nothing outside the module knows how a run is carried out.

10. **A run, step by step** (on-device backend):
    1. create `sandboxes/<run-id>/` through `ProjectPaths::resolve`, with `input/` and
       `output/`; write `run.py` and the input copies;
    2. start the bundled Python (`Launch`'s interpreter, `-I -X utf8`) on the runner script,
       with that folder as its working folder, an emptied environment (`env_clear`, then only
       what the OS needs to start Python, such as `SYSTEMROOT` on Windows, and `HOME`, `TMP`,
       `TEMP` and `TMPDIR` pointing into the folder, and `LOKY_MAX_CPU_COUNT=1` so joblib does not
       start a program to count CPU cores), stdin closed, and no console window on
       Windows;
    3. the runner puts the bundled `packages/` on `sys.path`, installs the guard, runs `run.py`
       with its printed text captured, and writes the result (printed text, error and
       traceback) as JSON to a file in the folder;
    4. the core waits for the process, killing it on time-out or stop, then reads the result and
       the files at the top of `output/`.

11. **The guard.** A `sys.addaudithook` hook installed before the code runs, refusing with
    `PermissionError`:
    - `socket.connect`, `socket.bind`, `socket.getaddrinfo` and `socket.sendto`;
    - `subprocess.Popen`, `os.system`, `os.exec*`, `os.spawn*`, `os.posix_spawn`, `os.fork`
      and `os.startfile`;
    - `open` and the file events (`os.remove`, `os.rename`, `os.mkdir`, `os.listdir`,
      `os.scandir`, `shutil.*` and the like): writes to any path that does not resolve inside the
      run's folder, and reads under the user's home folder or the Mini-Me Data folder outside
      the run's folder and the bundled Python and its packages.

    `ctypes` is not refused: importing scipy calls `ctypes.cast` and importing scikit-learn
    loads libc through threadpoolctl. Reads outside the home and Mini-Me Data folders are
    allowed: openpyxl reads the system's MIME types on import, and joblib and timezones read
    system files.

    Audit hooks cannot be removed from Python once installed, but code can still get around
    them, for example through a native extension it can already import. That is why the
    guard is a limit and not a boundary, and why approval stays the default.

12. **Where the runner lives.** The runner is not part of the sidecar: the sidecar never imports
    it, and it never imports the sidecar. It lives in `src-tauri/runner/run_code.py`, is shipped
    as a Tauri resource next to the bundled Python, and is run by the development `uv`
    environment in `tauri dev`.

13. **The `code.run` request**, in order:
    1. refuse unless the call's adapter is `code`;
    2. check the code size and that every input is an Asset the message references or an
       earlier Step of the same run attached to the reply, and their total size;
    3. when the setting asks and the reply has no approved `code-run` component for this exact
       code, answer `needs_approval`; otherwise use the approved component, or add one marked
       automatic;
    4. read the inputs through the confinement check and queue the job;
    5. save each output through `attach_generated`, applying the file limits;
    6. add the `code-output` component and answer the request.

14. **Pausing inside a Step.** On `needs_approval`, the Step saves the adapter's conversation so
    far (the model's messages, tool calls and results) into the Workflow state *before* the graph
    interrupts, so resuming continues from that point without repeating model calls. The core
    handles `run.paused` with `code` like an approval: it saves the run, adds the `code-run`
    component, and on its answer sends `run.start` with `resume { approved }` for that Step. On
    resume after Run, the adapter sends the approved code again and the core runs it; after Don't
    run, the tool call returns "The user declined to run this code."

15. **Protocol.** `code.run` is a new request method; `run.paused` gains `code` and `resume`'s
    `approved` carries a code run's answer. Both are added to
    `src-tauri/fixtures/sidecar-frames.json`, and the link protocol version rises to 23. No new
    event type: the components use `component.added` and `component.answered`.

16. **Configuration.** `openspec/config.yaml`: "Not in scope yet" swaps code execution for "an
    OS-level sandbox for code runs, and R code execution"; an architecture invariant records that
    model-written code runs only through the core's code-run contract, in a process the core
    starts, on the device and unsandboxed for now.

### Drafted, to confirm

Choices made while writing the specs; each changes only a value or a small behaviour:

17. **Names:** flag `code-runs` ("Code Runs"), Mini-Me Coder (group Data), Trait *Run Python*,
    capability `code-runs`, error code `runner_unavailable` when Python cannot start.
18. **Limits:** code 64 KiB; inputs 200 MiB in total; 120 seconds per run; 20 saved files of at
    most 32 MiB each (the save-a-file limit); output to the model 32,000 characters (v1's value);
    output in the component 20,000 characters.
19. **The guard also refuses reading** in the home and Mini-Me Data folders outside the run's
    folder and the Python install, not only writing.
20. **No memory limit.** There is no cross-platform way to cap a process's memory without more
    machinery (Job Objects on Windows, `setrlimit` that macOS does not enforce). A run that runs
    out of memory slows the computer and is then ended by the OS; the app keeps working because
    the run is a separate process.
21. **Two component kinds**, `code-run` and `code-output`: events are immutable, so the output
    cannot be written into the `code-run` component later.
22. **One job at a time.**
23. **Progress text:** "Waiting for you to approve the code" and "Running code".

## Risks / Trade-offs

- **[No isolation]** Code the user approves, or any code under "Run automatically", can get past
  the guard and act as the user. → Ask is the default; the reply always shows the code; a sandboxed backend comes later
  behind the same contract.
- **[The guard has gaps]** An audit hook sees only what Python reports: a native extension's own
  file or network calls are not seen. → Stated in the design and the runner; Safety tests cover
  the events it does see; the packages shipped are the sidecar's, none of which offer a shell.
- **[Keychain access]** A process of the same user may be able to read the app's keychain items
  through OS tools. → The guard refuses starting programs and reading the home folder; `ctypes` stays
  open, so full protection needs a sandbox.
- **[Parallel work in packages]** Code that asks scikit-learn or joblib for several processes
  (`n_jobs=-1`) fails, because the guard refuses starting processes. → The code adapter's
  instructions tell the model to keep `n_jobs=1`; the model sees the error and can retry.
- **[Killing a run on Windows]** Ending a process does not end processes it started. → The guard
  refuses starting processes, so a run has only one; a Job Object is added only if the in-app
  checks show leftovers.
- **[Kept folders grow]** Every run's inputs are copied and kept. → Accepted; removed with the
  Project; a clean-up can come later.
- **[Pausing inside a Step]** If the adapter's conversation is not saved before the interrupt,
  resuming repeats model calls, which costs money and can change the code. → Saved into the
  Workflow state first; the in-app check approves a run after a restart and watches that no
  earlier model call repeats.
- **[Development runs]** In `tauri dev` the runner runs in the `uv` environment, whose Python
  path differs from a release's. → The guard reads the install and packages paths from
  `sys.prefix` and `sys.path` at start, not from fixed paths; one in-app check runs on a release
  build.
- **[Testing on every OS]** Windows and Linux checks need machines with them. → The in-app checks
  list what to try on each.

## Open Questions

None that change what gets built. The drafted values above stay open until the user confirms
them.
