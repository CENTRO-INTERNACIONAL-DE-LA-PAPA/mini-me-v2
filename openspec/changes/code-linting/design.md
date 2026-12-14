# Design

## Context

See proposal.md for why. The rules are in `specs/code-checks/spec.md`.

Today CI (`.github/workflows/ci.yml`) has three jobs: `frontend` (Ubuntu: `tsc`, `check-version`,
Vitest), `sidecar` (Ubuntu: pytest) and `rust` (Windows, because the Tauri crate needs WebKitGTK
on Linux: `cargo test`). The Rust jobs in `ci.yml` and `build.yml` install "latest stable" Rust.
No lint or format config exists. The tools were run once against `dev` to set the limits; the
counts below come from that run.

Every check is a developer tool. None runs in, or ships with, the app, so no process (UI, Rust
core, sidecar) gains a responsibility and no durable state changes.

## Goals / Non-Goals

**Goals:**
- Each rule lives in one committed config file, read the same way by `npm run lint`, CI and
  editors.
- `npm run lint` works on Windows, macOS and Linux with the tools a contributor already has
  (Node, Rust, uv; `docs/development.md` "Running the app").
- The fixes land in an order a reviewer can follow: formatting alone, then automatic fixes,
  then manual fixes grouped by language and rule.

**Non-Goals:**
- Speed tuning (caching ESLint or Clippy results beyond what CI already caches).
- Rules no tool checks; those stay in `CLAUDE.md` for review.

## Decisions

### Tools per codebase

| Codebase | Lint | Format | Unused code | Why this tool |
|---|---|---|---|---|
| Rust core | Clippy | rustfmt | compiler `dead_code` | Come with the toolchain; the standard |
| Sidecar, `src-tauri/runner/` | Ruff | Ruff | Ruff (imports, variables) | One fast tool for both; already the Python standard |
| UI, `scripts/`, `sidecar/evals/*.js` | ESLint + typescript-eslint | Prettier | knip, `tsc` | Only ESLint has every rule the spec needs (hooks, promises, imports, Vitest) |
| All | jscpd | | | The one duplicate finder covering all three languages |
| All | `scripts/check-conventions.mjs` | | | Divider comments, `·`, skipped tests, Python imports inside functions without a reason above them: no tool checks these as `CLAUDE.md` states them |

Alternatives measured and dropped: Biome and Oxlint (lack the hooks, promise and Vitest rules),
vulture (every finding at its default confidence was a Pydantic field or a handler called by
name), Clippy `pedantic` and `unreachable_pub` (848 hits that turn `pub` into `pub(crate)` with
no gain in an app crate; the rest mostly casts).

All new dependencies are npm or PyPI packages, or come with rustup, and run on Windows, macOS
and Linux with no system-level prerequisites.

### Where each rule is configured

- **Rust**: Clippy's default groups, with `large_enum_variant` allowed in `src-tauri/Cargo.toml`
  `[lints.clippy]`. Warnings become errors only on the command line
  (`-D warnings`), so a local `cargo build` still runs while code is half-written.
- **Rust version**: `src-tauri/rust-toolchain.toml` pins Rust 1.97.0 with the
  `clippy` and `rustfmt` components. rustup finds it from `src-tauri/`, where every cargo command runs (the scripts, CI and `tauri build`), so `ci.yml`, `build.yml` and
  `canary.yml` build with it without changes to their toolchain step. Upgrading Rust becomes a
  one-line change in its own pull request, which also fixes whatever new warnings it brings.
- **Python**: `[tool.ruff]` in `sidecar/pyproject.toml`. Ruff takes the config nearest each file,
  so `src-tauri/runner/ruff.toml` only extends it, for `run_code.py`. It keeps Ruff's default rules and
  adds `I` (import order), `C901` (complexity, max 15) and `PT` (pytest style). Line length 100. Imports inside
  functions are checked by the conventions script instead of Ruff's `PLC0415`, which would also
  demand a `noqa` marker on each allowed one; `BLE001`, `SIM905` and `S102` are off (see "Rules turned off"). Ruff itself is in the sidecar's `dev`
  dependency group, so `uv.lock` pins it.
- **UI**: `eslint.config.js` uses `recommendedTypeChecked` (the promise rules need types),
  `react-hooks` recommended, `import-x/first` and `vitest/no-disabled-tests`.
  `src/components/ui/` is in ESLint's and knip's ignores. Node scripts get the same rules
  without type information.
- **Prettier**: `.prettierrc.json` with `printWidth: 100` and `prettier-plugin-tailwindcss`;
  the rest are Prettier's defaults, which match the code (double quotes, semicolons, two-space
  indent). `.prettierignore` leaves out generated and vendored files (`src-tauri/gen`,
  lockfiles, `dist`). Prettier formats only the UI and the JS scripts, not Markdown or YAML.
- **knip**: `knip.json` names the entry points it cannot find itself: `sidecar/evals/cost_count.js`
  (used by `promptfooconfig.yaml`), and the binaries `uv` and `reg` that scripts call.
- **jscpd**: `.jscpd.json` over `.rs`, `.py`, `.ts`, `.tsx`, `.mjs` and `.js`, ignoring
  `src/components/ui/`, with a minimum of 8 lines and 90 tokens, so blocks that only share a shape
  (closing JSX, a struct literal, two similar commands) pass. JSON is left out: the `tauri.*.conf.json` files
  repeat keys by design.

### Rules turned off

Measured while fixing, each against the sidecar's own code:

- `PLC0415` (imports inside functions): every inline import in the sidecar is one `CLAUDE.md`
  allows, and Ruff accepts one only with a `noqa` marker on its line. The conventions script checks
  the rule as `CLAUDE.md` states it: an indented Python import needs a comment right above it.
- `BLE001` (broad `except`): every one is a boundary that turns any failure into an error the core
  or the user sees; none swallows it.
- `SIM905` (`"a b".split()`): its fix rewrites short word lists into one string per line.
- `S102` (`exec`): running the model's code is what `src-tauri/runner/run_code.py` is for.
- `no-misused-promises` for JSX props (`checksVoidReturn.attributes`): React ignores what an event
  handler returns, and wrapping each async handler in `void` handles a rejection no better.
- `react-hooks/set-state-in-effect`: a hint about extra renders, not a bug; the effects it flags
  load and reset each screen's data and work as written.
- `react-hooks/static-components`: it cannot tell a component looked up from a fixed table (the
  Trait icons, the interactive renderers) from one made during render, and `createElement`, the
  only way past it, reads worse than JSX.
- `@typescript-eslint/require-await`: an `async` arrow that only calls a function is how a
  callback is written to fit a prop that expects a promise.
- Clippy `large_enum_variant`: boxing a variant only to shrink the enum adds a `Box` the reader
  must follow, for no measurable gain.
- Function length limits (Clippy `too_many_lines`, Ruff `PLR0915`, ESLint
  `max-lines-per-function`): a long function that reads in order is easier to follow than one
  split to meet a number; `CLAUDE.md`'s rule to split a function into named steps is judged in
  review.
- Clippy `cognitive_complexity`: Clippy keeps it in its unreliable "nursery" group, and in Rust it
  flagged only tests, where each `assert!` counts.
- ESLint `complexity`: it counts every `case`, `&&`, `??` and `?:`, so it flags flat `switch`
  statements and components that render parts conditionally, not code that is hard to read.
- jscpd below 90 tokens: at 8 lines alone it flagged similar shapes holding little code, whose
  merging would add abstractions no one would write by hand.

### One command, split by language

`package.json` gets `lint:ui`, `lint:rust`, `lint:py` and `lint:shared` (jscpd and the
conventions script), with `lint` running all four in turn, and `format` running Prettier,
`cargo fmt` and `ruff format`. Splitting lets a contributor check one language, and lets each CI
job run its own part. Scripts use `cd dir && cmd`, which works in `cmd.exe`, PowerShell and
POSIX shells.

### CI: steps in the existing jobs

- `frontend`: `npm run lint:ui` and `npm run lint:shared` before the tests.
- `sidecar`: `uv run --frozen ruff check` and `ruff format --check` over the sidecar and the
  runner.
- `rust` (Windows): `cargo fmt --check`, then `cargo clippy --all-targets --features eval-loader
  -- -D warnings`, before `cargo test`. Clippy reuses the build cache the tests need.

Alternative: a separate `lint` job. Dropped: it would set up Node, uv and Rust a second time, and
Clippy would still need the Windows runner.

### Order of the fixes

1. Tools and config, with nothing fixed; `npm run lint` reports every violation.
2. One commit made only by `npm run format`, listed in `.git-blame-ignore-revs` by a second
   commit (its hash is known only afterwards). GitHub's blame view reads that file; locally,
   `git config blame.ignoreRevsFile .git-blame-ignore-revs` does the same.
3. Automatic fixes (`ruff check --fix`, `eslint --fix`, `cargo clippy --fix`), reviewed as one
   commit per tool.
4. Manual fixes, one task per language and rule group, so each fits one review.
5. CI steps last: turned on earlier, every intermediate push would fail.

### Fixes that touch behaviour

The UI promise fixes (`no-misused-promises`, `no-floating-promises`) and hook fixes can change
timing or error handling. Each keeps what the user sees: an async handler is wrapped so its
error reaches the same place it shows today (`errorMessage()` and the existing error states),
not swallowed. These tasks end with a check in the app.

## Risks / Trade-offs

- [The formatting commit conflicts with branches open at the time] → Land this change when few
  branches are open; a conflicted branch runs `npm run format` after rebasing.
- [`max-lines-per-function` counts Vitest `describe` callbacks and large React components] →
  Components are what the limit targets; if a test file's `describe` trips it, the test is
  split, as `CLAUDE.md` already asks for small tests.
- [Typed ESLint is slow on the whole UI] → Acceptable for a check run before pushing and in CI;
  editors lint only the open file.
- [A pinned Rust version falls behind] → Upgrading is a one-line pull request; the pin trades
  automatic upgrades for no surprise failures.
- [A check flags something it should not] → Silence it at that line with the tool's own
  comment and the reason, never by turning the rule off for a whole file.
