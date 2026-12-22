# Tasks

## 1. Built-in Library Definition

- [x] 1.1 Add the *Explain* Trait (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a33`, `adapter: "prompt"`, icon `notebook-pen`) and predefined **Explainer** Mini-Me (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b23`, group `thinking`, single-Step Workflow, enabled directly with no feature flag) in `src-tauri/library/builtin.json`; verify `cd src-tauri && cargo test library` and `npm.cmd run lint:rust` pass.

## 2. End-to-End Verification

- [x] 2.1 Verify **Explainer** in Mini-Me Canary (`npm.cmd run tauri:dev`): test a plain-language term (`@Explainer what is empirical Bayes shrinkage?`), a step-by-step technical question (`@Explainer explain the matrix algebra of X^T W X step by step`), and a follow-up asking for a worked 2x2 numeric example of one step.

## Workflow follow-up

- Add a plain-language entry to `CHANGELOG.md` under `New`.
- Archive `openspec/changes/explainer/` (`/openspec-archive-change`), syncing its delta specs into `openspec/specs/`.
- Sync with `origin/dev`, run checks, commit, push `feat/explainer`, and open a pull request into `dev` (`Closes #202` once PR #324 is merged, or `Part of #202`).
