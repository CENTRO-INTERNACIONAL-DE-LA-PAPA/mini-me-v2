# Developing Mini-Me

[architecture.md](architecture.md) explains how the parts fit together, and
[DESIGN.md](../DESIGN.md) holds the design rules.

## Running the app

Requirements: [Node.js](https://nodejs.org), [Rust](https://rustup.rs), the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS, and
[uv](https://docs.astral.sh/uv/). Users of the installed app need none of these.

```bash
npm install
cd sidecar && uv sync --frozen && cd ..   # once, and after the sidecar's dependencies change
npm run tauri:dev
```

Development runs **Mini-Me Canary**: a separate app with its own icon, settings, keys and
Projects (`Documents/Mini-Me Data (Canary)`), so it never touches an installed Mini-Me. Set up its
API keys once in its Settings.

On Windows, use `npm.cmd` and `npx.cmd` if PowerShell blocks `npm`. `CLAUDE.md` is a symbolic link
to `AGENTS.md`; clone with `git config --global core.symlinks true` (and Developer Mode), or it is
checked out as a plain text file.

`npm run tauri:release` makes a local installer with Python bundled. It is unsigned and does not
update itself.

## Tests and checks

```bash
npm test                          # frontend
cd sidecar && uv run pytest       # sidecar
cd src-tauri && cargo test        # Rust core
npm run lint                      # every linter and convention check
npm run format                    # rewrites code in the shared format
```

CI runs all of them on every pull request into `dev` or `main`. Editors with the ESLint, Prettier,
rust-analyzer and Ruff extensions use the same settings.

## Canary builds

Every change pushed to `dev` builds a new Mini-Me Canary for Windows, macOS and Linux, published as
a pre-release such as "Mini-Me 0.8.1-canary.2". Installed Canary copies update to it on their own;
regular Mini-Me never sees it.

## Releases

The changelog collects a line for every change users will notice. To release, the maintainer sets
the version in the changelog, runs `npm run sync-version`, commits it to `dev`, tries the Canary
build, and merges `dev` into `main`. That builds every platform's installer and publishes the
release; installed apps then offer the update.

## Evaluating the data Mini-Mes

`sidecar/evals/` runs the data Mini-Mes on sample cases with real Anthropic models and grades their
answers, to compare changes. It costs a few dollars per full run, so it is run by hand, never in CI.
Results stay on your computer and can be loaded into Mini-Me Canary to look through.

## Driving the app

On Windows, `npm.cmd run drive` opens Mini-Me Canary and clicks, types, reads and takes screenshots
in it, so a change can be checked in the running app by a developer or by Claude.
