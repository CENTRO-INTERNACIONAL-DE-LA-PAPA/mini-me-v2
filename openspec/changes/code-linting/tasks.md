# Tasks

## 1. Tools and config

- [x] 1.1 Pin Rust in `src-tauri/rust-toolchain.toml` (1.97.0 with `clippy` and `rustfmt`), turn on `too_many_lines` and `cognitive_complexity` in `src-tauri/Cargo.toml` `[lints.clippy]`, and set their limits (80, 15) in `src-tauri/clippy.toml` (design "Where each rule is configured"). Verify with `cd src-tauri && cargo clippy --all-targets --features eval-loader -- -D warnings`, which runs and reports the existing violations.
- [x] 1.2 Add `ruff` to the sidecar's `dev` group and `[tool.ruff]` in `sidecar/pyproject.toml` (with `src-tauri/runner/ruff.toml` extending it) with the rules, limits and line length from the design. Verify with `uv run --project sidecar --frozen ruff check sidecar src-tauri/runner`, which runs and reports the existing violations.
- [x] 1.3 Add the UI dev dependencies with exact versions (the user runs the `npm install`), plus `eslint.config.js`, `.prettierrc.json`, `.prettierignore`, `knip.json` and `.jscpd.json`, as the design describes. Verify that `npx eslint .`, `npx prettier --check .`, `npx knip` and `npx jscpd` each run and report the existing violations, and none of them reports anything in `src/components/ui/` except Prettier.
- [x] 1.4 Add `scripts/check-conventions.mjs` for divider comments, `·` and skipped tests, over the files git tracks in the checked folders (spec "Comment and separator conventions", "No skipped tests"). Verify it reports a divider comment, a `·` and an `#[ignore]` added to a scratch copy of a file, and nothing once they are removed.
- [x] 1.5 Add the `lint`, `lint:ui`, `lint:rust`, `lint:py`, `lint:shared` and `format` scripts to `package.json` (design "One command, split by language"). Verify that `npm run lint` runs every check and fails, and that it changed no file (`git status`).

## 2. Formatting

- [x] 2.1 Run `npm run format` and commit only its result. Verify that `npm run lint` reports no formatting violation, that `git diff --stat` touches only checked files, and that `cargo test`, `npm test` and `uv run pytest` pass.
- [x] 2.2 Add `.git-blame-ignore-revs` with the formatting commit's hash. Verify with `git blame --ignore-revs-file .git-blame-ignore-revs` on a reformatted file, which shows the earlier authors.

## 3. Automatic fixes

- [x] 3.1 Apply `ruff check --fix` (safe fixes only) and `cargo clippy --fix`, and review each diff. Verify that `npm run lint:py` and `lint:rust` no longer report those rules, and `uv run pytest` and `cargo test` pass.
- [x] 3.2 Apply `eslint --fix` and review the diff. Verify that `npm run lint:ui` no longer reports the fixed rules, and `npx tsc --noEmit` and `npm test` pass.

## 4. Rust core: manual fixes

- [x] 4.1 Fix the remaining Clippy default findings (merged `if`s, complex types, needless borrows and the rest, about 10). Verify with `npm run lint:rust` reporting none of them and `cargo test` passing.
- [x] 4.2 Split the 6 functions over 80 lines and the 2 over complexity 15 into named steps. Verify with `npm run lint:rust` passing and `cargo test` passing.

## 5. Sidecar: manual fixes

- [x] 5.1 Move the 15 imports inside functions to the top of their files, or keep each that has a reason `CLAUDE.md` accepts, stated in a comment above it, checked by `check-conventions.mjs` instead of Ruff's `PLC0415` (design "Rules turned off"). Verify with `node scripts/check-conventions.mjs` reporting no inline import and `uv run pytest` passing.
- [x] 5.2 Fix the remaining Ruff findings: the functions over complexity 15 or 50 statements, the broad `except Exception` blocks, and the pytest-style findings. Verify with `npm run lint:py` passing and `uv run pytest` passing.

## 6. UI: manual fixes

- [ ] 6.1 Fix the promise findings (`no-misused-promises`, `no-floating-promises`, about 54) so each error still reaches the place it shows today (design "Fixes that touch behaviour"). Verify with `npm run lint:ui` reporting none of them and `npx tsc --noEmit` passing.
- [ ] 6.2 Fix the React-hook findings (state set in effects, refs read while rendering, missing effect dependencies and the rest, about 44). Verify with `npm run lint:ui` reporting none of them and `npx tsc --noEmit` passing.
- [ ] 6.3 Check in the app the screens 6.1 and 6.2 touched: each action still works, and a failing one (for example "Test model" with no key) still shows its error.
- [ ] 6.4 Remove what knip reports (unused files, exports, exported types and dependencies), checking each against dynamic use before deleting. Verify with `npx knip` passing and `npx tsc --noEmit` and `npm test` passing.
- [ ] 6.5 Split the functions over 80 lines (about 30, mostly components) and over complexity 15 (about 13) into named steps or components. Verify with `npm run lint:ui` passing, `npx tsc --noEmit` and `npm test` passing, and a look in the app at each split screen.

## 7. Shared checks

- [ ] 7.1 Merge each block jscpd reports twice into one helper in the file of its concern, and fix what `check-conventions.mjs` reports. Verify with `npm run lint` passing in full, and `cargo test`, `npm test` and `uv run pytest` passing.

## 8. CI and docs

- [ ] 8.1 Add the checks to the `frontend`, `sidecar` and `rust` jobs in `.github/workflows/ci.yml` (design "CI: steps in the existing jobs"). Verify on the pull request that the three jobs run them and pass.
- [ ] 8.2 Add a "Checks" section to `docs/development.md` (what runs, `npm run lint` and `npm run format`, silencing one line with its reason, the blame setting, upgrading the pinned Rust), mention the checks next to the tests in "Tests", and point `CLAUDE.md`'s "Code conventions" to it. Verify that each documented command runs as written.

## Workflow follow-up

- No `CHANGELOG.md` line: users do not notice this change.
- Archive the change, syncing its spec into `openspec/specs/code-checks/`.
- Open the pull request into `dev`; #294 follows as its own change.
