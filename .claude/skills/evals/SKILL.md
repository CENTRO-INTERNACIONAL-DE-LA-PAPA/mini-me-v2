---
name: evals
description: Running and reading the evaluations of Mini-Me's data Mini-Mes (promptfoo on real Anthropic models, by hand), and loading a run into Mini-Me Canary. Load when a task touches sidecar/evals, compares a feature flag's effect, or asks how well the data Mini-Mes answer.
---

# Evaluations

`sidecar/evals/` runs Exploratory Data Analysis and Diagnostic Analytics (as `builtin.json`
defines them) on the cases in `sidecar/evals/cases/`, with promptfoo 0.127.0. Runs use Claude
Sonnet 5.5, the grader Claude Opus 5.5.

- Real models, real cost: about $1.5-5 for every case with one variant. Never in CI or with the
  tests. Ask the user before any run.
- Results stay local (`results/` is gitignored). Never `promptfoo share`: answers can hold CIP data.

## Variants

Each variant is a provider entry in `promptfooconfig.yaml` with a label and the feature flags it
turns on (`config.flags`). Only `code`, with no flags, is listed. To compare a flag, add an entry
with it and run both.

## Running

From the repo root, after `uv sync` in `sidecar/` once (PowerShell; on macOS and Linux use
`export`, `npx` and `sidecar/.venv/bin/python`):

```powershell
$env:ANTHROPIC_API_KEY = "<key>"
$env:PROMPTFOO_PYTHON = "$PWD\sidecar\.venv\Scripts\python.exe"
$env:PROMPTFOO_DISABLE_TELEMETRY = "1"
npx.cmd promptfoo@0.127.0 eval -c sidecar/evals/promptfooconfig.yaml --no-cache -o sidecar/evals/results/<name>.json
sidecar\.venv\Scripts\python.exe sidecar/evals/report.py sidecar/evals/results/<name>.json
```

- One variant: `--filter-providers "^code$"`. One Mini-Me or case: `--filter-pattern "Diagnostic"`.
- Compare runs: pass the earlier output as a second file to `report.py`.
- It prints the billed run count first, and stops if the key is missing or the protocol version
  doesn't match.
- Output: `results/runs/` (files, code, `result.json`, `frames.json` per run) and
  `results/<name>.html`.

## Loading a run into Canary

From `src-tauri/`:

```powershell
cargo run --features eval-loader --bin load_eval -- ..\sidecar\evals\results\<name>.json
```

Creates a new Project in `<Documents>/Mini-Me Data (Canary)` with one Conversation per answer,
replayed through the core's own run handling; no model is called. It refuses any other data
folder (`--data-folder <path>` for a Canary folder elsewhere). A loaded reply that stopped at a
question can't be answered.
