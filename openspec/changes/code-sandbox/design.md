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
- **The prompt adapter** runs a tool loop: it offers its model tools through function calling,
  runs the calls and feeds the results back until the model answers.
- **One window.** The app creates `main` from config in `lib.rs`. `capabilities/default.json`
  grants it `core:default`, `opener:default` and `notification:default`; app commands are not
  restricted per window, and the app's CSP is `null`.
- **Feature flags** can hide built-in Mini-Mes and Traits (`features.rs`, `library.rs`).
- **Mini-Me v1** ran model-written shell commands on the user's machine with no sandbox, asked
  before every command, and cut long output to its start and end (32,000 bytes).

## Goals / Non-Goals

**Goals:**
- Model-written code runs only in a sandbox whose boundary is a few reviewable lines: a content
  security policy and a capability.
- The Rust core keeps owning every file read and write; the sandbox never touches the disk.
- The sandbox is one contract, so a hosted or native backend can replace the local one later.

**Non-Goals:**
- Converting the data Traits, a helper package, R, or user-made code Traits.
- Making runs fast: isolation first; load time is measured, not optimized.

## Decisions

### Settled with the user

1. **Pyodide** (Python compiled to WebAssembly), not a native OS sandbox around the sidecar's
   Python. The native options need admin rights or system packages on Windows or Linux, or
   recent Windows 11 builds (Microsoft's MXC). MXC stays a candidate backend for later.
2. **A hidden app window owned by the core** hosts the sandbox, not the sidecar (code escaping
   there would reach the process that requests secrets) and not a new Deno or Node process
   (about 100 MB more installer for little gain).
3. **One contract** that a hosted backend could serve later. Only the Rust contract exists now;
   the setting that picks a backend comes with the second backend.
4. **Code runs through a `code` adapter that offers its model one private tool, run Python**,
   through function calling, reusing the prompt adapter's tool loop. No other adapter offers it,
   and the code adapter offers no other tool, so each code Trait keeps one job.
5. **A test Mini-Me with one code Trait, behind a feature flag.**
6. **Approval: ask before each run (default) or run automatically**, one row in Settings →
   General. Damage is made impossible rather than detected: inputs are copies, outputs are new
   Assets, there is no network.
7. **Asking pauses the run as an approval Step does**: the sidecar is freed, a waiting approval
   survives a restart, and the answer resumes the run inside the same Step.
8. **Up to three runs per Step.**
9. **Python only, one fixed package set**, nothing installed at run time.
10. **Decided in the first task:** how the CSP reaches the sandbox page and its worker: a
    `<meta>` policy on `sandbox.html`, and a worker started from a `blob:` script that imports
    the worker module, since a `blob:` worker takes its page's policy and a worker loaded from a
    URL takes none (checked on macOS; Windows and Linux in the in-app checks). The policy is
    `default-src 'none'; script-src 'self' 'unsafe-eval' 'wasm-unsafe-eval'; worker-src blob:;
    connect-src 'self'`: Pyodide evaluates the JavaScript that compiled packages carry, and
    fetches its bundled files from the app's own origin, which holds only the app's static
    files. `ipc:` is not allowed, so Tauri's IPC falls back to `postMessage`, which the worker
    cannot reach. And the Pyodide release: 314.0.8 (Python 3.14), the
    newest stable one, shipping pandas 3.0.2, numpy 2.4.6, scipy 1.18.0, scikit-learn 1.8.0 and
    statsmodels 0.14.6. It does not ship openpyxl, so openpyxl 3.1.5 and et_xmlfile 2.0.0 are
    added as wheels from PyPI.

### Approach

11. **Who owns what.**
    - **Sidecar:** the `code` adapter. It builds the model's material and runs the tool loop with
      the prompt adapter's code (shared, not copied), offering only run Python, which sends
      `code.run` and returns the result to the model, up to three times. On `needs_approval` it
      pauses the run.
    - **Rust core:** the `code.run` request (checks, approval, components, saving outputs), the
      paused run and its resume, the sandbox contract and its local backend (job queue, limits,
      stop), and the approval setting.
    - **UI, sandbox window:** a page and a Web Worker that run one job and report back. They hold
      nothing between jobs.
    - **UI, main window:** the `code-run` and `code-output` renderers and the approval setting.

12. **The contract.** A Rust trait in a new `src-tauri/src/sandbox/` module:
    `run(job, stop) -> Result<Outcome, SandboxError>`, where a job is code, input files (name and
    bytes) and limits, and an outcome is printed text, error and saved files. The local backend
    implements it. Nothing outside the module knows Pyodide exists.

13. **The sandbox window.** A second webview, label `sandbox`, created hidden on the first job
    and kept for the app's life, with background throttling disabled: WebKit otherwise suspends
    a hidden window's page within seconds (Tauri's setting covers macOS 14 and later only). It loads `sandbox.html`, a second Vite entry, under a content
    security policy that allows its own scripts and WebAssembly and no network
    (`connect-src 'none'`), plus only what Pyodide needs to load its bundled files.

14. **Python runs in a Web Worker, never in the page.** Pyodide's `js` module then reaches only
    the worker's globals: no DOM and no Tauri IPC, which lives on the page. The worker's only way
    out is `postMessage` to the page, whose script accepts only a result. A fresh worker per job,
    terminated after it, gives a fresh interpreter, a clean stop on time-out or cancel, and
    recovery from running out of memory.

15. **Restricting app commands per window.** Tauri allows every app command to every window
    unless the app declares them. `build.rs` declares them (`AppManifest::commands`);
    `default.json` grants all existing commands to `main`, generated from the `invoke_handler`
    list, and `capabilities/sandbox.json` grants the sandbox window only:
    - `sandbox_job()`: waits for and returns the next job `{ job_id, code, inputs: [name] }`;
    - `sandbox_input(job_id, index)`: one input's bytes as a raw response, not JSON;
    - `sandbox_result(job_id, outcome)`: printed text, error and saved files.
    Each checks that the calling window is `sandbox` and that `job_id` is the current job.

16. **The `code.run` request**, in order:
    1. refuse unless the call's adapter is `code`;
    2. check the code size and that every input is an Asset the message references or an
       earlier Step of the same run attached to the reply, and their total size;
    3. when the setting asks and the reply has no approved `code-run` component for this exact
       code, answer `needs_approval`; otherwise use the approved component, or add one marked
       automatic;
    4. read the inputs through the confinement check and queue the job;
    5. save each output through `attach_generated`, applying the file limits;
    6. add the `code-output` component and answer the request.

17. **Pausing inside a Step.** On `needs_approval`, the Step saves the adapter's conversation so
    far (the model's messages, tool calls and results) into the Workflow state *before* the graph
    interrupts, so resuming continues from that point without repeating model calls. The core
    handles `run.paused` with `code` like an approval: it saves the run, adds the `code-run`
    component, and on its answer sends `run.start` with `resume { approved }` for that Step. On
    resume after Run, the adapter sends the approved code again and the core runs it; after Don't
    run, the tool call returns "The user declined to run this code."

18. **Packages.** Pyodide and the wheels of the six packages, pinned to one Pyodide release, are
    put into the sandbox page's assets (`public/pyodide/`) at build time by
    `scripts/fetch-pyodide.mjs`, run before `vite` in `npm run dev` and `npm run build`. Pyodide
    itself comes from the npm `pyodide` package, pinned exactly; that package holds no wheels, so
    the script downloads them from Pyodide's CDN, checking each against the SHA-256 in the
    release's `pyodide-lock.json`, and openpyxl and et_xmlfile from PyPI against pinned
    hashes. The wheels are those of the six packages and their dependencies. They load from the
    bundled copy, so a run never needs the network. `micropip` is not shipped.

19. **Protocol.** `code.run` is a new request method; `run.paused` gains `code` and `resume`'s
    `approved` carries a code run's answer. Both are added to
    `src-tauri/fixtures/sidecar-frames.json`, and the link protocol version rises to 23. No new
    event type: the components use `component.added` and `component.answered`.

20. **Configuration.** `openspec/config.yaml`: "Not in scope yet" keeps only R code execution;
    an architecture invariant records that model-written code runs only in the core-owned
    sandbox, the one place code runs outside the sidecar.

### Drafted, to confirm

Choices made while writing the specs; each changes only a value or a small behaviour:

21. **Names:** flag `code-sandbox` ("Code Sandbox"), Mini-Me Coder (group Data), Trait *Run
    Python*.
22. **Limits:** code 64 KiB; inputs 200 MiB in total; 120 seconds per run; 20 saved files of at
    most 32 MiB each (the save-a-file limit); output to the model 32,000 characters (v1's value);
    output in the component 20,000 characters.
23. **Two component kinds**, `code-run` and `code-output`: events are immutable, so the output
    cannot be written into the `code-run` component later.
24. **Inputs** only from the message's references and earlier Steps' files; saved files only at
    the top of `/output/`.
25. **One job at a time.**
26. **Progress text:** "Waiting for you to approve the code" and "Running code".

## Risks / Trade-offs

- **[The boundary is configuration]** A wider CSP or capability would let code reach the network
  or the app. → Both live in two small files; a Safety test fails if `sandbox.json` grants
  anything beyond the three commands, and the in-app checks try to fetch, read outside and call
  a command from code on each OS.
- **[CSP and workers differ between webviews]** A worker may not get the page's CSP the same way
  in WebView2, WebKit and WebKitGTK. → The first task proves that fetch fails inside the worker
  on all three before anything else is built.
- **[Pausing inside a Step]** If the adapter's conversation is not saved before the interrupt,
  resuming repeats model calls, which costs money and can change the code. → Saved into the
  Workflow state first; the in-app check approves a run after a restart and watches that no
  earlier model call repeats.
- **[Restricting commands touches every command]** A command missing from `default.json` breaks
  a screen. → Generate the list from the `invoke_handler`, and open every screen once.
- **[Memory]** WebAssembly memory is capped at about 2 GB. → The 200 MiB input limit, and a
  failed run, not a crashed app, when memory runs out.
- **[Bundle size and load time]** Pyodide and the packages add 47 MB (Pyodide 12 MB, 14
  wheels 35 MB), and a fresh worker reloads them on each run. Measured on macOS for a snippet
  importing all six packages: 7 s while the window is frontmost, about 41 s for every run in the
  hidden window (Pyodide 6 s, packages 7 s, imports and run 28 s), the same for the first run and
  later ones. WebKit runs a window that is not in front more slowly even with throttling
  disabled. → Code that imports fewer packages loads fewer.
- **[Package versions differ from the sidecar's]** Pyodide's are older than the sidecar's pins
  (pandas 3.0.2 against 3.0.6, scikit-learn 1.8.0 against 1.9.1, statsmodels 0.14.6 against
  0.15.0). → Acceptable while only the test Mini-Me uses it; matters when data Traits
  move over.
- **[`connect-src 'self'` in development]** In `tauri dev` the app's origin is Vite's dev
  server, which also serves the repository's files, so sandboxed code can read them there. →
  Development builds only; a release serves only the built files.
- **[Hidden windows on Windows and Linux]** Tauri cannot disable background throttling there.
  → Checked in the in-app tests on each OS; a pending Web Lock is Tauri's suggested workaround.
- **[Testing on every OS]** Windows and Linux checks need machines with them. → The in-app checks
  list what to try on each.

## Open Questions

None that change what gets built. The drafted values above stay open until the user confirms
them.
