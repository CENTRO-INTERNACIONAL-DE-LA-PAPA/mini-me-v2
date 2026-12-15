---
name: testing
description: When Mini-Me gets a test and when it does not, where tests live, how to run them, and what CI checks. Load before writing, changing, deleting or running a test, and before a plan's tasks mention tests.
---

# Tests

No test by default. A test exists only when it guards against:

1. **Lost or damaged data:** saving and loading Projects, migrations, replaying events, writing
   files. Read narrowly.
2. **Processes disagreeing:** the protocol fixtures shared by UI, core and sidecar.
3. **Crashes on input we don't control:** user files (CSV, Excel), malformed model answers, broken
   user-made library entries, a sidecar that stops.
4. **Safety:** Project-folder confinement, secrets never leaking.
5. **Silently wrong results:** the numbers a data Trait computes.

Not tested: UI components (checked by looking), wording, anything that using the feature once in
the app shows working, what the compiler or `tsc` catches, constants and version numbers, the
built-in library's content, what a dependency guarantees, anything needing a fake AI model.

- Never add a test unasked: propose it, name which case it guards, wait for a yes.
- One test per guarded behaviour, smallest input. Cases of one rule share a test.
- No skipped or `#[ignore]`d tests, no code that exists only for a test.

## Where and how

| Process | Where | Run |
|---|---|---|
| Rust core | end of each file, `#[cfg(test)] mod tests { … }` | `cd src-tauri && cargo test` |
| UI | `*.test.ts(x)` next to the code | `npm test` |
| Sidecar | `sidecar/tests/test_<module>.py`; sample tables in `sidecar/fixtures/data/` | `cd sidecar && uv run pytest` |

Run them only if the user allowed it on this machine; otherwise ask the user to run them.

CI (`.github/workflows/ci.yml`) runs on every PR into `dev` or `main`: the frontend and sidecar
suites and checks on Linux, Rust on Windows. Direct pushes to `dev` aren't tested.

Evaluations are not tests (`evals` skill).
