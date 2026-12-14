# Proposal

## Why

Nothing checks the code before it merges except the compiler, `tsc` and the tests, so the rules in
`CLAUDE.md` ("Code conventions", "Comments", "Tests") hold only as long as every contributor
remembers them, and code grows back after each cleanup (#294). Measured on `dev`, the tools find
about 250 problems today, among them about 100 promise and React-hook mistakes in the UI that
can fail silently, 15 imports inside functions in the sidecar, and 39 Rust, 65 Python and 83 UI
files that are not formatted. Formatting is not enforced either, so style changes mix into diffs.

## What Changes

- **Linters and formatters for the three codebases**, configured in the repository so every
  contributor and their editor gets the same results:
  - Rust core: Clippy (its default rules, plus a limit on function length and complexity) and
    `rustfmt`, with the Rust version pinned in `src-tauri/rust-toolchain.toml`.
  - Python sidecar and `src-tauri/runner/run_code.py`: Ruff for linting and formatting.
  - UI and `scripts/`: ESLint with typescript-eslint and the React-hooks, import and Vitest
    plugins; Prettier with the Tailwind class-sorting plugin; knip for unused files, exports and
    dependencies.
  - All three: jscpd for blocks written twice, and a small script for the `CLAUDE.md` rules no
    tool covers (divider comments, the `·` separator, skipped or ignored tests).
- **Limits taken from `CLAUDE.md`**: a function has at most 80 lines (in Python, where the linter
  cannot count lines, at most 50 statements) and a complexity of at most 15; imports go at the top
  of the file unless an inline import states its reason.
- **The shadcn components in `src/components/ui/`** are formatted like all other code but not
  linted, as #294 leaves them out of the cleanup.
- **One way to run them**: `npm run lint` checks everything and `npm run format` formats
  everything; each tool's version is pinned in `package-lock.json` or `uv.lock`.
- **CI enforces them** on every pull request into `dev` or `main`, so a pull request with a
  violation cannot merge. No pre-commit hooks.
- **Everything the tools flag is fixed in this change**, with no allowlist: one formatting-only
  commit that `git blame` skips, the automatic fixes, then the manual fixes.
- **Docs**: `docs/development.md` explains the checks; `CLAUDE.md` points to them.

## Capabilities

### New Capabilities

- `code-checks`: the automated checks every change to the code passes before it merges: which
  rules apply, how a contributor runs them, and how CI enforces them.

### Modified Capabilities

(None.)

## Out of scope

- What #294 covers and no linter can see: splitting oversized files and modules (`ipc.rs`,
  `runs.rs`, ...), two-way links between modules, tests that break the test rules, and code that
  exists only for tests.
- Rules only a reviewer can judge: what a comment says, whether a test is worth keeping.
- Pre-commit hooks, and editor settings beyond what the committed config files give.
- Clippy's `pedantic` group and `unreachable_pub`, and vulture: measured, and mostly noise here.
- Any change to what the app does. Fixes that touch behaviour, such as handling a promise that
  was left unawaited, keep what the user sees the same.

## Impact

- **New dev dependencies** (UI): `eslint`, `@eslint/js`, `typescript-eslint`,
  `eslint-plugin-react-hooks`, `eslint-plugin-import-x`, `@vitest/eslint-plugin`, `prettier`,
  `prettier-plugin-tailwindcss`, `knip`, `jscpd`. **Sidecar dev group**: `ruff`. Clippy and
  `rustfmt` come with the pinned Rust toolchain. None ship with the app; no new service,
  credential or cost.
- **New config files**: `src-tauri/rust-toolchain.toml`, `src-tauri/clippy.toml`, `[lints]` in
  `src-tauri/Cargo.toml`, `[tool.ruff]` in `sidecar/pyproject.toml` with
  `src-tauri/runner/ruff.toml`, `eslint.config.js`, `.prettierrc.json`, `.prettierignore`,
  `knip.json`, `.jscpd.json`, `.git-blame-ignore-revs`, and the conventions
  script in `scripts/`.
- **CI**: `.github/workflows/ci.yml` gains the lint and format checks. `build.yml` and
  `canary.yml` build with the pinned Rust version.
- **Code**: most files change once through formatting; about 100 places change by hand.
