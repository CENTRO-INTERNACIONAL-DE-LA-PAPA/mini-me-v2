# Developing Mini-Me

[architecture.md](architecture.md) explains how the UI, the Rust core and the Python
sidecar work together, and how to add Traits, adapters and Interactive Components.
Specifications and planned changes live in [`openspec/`](../openspec/); the project-wide
glossary, architecture rules and conventions are in
[`openspec/config.yaml`](../openspec/config.yaml).

## Running the app

Requirements: [Node.js](https://nodejs.org), [Rust](https://rustup.rs), the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS, and
[uv](https://docs.astral.sh/uv/) for the Python sidecar. Users of the installed app need none
of these: release builds bundle their own Python.

```bash
npm install
cd sidecar && uv sync --frozen && cd ..   # once, and after the sidecar's dependencies change
npm run tauri:dev
```

`tauri:dev` runs the app as **Mini-Me Canary** (`src-tauri/tauri.canary.conf.json`): the
identifier `org.cipotato.mini-me.canary`, the Canary icon and its own data. Its Projects
are in `Documents/Mini-Me Data (Canary)`, and its settings, logs and keychain entries are kept
under its identifier, so development never touches the installed Mini-Me's Projects or keys.
Set up its API keys and Ai2 sign-in once in Mini-Me Canary's Settings.

In development the app starts the sidecar from `sidecar/` with `uv run`. Its log is
`sidecar.log` in the app's log directory; set `MINI_ME_LOG_FRAMES=1` to also log every frame
of the link (secrets are redacted).

Release build, with the standalone Python and the sidecar bundled into the installer:

```bash
npm run tauri:release
```

Local release builds produce no update files and need no signing key, and a local build
does not update itself.

A release build also writes `src-tauri/resources/third-party.json` with `npm run third-party`
([`scripts/third-party.mjs`](../scripts/third-party.mjs)), after the sidecar bundle: Mini-Me's
`NOTICE` and license, then every Rust crate, npm package and Python package the app ships, with
its license texts, which Settings → About shows as "Third-party Software". It lists the crates
of the build machine's platform, and the build fails if a component declares no license. A dev
dependency whose own files are built into the interface, such as `shadcn`'s stylesheet, is
listed in the script's `BUILT_IN`.

## Building the UI

[DESIGN.md](../DESIGN.md) holds the design rules. This is where the code follows them:

- **Design files.** The Claude Design project holds the reference screens: `Mini-Me Screens.dc.html`
  (section **Floating sheets**, screens F01–F15), `Mini-Me Glyph.dc.html` (the avatar component)
  and `Mini-Me Brand.dc.html` (app icon ideas, the wordmark, default Mini-Mes, banners). They are a
  reference, not the source of names: the app's own names win, so the design's "Drive" is Files.
- **Tokens.** The palette and every role token are at the top of `:root` in `src/index.css`. A new
  text token must also be registered in `src/lib/utils.ts`, or `cn()` drops it.
- **Mini-Me colours.** `src/components/minime/miniMeColors.ts` derives `wash` and `edge`.
  `surfaceStyle(colors)` sets `--mm-tint`, `--mm-solid`, `--mm-ink`, `--mm-wash` and `--mm-edge` on
  an element; inside it, use `bg-wash`, `bg-tint`, `border-edge` and `text-mm-ink`.
- **Components.** shadcn/ui components live in `src/components/ui`; add one with the shadcn CLI,
  then restyle it to DESIGN.md. The shared pieces DESIGN.md describes are `MiniMeSurface` (Mini-Me
  card), `AccountCard` (white card in Settings), `MiniMePill` (name tag), `ReferenceChip` (files,
  tables and charts), `MetaParts` (details kept apart by a gap), the sheets and headers in
  `src/components/shell/Sheet.tsx` and `SectionPage.tsx`, and `EditorHeader` in
  `src/components/library/LibraryParts.tsx`.
- **App icons.** `src-tauri/icons/app-icon.svg` is the release icon and `app-icon-canary.svg` the
  Mini-Me Canary icon (`tauri.canary.conf.json`). Regenerate them with
  `npx tauri icon src-tauri/icons/app-icon.svg` and
  `npx tauri icon src-tauri/icons/app-icon-canary.svg --output src-tauri/icons/canary`, keeping
  only the files the configs list. The release icon is full bleed (Windows); the Canary icon's
  artwork is inset to an 824px shape on the 1024px canvas, as macOS expects.

## Tests

```bash
npm test                                          # frontend (Vitest)
cd sidecar && uv run pytest                       # Python sidecar
cd src-tauri && cargo test                        # Rust core
```

CI ([`ci.yml`](../.github/workflows/ci.yml)) runs the frontend, sidecar and Rust tests, and the
[checks](#checks), on every pull request into `dev` or `main`.

## Checks

Linters and formatters check the code style and the `CLAUDE.md` rules a tool can check. Run them
all before pushing:

```bash
npm run lint      # every check, in every language; reports all problems, then fails if any
npm run format    # rewrites the code in the shared format
```

One language at a time: `npm run lint:ui`, `lint:rust`, `lint:py` or `lint:shared`.

| Code | Checks | Formatter | Config |
|---|---|---|---|
| UI and `scripts/` | ESLint, knip | Prettier | `eslint.config.js`, `knip.json`, `.prettierrc.json` |
| Rust core | Clippy | rustfmt | `src-tauri/Cargo.toml` `[lints.clippy]` |
| Sidecar and `run_code.py` | Ruff | Ruff | `sidecar/pyproject.toml` `[tool.ruff]` |
| All | jscpd (blocks written twice), `scripts/check-conventions.mjs` | | `.jscpd.json` |

Editors with the ESLint, Prettier, rust-analyzer and Ruff extensions read the same configs.
`src/components/ui/` (shadcn) is formatted but not linted.

The conventions script fails on divider comments, the `·` separator, skipped or ignored tests, and
a Python import inside a function without a comment right above it saying why.

When a rule is wrong for one line, silence it there and name the rule:
`// eslint-disable-next-line <rule>`, `# noqa: <code>`, or
`#[expect(clippy::<lint>, reason = "...")]`. When a rule makes code read worse than a person
would write it, change the rule in its config instead, and say why in the pull request.

Rust is pinned in `src-tauri/rust-toolchain.toml`, so Clippy reports the same warnings everywhere.
To upgrade it, change the version there in its own pull request, together with the fixes for any
new Clippy warnings.

## Evaluating the data Mini-Mes

[`sidecar/evals/`](../sidecar/evals) runs Exploratory Data Analysis and Diagnostic Analytics, as
`builtin.json` defines them, on the cases in [`sidecar/evals/cases/`](../sidecar/evals/cases),
with [promptfoo](https://www.promptfoo.dev) pinned to 0.127.0. It calls real Anthropic models, so
it is run by hand, never in CI or with the tests. Runs use Claude Sonnet 5.5 and the grader uses
Claude Opus 5.5.

Each variant is a provider entry in `promptfooconfig.yaml` with a label and the feature flags it
turns on (`config.flags`); the evaluation reports those flags to the sidecar as on. Only `code`,
with no flags, is listed. To compare a flag, add an entry with that flag and run both.

From the repository root, in PowerShell, after running `uv sync` in `sidecar/` once:

```powershell
$env:ANTHROPIC_API_KEY = "<your key>"         # or set it once as a user environment variable
$env:PROMPTFOO_PYTHON = "$PWD\sidecar\.venv\Scripts\python.exe"
$env:PROMPTFOO_DISABLE_TELEMETRY = "1"
npx.cmd promptfoo@0.127.0 eval -c sidecar/evals/promptfooconfig.yaml --no-cache -o sidecar/evals/results/<name>.json
sidecar\.venv\Scripts\python.exe sidecar/evals/report.py sidecar/evals/results/<name>.json
```

On Windows use `npx.cmd`, not `npx`: PowerShell's execution policy blocks `npx.ps1`. On macOS
and Linux, use `export` for the variables, `npx`, and `sidecar/.venv/bin/python`.

- **One variant:** add `--filter-providers "^code$"`, with the variant's label.
- **One Mini-Me or case:** add `--filter-pattern "Diagnostic"`, or part of a case's description.
- **Compare with an earlier run:** pass its output as a second file to `report.py`.

Before the first case it prints how many runs and graded answers it will bill, and it stops if
the key is missing or the sidecar's protocol version is not the one the stand-in speaks. Each
run's files, code and `result.json` are kept in `sidecar/evals/results/runs/`; the report is
`results/<name>.html`. `results/` is ignored by git.

**Cost:** about $0.10–0.40 per answer and about $0.01 per graded answer, so roughly $1.5–5 for a
full run of every case with one variant.

Results stay on your computer. Do not use `promptfoo share` or upload results anywhere: the
answers can contain CIP data.

### Seeing an evaluation in Mini-Me Canary

Each run also keeps `frames.json`, everything the sidecar and the stand-in sent each other
(without the API key). From `src-tauri/`, this loads an evaluation into Mini-Me Canary as a new
Project, "Eval · <name> · <date>", with one Conversation per answer, titled with its case,
variant and score:

```powershell
cargo run --features eval-loader --bin load_eval -- ..\sidecar\evals\results\<name>.json
```

The recorded frames go through the core's own run handling, so charts, tables, code runs and
questions show as they would have in the app; no model is called. The command only creates a new
Project in `<Documents>/Mini-Me Data (Canary)`. It never opens another Project, and it refuses
any data folder with another name (pass `--data-folder <path>` to use a Canary folder elsewhere).
The Project appears when Canary next lists Projects. A loaded reply that stopped at a question is
a record: answering it in Canary fails, as no run is waiting for it. Runs recorded before
`frames.json` existed are skipped with a note.

## Driving the app

On Windows, [`scripts/app-driver/drive.mjs`](../scripts/app-driver/drive.mjs) opens the debug
build of Mini-Me Canary and clicks, types, reads and takes screenshots in its window, so a change
can be checked in the running app by a developer or by Claude. It runs only when started by hand:
never in CI or the test suites. Everything it installs or writes goes to the gitignored `.tools/`.

Set it up once, and run `setup` again whenever WebView2 updates (`start` says when):

```powershell
cargo install tauri-driver --locked --root .tools   # Tauri's WebDriver server
npm.cmd run drive -- setup                          # Edge's driver for the installed WebView2
```

`setup` reads the WebView2 Runtime's version and downloads the matching `msedgedriver` from
`msedgedriver.microsoft.com` into `.tools/msedgedriver/<version>/`; the two must match exactly.

The driver opens the debug build that `npm.cmd run tauri:dev` leaves in `src-tauri/target/debug`
(a plain `cargo build` writes Mini-Me there instead, which `start` refuses), and loads the UI from
Vite. So build with `tauri:dev` once, close it, keep only Vite running, and drive:

```powershell
npm.cmd run dev                                  # in another terminal
npm.cmd run drive -- start                       # opens Mini-Me Canary and keeps the session
npm.cmd run drive -- click "Settings"
npm.cmd run drive -- type "Model ID" claude-haiku-5-5
npm.cmd run drive -- read                        # prints the window's visible text
npm.cmd run drive -- screenshot                  # saves a PNG under .tools/app-driver/screenshots
npm.cmd run drive -- flow test-model             # Settings → Models & keys → Test model
npm.cmd run drive -- stop
```

`click` and `type` find elements by the text a user sees or the accessible name, and fail
without acting when nothing or several elements match. `npm.cmd run drive` lists the commands.
Claude follows [`.claude/skills/drive-mini-me/SKILL.md`](../.claude/skills/drive-mini-me/SKILL.md)
to use it.

## Canary builds

Every push to `dev` that changes more than Markdown files, `docs/` or `openspec/` builds Mini-Me
Canary for Windows, macOS and Linux ([`canary.yml`](../.github/workflows/canary.yml)). Once every
platform built, the build is published as a pre-release named after the version in
`package.json` and a counter: "Mini-Me 0.8.1-canary.2", tagged `v0.8.1-canary.2`, the second
build leading to 0.8.1. Its notes name the commit. Installed copies of Mini-Me Canary update to
it at their next check, and Settings → About shows its name; Mini-Me never sees it.

- **The version on `dev`** names the next release and is bumped by hand (`npm run
  sync-version`). The counter starts again at 1 after a bump. While the version on `dev` is
  already released, canary builds fail and say to bump it.
- **The counter** is one above the highest published build of that version. A build that was
  stopped or failed was never published, so its number is used again. It also orders the builds:
  `0.8.1-canary.10` comes after `0.8.1-canary.9` and before `0.8.2-canary.1`.
- **By hand:** Actions → Canary → Run workflow builds the newest commit of `dev`. A commit that
  already has a build is not built again.
- **The feed:** the pre-release tagged `canary` holds only `latest.json`, which installed copies
  read to find the newest build. Each build replaces it. Do not delete that pre-release.
- **Windows** canary builds make only the NSIS installer: MSI rejects versions such as
  `0.8.1-canary.2`.
- **Failures** are handled as for a release, below.

`canary.yml` and `release.yml` share their platform builds through
[`build.yml`](../.github/workflows/build.yml), so the pinned actions, the Linux packages and the
bundle list are set once there.

## Cutting a release

A release is a version that `main` carries and no tag has yet. Merging `dev` into `main` builds
and publishes it ([`release.yml`](../.github/workflows/release.yml)).

1. While working, each pull request adds its line to `CHANGELOG.md`, under "New", "Improved" or
   "Fixed" (leave out an empty section), in plain language for users. The first change after a
   release replaces that release's notes, so the file holds only the notes of the release being
   prepared: the app bundles it for its "What's new" page, and the GitHub release shows the same
   text.
2. To release, give the changelog's first line the new version, `# Mini-Me 0.8.0`, and run
   `npm run sync-version`, which copies that version into `package.json` and `package-lock.json`
   and commits nothing. Commit the three files to `dev` as `chore(release): 0.8.0`.
3. Try the Canary build of that commit. It is the code about to be released, and nobody tries a
   release's installers before they reach users.
4. Open the pull request from `dev` into `main`, wait for CI, and merge it.
5. The Release workflow starts when `main` changes. If the version has no tag, it creates a draft
   release with the changelog as its notes, and builds the Windows installer, the macOS `.dmg` and
   `.app.tar.gz`, the Linux AppImage and `.deb`, each update file's `.sig`, and `latest.json` with
   an entry per platform. Once every platform built, it publishes the release, which creates the
   tag `v0.8.0`, and installed apps see it at their next check. A merge into `main` whose version
   is already tagged builds nothing.

If a platform's build fails, the release stays a draft, no tag is made and no user is offered
anything. Either re-run the failed jobs of that run in Actions, which upload into the same draft
and then publish it, or merge a fix into `main`: the old draft is deleted and the same version is
built again from the new commit. A newer change to `main` also replaces a build still in progress.

The app version is read from `package.json`: `npm run sync-version` copies it there, and into
`package-lock.json`, from the changelog's first line, and `src-tauri/tauri.conf.json` reads it
from `../package.json`, so the app, its installers and its update files carry it. The version in
`src-tauri/Cargo.toml` is a fixed `0.0.0` that nothing reads. `npm run check-version` checks that
everything agrees, and CI runs it on every pull request.

The update files are signed with the key in the `TAURI_SIGNING_PRIVATE_KEY` repository
secret. Its password is in `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The maintainer keeps a
backup of the key at `~/.tauri/mini-me.key`, with the password in the macOS keychain item
`mini-me-update-key`. If the key is lost, installed apps can no longer update themselves
and must be reinstalled by hand once.
