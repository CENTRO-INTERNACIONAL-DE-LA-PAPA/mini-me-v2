# Tasks

## 1. Run code on the device

- [x] 1.1 Add the runner script `src-tauri/runner/run_code.py`: put the bundled packages on `sys.path`, install the guard (decision 11), run `run.py` with its printed text captured, and write the result as JSON in the run's folder. Ship it as a Tauri resource. Verify: in a terminal, `uv run --project sidecar python -I src-tauri/runner/run_code.py` in a folder holding a `run.py` that prints, reads `input/`, fetches a page, reads the home folder and calls `subprocess.run` gives the printed text and the guard's errors in the result.
- [x] 1.2 Add the `src-tauri/src/code_runs/` contract (job, outcome, error, stop) and the on-device backend: create `sandboxes/<run-id>/` through `ProjectPaths::resolve`, write `run.py` and the input copies, start the runner with `Launch`'s interpreter, the emptied environment and the run's folder as working folder, wait, read the result and `output/`. Verify: `cargo test` compiles; the end-to-end check is 6.1, once Coder exists.
- [x] 1.3 Add the one-at-a-time job queue, the 120-second time-out and stopping a run by killing its process, and turn a process that ends without a result into a failed run. Verify: `cargo test` compiles; checked in 6.4.
- [x] 1.4 Apply the size limits: refuse code over 64 KiB or inputs over 200 MiB in total; keep at most 20 saved files of at most 32 MiB each and report the dropped ones and any file in a subfolder of `output/`. Verify: `cargo test` compiles; checked in 6.2 with a run saving 25 files.
- [x] 1.5 Add the Safety tests, one per guarded behaviour: in Rust, a run's environment holds no variable of the core's environment beyond the allowed ones; in `sidecar/tests/test_run_code.py`, running the runner with the development Python, the guard refuses a network connection, starting a program, writing a file outside the run's folder, and reading a file in the home or Mini-Me Data folder outside it. Verify: `cargo test` and `cd sidecar && uv run pytest` pass, and a test fails when its guard rule is removed.

## 2. The code-run request

- [x] 2.1 Add `code.run` to the core's requests: refuse unless the call's adapter is `code`; check that every input is an Asset the message references or an earlier Step attached to the reply; read inputs through the confinement check; save outputs through `attach_generated`; add the `code-output` component; answer with `{ printed, error, saved, dropped }` or the error codes. Verify: `cargo test`; the Safety test for inputs (an Asset outside the reply's material is refused with `input_not_available`) passes.
- [x] 2.2 Raise the link protocol version to 23 and add `code.run`, `run.paused` with `code` and `resume.approved` for a code run to `src-tauri/fixtures/sidecar-frames.json`. Verify: `cargo test` and `cd sidecar && uv run pytest` pass on the shared fixtures.
- [x] 2.3 Add the approval setting ("Ask before each run", default, or "Run automatically") to `settings.json` and one row in Settings → General, shown only while the `code-runs` flag is on; add the `code-runs` flag ("Code Runs") to `features.rs` for it. Verify: in the app, the row appears only after entering `code-runs`, and the choice survives a restart.
- [x] 2.4 Approval in the core: under "Ask", answer `needs_approval` unless the reply holds an approved `code-run` component for this exact code; on `run.paused` with `code`, save the run and add a `code-run` component asking; on its answer, resume the run with `resume { approved }`; under "Automatic", add the component marked automatic and run. Verify: `cargo test` compiles; the in-app checks in section 6 cover the flow.

## 3. The code adapter

- [ ] 3.1 Move the prompt adapter's material building and tool loop into code both adapters share, with the prompt adapter's behaviour unchanged. Verify: `cd sidecar && uv run pytest` passes, and Assistant answers with a file and a table in the app.
- [ ] 3.2 Add the `code` adapter: the shared loop offering only the run Python tool, which sends `code.run`, returns the bounded result (start and end of output past 32,000 characters) and refuses a fourth run; its instructions tell the model where inputs and outputs live and to keep `n_jobs=1`. Verify: `cd sidecar && uv run pytest` passes; with the setting on "Automatic", a code Trait answers "#trial.csv mean yield per variety" from a run in the app.
- [ ] 3.3 Pause inside the Step: on `needs_approval`, save the adapter's conversation into the Workflow state before interrupting, send `run.paused` with `code`, and on resume continue from that point, sending the approved code again or returning the declined message. Verify: in the app on "Ask", approving runs the code and the answer follows; the sidecar log shows no model call repeated after resuming.

## 4. The UI and the library

- [ ] 4.1 Add the `code-run` renderer (code block; Run and Don't run while asking; Approved, Not run or no buttons once answered or ended) and the `code-output` renderer (printed text cut to start and end past 20,000 characters with the full text on request, the error, saved files as chips, dropped files). Verify: `npx tsc --noEmit`, and both render in a reply in the app.
- [ ] 4.2 Add Coder (group Data) with the *Run Python* Trait (adapter `code`) to `builtin.json`, both gated by the `code-runs` flag. Verify: `cargo test` (`the_builtin_library_has_no_problems` passes); in the app, Coder appears in the `@` list only after entering `code-runs`.

## 5. Configuration

- [ ] 5.1 Update `openspec/config.yaml`: "Not in scope yet" swaps code execution for an OS-level sandbox for code runs and R code execution, and an architecture invariant records that model-written code runs only through the core's code-run contract, in a process the core starts, on the device and unsandboxed for now. Verify: the file reads correctly next to its other invariants.

## 6. Integration checks in the app

- [ ] 6.1 Limits of the guard, on macOS and then on Windows and Linux when the user can run them: ask Coder to run code that fetches a web page, reads the home folder, reads the Mini-Me Data folder, reads another run's folder, prints its environment, starts a program and installs a package. Verify: each fails or shows nothing secret, and nothing outside the run's folder is read or changed.
- [ ] 6.2 Files: ask Coder to read a referenced CSV, delete its input copy, save a CSV with the same name as an existing Asset plus a PNG, and in another run save 25 files. Verify: the original Asset is unchanged, both saved files appear as new Assets in the reply, a file in a subfolder of `output/` is reported as not saved, the 25-file run keeps 20 and reports 5 dropped, and each run's folder is kept under `sandboxes/`.
- [ ] 6.3 Approval: on "Ask", choose Run once and Don't run once; stop a reply while it waits; close and reopen the app while one waits and choose Run. Verify: each behaves as the code-traits spec says, and the reopened reply resumes from that run.
- [ ] 6.4 Limits and retries: a run that loops forever, one that allocates more memory than the computer has, one that reads a variable an earlier run set, and a request whose first code fails on a wrong column name. Verify: the time-out and the ended process are reported and the app keeps working; the variable is not found; the model fixes the column and runs again, never more than three times.
- [ ] 6.5 A release build: build the app and repeat one run from 6.2. Verify: the runner finds the bundled Python and packages, and the guard allows them.

## Workflow follow-up

- Add a CHANGELOG line only if users would notice the change outside the flag.
- Archive the change (`/openspec-archive-change`), syncing the delta specs into `openspec/specs/`.
- Open the pull request into `dev` from `feat/local-code-runs`, after the user has reviewed.
