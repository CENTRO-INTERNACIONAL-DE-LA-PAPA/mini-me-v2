# Tasks

## 1. Prove the sandbox window

- [x] 1.1 Pin the Pyodide release (the newest stable one shipping pandas, numpy, scipy, scikit-learn and statsmodels; openpyxl as a wheel if absent) and copy it with the six packages into the sandbox page's assets at build time. Verify: the build output holds them, and the added size is recorded in design.md.
- [x] 1.2 Add `sandbox.html` as a second Vite entry with its page script and Web Worker, opened by the core as a hidden `sandbox` window, running a fixed snippet that imports the six packages and prints a result. Verify: in the app on macOS, the snippet's output reaches the core log, and the first-run and later load times are recorded in design.md.
- [x] 1.3 Apply the sandbox CSP to the page and the worker (choosing the `<meta>` + `blob:` worker or the served-response approach) and record the choice in design.md. Verify: in the app, a fixed snippet's `fetch`, Python HTTP request and socket all fail inside the worker on macOS, and on Windows and Linux when the user can run them.

## 2. Restrict the sandbox window

- [ ] 2.1 Declare the app's commands in `build.rs`, grant every existing command to `main` in `default.json` (generated from the `invoke_handler` list), and add `capabilities/sandbox.json` granting the sandbox window only `sandbox_job`, `sandbox_input` and `sandbox_result`. Verify: `cargo test`, and every Settings page, the Library view, a Project and a Conversation open and work in the app.
- [ ] 2.2 Add the Safety test: `sandbox.json` grants the sandbox window nothing beyond the three sandbox commands, and no other capability names the sandbox window. Verify: `cargo test` passes, and fails when a permission is added to `sandbox.json`.

## 3. The sandbox in the core

- [ ] 3.1 Add the `src-tauri/src/sandbox/` contract (job, outcome, error, stop) and the local backend: a one-at-a-time job queue served by `sandbox_job`, `sandbox_input` and `sandbox_result`, each checking the calling window and the current job. Verify: `cargo test` compiles; the end-to-end check is 7.1, once Coder exists.
- [ ] 3.2 Run each job in a fresh worker; return printed text, the error with its traceback, and the files under `/output/`; end a run on time-out (120 s) or stop by terminating the worker; turn running out of memory into a failed run; make a `fetch` the policy refuses fail with an error rather than hang (WebKit's rejection is not an exception Pyodide can raise). Verify: `cargo test` compiles; time-out, out-of-memory and fresh interpreters are checked in 7.4, a refused fetch in 7.1.
- [ ] 3.3 Apply the size limits: refuse code over 64 KiB or inputs over 200 MiB in total; keep at most 20 saved files of at most 32 MiB each and report the dropped ones. Verify: `cargo test` compiles; checked in 7.2 with a run saving 25 files.

## 4. The code-run request

- [ ] 4.1 Add `code.run` to the core's requests: refuse unless the call's adapter is `code`; check that every input is an Asset the message references or an earlier Step attached to the reply; read inputs through the confinement check; save outputs through `attach_generated`; add the `code-output` component; answer with `{ printed, error, saved, dropped }` or the error codes. Verify: `cargo test` compiles; the Safety test for inputs (one test: an Asset outside the reply's material is refused with `input_not_available`) passes.
- [ ] 4.2 Raise the link protocol version to 23 and add `code.run`, `run.paused` with `code` and `resume.approved` for a code run to `src-tauri/fixtures/sidecar-frames.json`. Verify: `cargo test` and `cd sidecar && uv run pytest` pass on the shared fixtures.
- [ ] 4.3 Add the approval setting ("Ask before each run", default, or "Run automatically") to Settings, persisted, with one row in Settings → General. Verify: in the app, the choice survives a restart.
- [ ] 4.4 Approval in the core: under "Ask", answer `needs_approval` unless the reply holds an approved `code-run` component for this exact code; on `run.paused` with `code`, save the run and add a `code-run` component asking; on its answer, resume the run with `resume { approved }`; under "Automatic", add the component marked automatic and run. Verify: `cargo test` compiles; the in-app checks in section 7 cover the flow.

## 5. The code adapter

- [ ] 5.1 Move the prompt adapter's material building and tool loop into code both adapters share, with the prompt adapter's behaviour unchanged. Verify: `cd sidecar && uv run pytest` passes, and a prompt-based Mini-Me (Assistant) answers with a file and a table in the app.
- [ ] 5.2 Add the `code` adapter: the shared loop offering only the run Python tool, which sends `code.run`, returns the bounded result (start and end of output past 32,000 characters) and refuses a fourth run. Verify: `cd sidecar && uv run pytest` passes; with the setting on "Automatic", a code Trait answers "#trial.csv mean yield per variety" from a run in the app.
- [ ] 5.3 Pause inside the Step: on `needs_approval`, save the adapter's conversation into the Workflow state before interrupting, send `run.paused` with `code`, and on resume continue from that point, sending the approved code again or returning the declined message. Verify: in the app on "Ask", approving runs the code and the answer follows; the sidecar log shows no model call repeated after resuming.

## 6. The UI and the library

- [ ] 6.1 Add the `code-run` renderer (code block; Run and Don't run while asking; Approved, Not run or no buttons once answered or ended) and the `code-output` renderer (printed text cut to start and end past 20,000 characters with the full text on request, the error, saved files as chips, dropped files). Verify: `npx tsc --noEmit`, and both render in a reply in the app.
- [ ] 6.2 Add the `code-sandbox` flag ("Code Sandbox") to `features.rs`, and Coder (group Data) with the *Run Python* Trait (adapter `code`) to `builtin.json`, both gated by it. Verify: `cargo test` (`the_builtin_library_has_no_problems` passes); in the app, Coder appears in the `@` list only after entering `code-sandbox`.
- [ ] 6.3 Update `openspec/config.yaml`: "Not in scope yet" keeps only R code execution, and an architecture invariant records that model-written code runs only in the core-owned sandbox. Verify: the file reads correctly next to its other invariants.

## 7. Integration checks in the app

- [ ] 7.1 Isolation, on macOS and then on Windows and Linux when the user can run them: ask Coder to run code that fetches a web page, reads the home folder, reads the Mini-Me Data folder, calls an app command and installs a package. Verify: each fails, and nothing outside the run is read or changed.
- [ ] 7.2 Files: ask Coder to read a referenced CSV, delete its input copy, save a CSV with the same name as an existing Asset plus a PNG, and in another run save 25 files. Verify: the original Asset is unchanged, both saved files appear as new Assets in the reply, a file in a subfolder of `/output/` is reported as not saved, and the 25-file run keeps 20 and reports 5 dropped.
- [ ] 7.3 Approval: on "Ask", choose Run once and Don't run once; stop a reply while it waits; close and reopen the app while one waits and choose Run. Verify: each behaves as the code-traits spec says, and the reopened reply resumes from that run.
- [ ] 7.4 Limits and retries: a run that loops forever, one that runs out of memory, one that reads a variable an earlier run set, and a request whose first code fails on a wrong column name. Verify: time-out and out-of-memory are reported and the app keeps working; the variable is not found; the model fixes the column and runs again, never more than three times.

## Workflow follow-up

- Add a CHANGELOG line only if users would notice the change outside the flag.
- Archive the change (`/openspec-archive-change`), syncing the delta specs into `openspec/specs/`.
- Open the pull request into `dev` from `feat/code-sandbox`, after the user has reviewed.
